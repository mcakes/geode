//! The fit view's model build: what the UI thread does when an `Evaluate`
//! answer lands or a parameter steps. `fitmodel::chart` builds the five
//! slots (the points, the filter's curve, the draft's, the production
//! curve, the residuals) and `fitmodel::rows` the parameter pane. Fixture:
//! the builtin `repo_fit`, twelve term points, a 60-point filter curve, a
//! 60-point draft curve one basis point off it at one knot, a 60-point
//! production curve, the residual pane shown. Excludes the legend, the
//! chart element's path tessellation and the paint. Together with the
//! engine's evaluate this must sit well under the 8 ms pure-UI budget,
//! since a held step key builds one model per step.

use std::hint::black_box;

use chrono::Utc;
use criterion::{Criterion, criterion_group, criterion_main};
use geode_calibration::core::fit::Draft;
use geode_calibration::core::fitmodel::{FitInput, chart, rows};
use geode_core::calibration::{
    BUILTIN_CALIBRATION, CALIBRATION_DOC, Fit, FitStats, Pipeline, Series, TermPoints, from_doc,
};
use geode_core::clock::Clock;
use geode_core::config::{LayerDoc, merge_docs};
use geode_core::document::{Column, DocumentRows};
use gpui::hsla;

const KNOTS: [f64; 6] = [0.25, 0.5, 1.0, 2.0, 3.0, 5.0];
const CURVE_POINTS: usize = 60;
const TERM_POINTS: usize = 12;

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

/// Monthly tenors from one month to five years.
fn curve_tenors() -> Vec<f64> {
    (1..=CURVE_POINTS).map(|m| m as f64 / 12.0).collect()
}

/// A gently sloped curve sampled monthly, named at the knots as the
/// engine names a knots basis; `bump` moves the third knot's parameter.
fn fit(level: f64, bump: f64) -> Fit {
    let tenors = curve_tenors();
    let values = tenors.iter().map(|t| level + 0.0004 * t).collect();
    Fit {
        series: "repo".into(),
        params: KNOTS
            .iter()
            .enumerate()
            .map(|(i, k)| {
                (
                    format!("{k:.2}"),
                    level + 0.0004 * k + if i == 2 { bump } else { 0.0 },
                )
            })
            .collect(),
        tenors,
        values,
        stats: FitStats {
            rmse: 0.000_23,
            max_residual: 0.000_51,
            max_residual_tenor: 2.0,
            innovation: 0.000_07,
        },
    }
}

/// Twelve term points with a repo and a box series, as `implied_rates`
/// answers.
fn points() -> TermPoints {
    let tenors: Vec<f64> = (1..=TERM_POINTS).map(|i| i as f64 * 5.0 / 12.0).collect();
    let series = |name: &str, level: f64| Series {
        name: name.into(),
        mid: tenors.iter().map(|t| level + 0.0005 * t).collect(),
        lo: tenors.iter().map(|t| level + 0.0005 * t - 0.0003).collect(),
        hi: tenors.iter().map(|t| level + 0.0005 * t + 0.0003).collect(),
    };
    TermPoints {
        series: vec![series("repo", 0.0102), series("box", 0.0230)],
        tenors,
    }
}

/// The production `rate_curve` document for `[SPX, repo]`.
fn prod() -> DocumentRows {
    let tenors = curve_tenors();
    let values = tenors.iter().map(|t| 0.0098 + 0.0004 * t).collect();
    DocumentRows {
        key: vec!["SPX".into(), "repo".into()],
        attributes: Vec::new(),
        axes: vec![("tenor".into(), Column::F64(tenors))],
        values: vec![("value".into(), Column::F64(values))],
    }
}

fn fit_model_build(c: &mut Criterion) {
    let pipeline = pipeline();
    let stage = pipeline.stage("repo_fit").expect("the builtin repo fit");
    let filter = fit(0.0100, 0.0);
    let draft_curve = fit(0.0100, 1.0e-4);
    let pts = points();
    let prod = prod();
    let filter_params: Vec<f64> = filter.params.iter().map(|(_, v)| *v).collect();
    let mut draft = Draft::from_filter("repo_fit", &filter_params);
    assert!(draft.step(2, 1), "the draft moved one basis point");
    let input = FitInput {
        stage,
        filter: Some(&filter),
        draft: Some(&draft_curve),
        points: Some(&pts),
        prod: Some(&prod),
        residuals: true,
        color: hsla(0.6, 0.7, 0.5, 1.0),
        ring: hsla(0.1, 0.8, 0.5, 1.0),
        muted: hsla(0.0, 0.0, 0.5, 1.0),
        version: 1,
    };
    let model = chart(&input);
    assert_eq!(model.slots.len(), 5, "the bench measures a whole chart");
    let clock = Clock::utc();
    let ran_at = Some(Utc::now());

    let mut group = c.benchmark_group("calibration_fit_model");
    group.bench_function("fit_model_build", |b| {
        b.iter(|| {
            let chart = chart(black_box(&input));
            let pane = rows(
                black_box(stage),
                Some(&filter),
                Some(&draft),
                ran_at,
                None,
                &clock,
            );
            black_box((chart, pane))
        })
    });
    group.finish();
}

criterion_group!(benches, fit_model_build);
criterion_main!(benches);
