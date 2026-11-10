//! The engine's answer to one fit view edit: `RunAction::Evaluate` on
//! `repo_fit` of the builtin pipeline. A held step key submits one
//! evaluation per step, so this and the fit view's model build together
//! must sit well under the 8 ms pure-UI budget for the draft curve to read
//! as continuous. The engine runs the pipeline once, outside the timing,
//! so the stage's input `TermPoints` are in its state (an evaluate reads
//! the last payload of its input and nothing of the request's documents);
//! only `Calibrator::run` on the evaluate is measured. Excludes the
//! calibration worker's hop, the delivery, the model build and the paint.

use std::hint::black_box;
use std::sync::Arc;
use std::time::Instant;

use chrono::{Months, NaiveDate};
use criterion::{Criterion, criterion_group, criterion_main};
use geode_core::calibration::{
    BUILTIN_CALIBRATION, CALIBRATION_DOC, CalibrationRequest, Calibrator, Pipeline, RunAction,
    StageInput, StagePayload, StageStatus, from_doc,
};
use geode_core::config::{LayerDoc, merge_docs};
use geode_core::document::{Column, DocumentRows, Value};
use geode_core::query::QueryKey;
use geode_pricing::DemoForwardCalibrator;

const UNDERLYING: &str = "SPX";
const SPOT: f64 = 5000.0;
const QUOTE_TIME: &str = "2026-11-06T14:00:00Z";
/// Fourteen expiries out to five years, as the demo chain publishes.
const EXPIRY_MONTHS: [u32; 14] = [1, 2, 3, 6, 9, 12, 18, 24, 30, 36, 42, 48, 54, 60];
const STRIKES: usize = 20;
const DIVIDEND: f64 = 15.0;
const REPO: f64 = 0.005;

/// The builtin `implied_forwards` pipeline, read as the app reads it.
fn pipeline() -> Pipeline {
    let doc = merge_docs(
        CALIBRATION_DOC,
        &[LayerDoc::builtin(CALIBRATION_DOC, BUILTIN_CALIBRATION).unwrap()],
    );
    let (pipelines, _) = from_doc(&doc);
    pipelines
        .pipelines
        .into_iter()
        .next()
        .expect("the builtin pipeline")
}

fn quote_day() -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 11, 6).unwrap()
}

fn months_later(months: u32) -> NaiveDate {
    quote_day().checked_add_months(Months::new(months)).unwrap()
}

fn year_fraction(to: NaiveDate) -> f64 {
    (to - quote_day()).num_days() as f64 / 365.25
}

fn funding(t: f64) -> f64 {
    0.04 + 0.002 * t / 5.0
}

/// Quarterly dividends for five years, from one month out.
fn dividend_dates() -> Vec<NaiveDate> {
    (0..20).map(|q| months_later(1 + 3 * q)).collect()
}

fn dividends() -> DocumentRows {
    let dates = dividend_dates();
    let n = dates.len();
    DocumentRows {
        key: vec![UNDERLYING.to_string()],
        attributes: vec![],
        axes: vec![(
            "dividend_id".into(),
            Column::Utf8((0..n).map(|i| format!("d{i}")).collect()),
        )],
        values: vec![
            ("ex_date".into(), Column::Date(dates.clone())),
            ("announced_date".into(), Column::Date(dates.clone())),
            ("pay_date".into(), Column::Date(dates)),
            ("amount".into(), Column::F64(vec![DIVIDEND; n])),
            ("status".into(), Column::Utf8(vec!["confirmed".into(); n])),
        ],
    }
}

fn pv_dividends(t: f64) -> f64 {
    dividend_dates()
        .iter()
        .filter(|d| year_fraction(**d) <= t)
        .count() as f64
        * DIVIDEND
}

/// One expiry's chain: twenty strikes from 76% to 123.5% of spot (sixteen
/// inside the builtin 0.8–1.2 window) and a forward consistent with the
/// funding curve, the dividends and `REPO`.
fn chain_doc(months: u32) -> DocumentRows {
    let expiry = months_later(months);
    let t = year_fraction(expiry);
    let forward = (SPOT - pv_dividends(t)) * ((funding(t) - REPO) * t).exp();
    let strikes: Vec<f64> = (0..STRIKES)
        .map(|i| SPOT * (0.76 + 0.025 * i as f64))
        .collect();
    let width = 10.0 + 4.0 * t.sqrt();
    let mut bid = Vec::with_capacity(STRIKES);
    let mut ask = Vec::with_capacity(STRIKES);
    let mut vols = Vec::with_capacity(STRIKES);
    for k in &strikes {
        let m = k / SPOT;
        let mid = SPOT * 0.05 * t.sqrt() * (-6.0 * (m - 1.0).abs()).exp();
        bid.push((mid - width / 2.0).max(0.0));
        ask.push(mid + width / 2.0);
        vols.push(0.2 + 0.1 * (1.0 - m));
    }
    DocumentRows {
        key: vec![
            UNDERLYING.to_string(),
            expiry.format("%Y-%m-%d").to_string(),
        ],
        attributes: vec![
            ("forward".into(), Value::F64(forward)),
            ("spot_ref".into(), Value::F64(SPOT)),
            ("quote_time".into(), Value::Utf8(QUOTE_TIME.into())),
        ],
        axes: vec![("strike".into(), Column::F64(strikes))],
        values: vec![
            ("bid_vol".into(), Column::F64(vols.clone())),
            ("ask_vol".into(), Column::F64(vols.clone())),
            ("mid_vol".into(), Column::F64(vols)),
            ("bid".into(), Column::F64(bid)),
            ("ask".into(), Column::F64(ask)),
        ],
    }
}

fn rates() -> DocumentRows {
    let tenors = vec![0.25, 0.5, 1.0, 2.0, 3.0, 5.0, 7.0, 10.0];
    let values = tenors.iter().map(|t| funding(*t)).collect();
    DocumentRows {
        key: vec![UNDERLYING.to_string(), "funding".to_string()],
        attributes: vec![("published_time".into(), Value::Utf8(QUOTE_TIME.into()))],
        axes: vec![("tenor".into(), Column::F64(tenors))],
        values: vec![("value".into(), Column::F64(values))],
    }
}

fn inputs() -> Vec<StageInput> {
    vec![
        StageInput {
            stage: "chain".into(),
            rows: EXPIRY_MONTHS
                .iter()
                .map(|m| Arc::new(chain_doc(*m)))
                .collect(),
        },
        StageInput {
            stage: "dividends".into(),
            rows: vec![Arc::new(dividends())],
        },
        StageInput {
            stage: "rates".into(),
            rows: vec![Arc::new(rates())],
        },
    ]
}

fn request(tag: u64, action: RunAction) -> CalibrationRequest {
    CalibrationRequest {
        key: QueryKey(7),
        tag,
        submitted: Instant::now(),
        pipeline: pipeline(),
        underlying: UNDERLYING.to_string(),
        inputs: inputs(),
        action,
    }
}

fn evaluate_engine(c: &mut Criterion) {
    let engine = DemoForwardCalibrator::new();
    let first = engine
        .run(&request(1, RunAction::Run { from: None }))
        .expect("the first run over the demo-shaped inputs");
    assert!(
        first
            .stages
            .iter()
            .all(|s| matches!(s.status, StageStatus::Ok | StageStatus::Held(_))),
        "the run the evaluate reads must have left every stage's payload: {:?}",
        first
            .stages
            .iter()
            .map(|s| (&s.name, &s.status))
            .collect::<Vec<_>>()
    );
    // The filter's own values, moved one basis point at the third knot:
    // the smallest edit a step key makes.
    let mut params: Vec<f64> = first
        .stages
        .iter()
        .find(|s| s.name == "repo_fit")
        .and_then(|s| match &s.payload {
            StagePayload::Fit(fit) => Some(fit.params.iter().map(|(_, v)| *v).collect()),
            _ => None,
        })
        .expect("repo_fit answered a fit");
    params[2] += 1.0e-4;
    let evaluate = request(
        2,
        RunAction::Evaluate {
            stage: "repo_fit".into(),
            params,
        },
    );

    // The engine answers `Ok(outcome)` even when the stage failed inside
    // it (`input … has not run` when the payload key missed), so a
    // non-error proves nothing about the path timed: one evaluate outside
    // the loop must be the fit this bench claims to measure.
    let proof = engine
        .run(&evaluate)
        .expect("the evaluate request is accepted");
    match proof.stages.as_slice() {
        [only]
            if only.name == "repo_fit"
                && only.status == StageStatus::Ok
                && matches!(only.payload, StagePayload::Fit(_)) => {}
        stages => panic!(
            "the bench must time a successful fit of repo_fit, got {:?}",
            stages
                .iter()
                .map(|s| (&s.name, &s.status, &s.summary))
                .collect::<Vec<_>>()
        ),
    }

    let mut group = c.benchmark_group("calibration_evaluate");
    group.bench_function("evaluate_engine", |b| {
        b.iter(|| {
            let outcome = engine
                .run(black_box(&evaluate))
                .expect("an evaluate answers");
            black_box(outcome)
        })
    });
    group.finish();
}

criterion_group!(benches, evaluate_engine);
criterion_main!(benches);
