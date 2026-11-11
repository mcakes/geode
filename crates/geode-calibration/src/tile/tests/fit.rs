//! The fit view: opened on a `kalman_fit` stage through the shell's
//! `config::calibration` (offered to the tile first), `:fit` or the
//! palette; its draft keys each submit an `Evaluate` whose answer paints
//! the dashed draft curve and never touches the results; the draft
//! survives leaving, hiding and the session, and dies with its underlying.
//! Every key goes through the app's keymap, every answer through
//! `TileContent::deliver`, every request is read off the data handle's
//! receiver.

use std::time::Instant;

use geode_core::calibration::{
    BUILTIN_CALIBRATION, CalibrationOutcome, Fit, FitStats, PublishSource, REQUEST_STAGE,
    RunAction, Series, StagePayload, StageResult, StageStatus, TermPoints,
};
use geode_core::document::DocumentRows;
use geode_data::Request;
use geode_shell::keymap::KeyContext;
use geode_shell::module::Delivery;

use super::data::{KEY, calibrates, rates_doc, result, run_outcome};
use super::harness::{Harness, builtin_config, config_from, open_with, restored};
use super::verbs::is_hms;
use crate::content::CalibrationConfig;
use crate::core::model::Tone;
use crate::tile::BACK_TO_GRAPH;
use crate::tile::data::QUEUE_FULL;
use crate::tile::verbs::Pending;
use geode_tile::confirm::ConfirmHost;

const KNOTS: [f64; 6] = [0.25, 0.5, 1.0, 2.0, 3.0, 5.0];
const BP: f64 = 1.0e-4;

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-12
}

/// A flat curve at `level` on the knot grid for `series`, named as the
/// engine names a knots basis.
fn flat_fit(series: &str, level: f64) -> Fit {
    Fit {
        series: series.into(),
        params: KNOTS.iter().map(|k| (format!("{k:.2}"), level)).collect(),
        tenors: KNOTS.to_vec(),
        values: vec![level; KNOTS.len()],
        stats: FitStats {
            rmse: 0.000_23,
            max_residual: 0.000_51,
            max_residual_tenor: 2.0,
            innovation: 0.000_07,
        },
    }
}

/// A fit stage's result carrying its curve.
fn fit_result(stage: &str, series: &str, level: f64) -> StageResult {
    StageResult {
        payload: StagePayload::Fit(flat_fit(series, level)),
        ..result(stage, "6 knots")
    }
}

/// `implied_rates`' result: the repo and box points the fits read.
fn points_result() -> StageResult {
    let tenors = vec![0.5, 1.0, 2.0];
    let series = |name: &str, level: f64| Series {
        name: name.into(),
        mid: vec![level; 3],
        lo: vec![level - 0.0005; 3],
        hi: vec![level + 0.0005; 3],
    };
    StageResult {
        payload: StagePayload::TermPoints(TermPoints {
            tenors,
            series: vec![series("repo", 0.011), series("box", 0.021)],
        }),
        ..result("implied_rates", "3 tenors")
    }
}

/// The engine's answer to an `Evaluate` of `stage`: that stage alone, at
/// `level`.
fn evaluate_outcome(tag: u64, stage: &str, series: &str, level: f64) -> CalibrationOutcome {
    CalibrationOutcome {
        key: KEY,
        tag,
        submitted: Instant::now(),
        action: RunAction::Evaluate {
            stage: stage.into(),
            params: vec![level; KNOTS.len()],
        },
        stages: vec![fit_result(stage, series, level)],
        publish_rows: None,
    }
}

fn graph() -> KeyContext {
    KeyContext::new(crate::KIND)
        .pair("mode", "normal")
        .pair("view", "graph")
}

pub(super) fn fit() -> KeyContext {
    KeyContext::new(crate::KIND)
        .pair("mode", "normal")
        .pair("view", "fit")
}

pub(super) fn fit_insert() -> KeyContext {
    KeyContext::new(crate::KIND)
        .pair("mode", "insert")
        .pair("view", "fit")
}

/// The `Evaluate` requests among `reqs`, as `(tag, stage, params)`.
pub(super) fn evaluates(reqs: &[Request]) -> Vec<(u64, String, Vec<f64>)> {
    calibrates(reqs)
        .into_iter()
        .filter_map(|r| match &r.action {
            RunAction::Evaluate { stage, params } => Some((r.tag, stage.clone(), params.clone())),
            _ => None,
        })
        .collect()
}

impl Harness {
    /// The fit view's stage while it is open.
    pub(super) fn fit_stage(&self, vcx: &gpui::VisualTestContext) -> Option<String> {
        self.tile.read_with(vcx, |t, _| t.fit_stage())
    }

    pub(super) fn fit_cursor(&self, vcx: &gpui::VisualTestContext) -> Option<usize> {
        self.tile.read_with(vcx, |t, _| t.fit_cursor())
    }

    fn fit_residuals(&self, vcx: &gpui::VisualTestContext) -> Option<bool> {
        self.tile.read_with(vcx, |t, _| t.fit_residuals())
    }

    /// The draft of `stage`, open or parked.
    pub(super) fn draft_params(
        &self,
        vcx: &gpui::VisualTestContext,
        stage: &str,
    ) -> Option<Vec<f64>> {
        self.tile.read_with(vcx, |t, _| t.draft_params(stage))
    }

    /// The level of the evaluated draft curve the view holds, if any.
    fn draft_fit_level(&self, vcx: &gpui::VisualTestContext) -> Option<f64> {
        self.tile.read_with(vcx, |t, _| t.draft_fit_level())
    }

    /// The fit stage's filter curve in `results`, by its first value.
    fn result_fit_level(&self, vcx: &gpui::VisualTestContext, stage: &str) -> Option<f64> {
        self.tile.read_with(vcx, |t, _| t.result_fit_level(stage))
    }

    /// The chart model's slot labels, in slot order.
    fn fit_slot_labels(&self, vcx: &mut gpui::VisualTestContext) -> Vec<String> {
        self.tile.update(vcx, |t, cx| t.fit_slot_labels(cx))
    }

    /// The pane's parameter row values, as shown.
    pub(super) fn fit_row_values(&self, vcx: &gpui::VisualTestContext) -> Vec<String> {
        self.tile.read_with(vcx, |t, cx| t.fit_row_values(cx))
    }

    fn fit_footer(&self, vcx: &gpui::VisualTestContext) -> Option<String> {
        self.tile.read_with(vcx, |t, _| t.fit_footer())
    }

    fn evaluate_tag(&self, vcx: &gpui::VisualTestContext) -> Option<u64> {
        self.tile.read_with(vcx, |t, _| t.evaluate_tag())
    }

    fn completions(&self, vcx: &gpui::VisualTestContext, line: &str) -> Vec<String> {
        vcx.read(|cx| self.content.completions(line, line.len(), cx))
    }

    /// Whether a field of the tile holds the window's focus, through the
    /// shell's door.
    fn holds_focus(&self, vcx: &mut gpui::VisualTestContext) -> bool {
        vcx.update(|window, cx| self.content.holds_focus(window, cx))
    }

    /// Every source answered, the run taken and answered with both fits'
    /// curves and the points they read.
    pub(super) fn load_fits(&self, vcx: &mut gpui::VisualTestContext, u: &str) -> u64 {
        let tag = self.load(vcx, u);
        self.deliver(
            vcx,
            Delivery::Calibration(run_outcome(
                KEY,
                tag,
                vec![
                    points_result(),
                    fit_result("repo_fit", "repo", 0.01),
                    fit_result("box_fit", "box", 0.02),
                ],
            )),
        );
        tag
    }
}

pub(super) fn open_spx(
    cx: &mut gpui::TestAppContext,
    cursor: Option<&str>,
) -> (Harness, gpui::VisualTestContext) {
    open_with(
        cx,
        Some(builtin_config()),
        Some(restored(Some("SPX"), None, cursor)),
    )
}

/// `enter` on a `kalman_fit` reaches the tile as `config::calibration`
/// and the tile takes it: the view opens on the stage, the header names
/// it, the context says `view == fit`; `escape` is `fit_close` and the
/// graph is back with the cursor on the stage.
#[gpui::test]
fn enter_on_a_fit_stage_opens_the_view_and_esc_returns_to_its_card(cx: &mut gpui::TestAppContext) {
    let (h, mut vcx) = open_spx(cx, Some("repo_fit"));
    h.load_fits(&mut vcx, "SPX");
    assert_eq!(h.title(&vcx), "Calibration \u{b7} SPX");
    h.press(&mut vcx, "enter");
    assert_eq!(h.dispatched(), ["config::calibration"]);
    assert_eq!(h.fit_stage(&vcx).as_deref(), Some("repo_fit"));
    assert_eq!(h.title(&vcx), "Calibration \u{b7} SPX \u{203a} repo_fit");
    assert_eq!(h.key_context(&vcx), fit());
    assert_eq!(
        h.fit_footer(&vcx).as_deref(),
        Some("repo_fit \u{b7} repo \u{b7} 6 knots")
    );
    assert_eq!(h.fit_cursor(&vcx), Some(0));
    assert_eq!(h.fit_residuals(&vcx), Some(true), "shown by default");
    assert_eq!(
        h.fit_slot_labels(&mut vcx),
        ["repo", "filter", "residual"],
        "the points, the filter and the residuals; no draft yet"
    );
    assert_eq!(h.counts(&vcx).as_deref(), Some("11 stages \u{b7} 2 fits"));
    h.draw(&mut vcx);
    assert!(
        vcx.debug_bounds("calibration-fit-7").is_some(),
        "the view's body is painted"
    );
    assert!(h.requests().is_empty(), "opening evaluates nothing");

    h.press(&mut vcx, "escape");
    assert_eq!(
        h.dispatched().last().map(String::as_str),
        Some("calibration::fit_close")
    );
    assert_eq!(h.fit_stage(&vcx), None);
    assert_eq!(h.key_context(&vcx), graph());
    assert_eq!(h.title(&vcx), "Calibration \u{b7} SPX");
    assert_eq!(h.cursor(&vcx).as_deref(), Some("repo_fit"));
    assert_eq!(h.fit_footer(&vcx), None);
}

/// `config::calibration` over any other stage is still the shell's: the
/// tile answers `false` and opens nothing, so the dialog opens as before.
/// The palette's `fit_open` over a non-fit stage refuses by name.
#[gpui::test]
fn enter_on_any_other_stage_still_reaches_the_shell(cx: &mut gpui::TestAppContext) {
    let (h, mut vcx) = open_spx(cx, Some("parity"));
    h.load_fits(&mut vcx, "SPX");
    h.press(&mut vcx, "enter");
    assert_eq!(h.dispatched(), ["config::calibration"]);
    assert_eq!(h.fit_stage(&vcx), None);
    assert_eq!(h.key_context(&vcx), graph());
    assert!(
        !h.act(&mut vcx, "config::calibration"),
        "the shell's action, not the tile's"
    );
    assert_eq!(h.fit_stage(&vcx), None);
    assert!(h.act(&mut vcx, "calibration::fit_open"));
    assert_eq!(h.fit_stage(&vcx), None);
    assert_eq!(
        h.notices(&vcx),
        vec!["parity is not a fit stage".to_string()]
    );
    // On a fit stage the same action is taken.
    h.press(&mut vcx, "escape");
    h.press(&mut vcx, "l");
    h.press(&mut vcx, "l");
    assert_eq!(h.cursor(&vcx).as_deref(), Some("repo_fit"));
    assert!(h.act(&mut vcx, "config::calibration"), "taken for a fit");
    assert_eq!(h.fit_stage(&vcx).as_deref(), Some("repo_fit"));
    // In the view the action is the shell's again: the dialog on the stage.
    assert!(!h.act(&mut vcx, "config::calibration"));
    assert_eq!(h.fit_stage(&vcx).as_deref(), Some("repo_fit"));
    assert_eq!(
        h.config_object(&vcx).map(|o| o.name),
        Some("repo_fit".to_string()),
        "the dialog lands on the view's stage"
    );
}

/// `l` moves the cursor's parameter one basis point off the filter and
/// submits `Evaluate` with the draft's parameters; the answer paints the
/// dashed draft slot and the stage's result stands.
#[gpui::test]
fn l_steps_one_bp_submits_evaluate_and_the_answer_paints_the_draft_curve(
    cx: &mut gpui::TestAppContext,
) {
    let (h, mut vcx) = open_spx(cx, Some("repo_fit"));
    let run_tag = h.load_fits(&mut vcx, "SPX");
    h.press(&mut vcx, "enter");
    assert_eq!(h.draft_params(&vcx, "repo_fit"), None, "no draft yet");
    h.press(&mut vcx, "j");
    h.press(&mut vcx, "j");
    assert_eq!(h.fit_cursor(&vcx), Some(2));
    h.press(&mut vcx, "l");
    assert_eq!(
        h.dispatched().last().map(String::as_str),
        Some("calibration::param_step_up")
    );
    let reqs = h.requests();
    let evals = evaluates(&reqs);
    assert_eq!(evals.len(), 1, "{reqs:?}");
    let (tag, stage, params) = &evals[0];
    assert!(*tag > run_tag);
    assert_eq!(stage, "repo_fit");
    assert_eq!(params.len(), 6);
    assert!(close(params[2], 0.01 + BP), "{params:?}");
    for (i, p) in params.iter().enumerate().filter(|(i, _)| *i != 2) {
        assert!(close(*p, 0.01), "param {i} untouched: {params:?}");
    }
    assert_eq!(h.evaluate_tag(&vcx), Some(*tag));
    assert_eq!(h.draft_params(&vcx, "repo_fit"), Some(params.clone()));
    assert_eq!(h.draft_fit_level(&vcx), None, "no answer yet");
    assert_eq!(h.fit_slot_labels(&mut vcx), ["repo", "filter", "residual"]);
    let values = h.fit_row_values(&vcx);
    assert_eq!(values[2], "1.01%", "{values:?}");
    assert_eq!(values[1], "1.00%");

    h.deliver(
        &mut vcx,
        Delivery::Calibration(evaluate_outcome(*tag, "repo_fit", "repo", 0.0101)),
    );
    assert_eq!(h.draft_fit_level(&vcx), Some(0.0101));
    assert_eq!(
        h.fit_slot_labels(&mut vcx),
        ["repo", "filter", "draft", "residual"],
        "the draft slot appears"
    );
    assert_eq!(
        h.result_fit_level(&vcx, "repo_fit"),
        Some(0.01),
        "the filter's result stands"
    );
    assert_eq!(
        h.result_names(&vcx),
        ["box_fit", "implied_rates", "repo_fit"],
        "no result was added or replaced"
    );
    assert_eq!(h.card_status(&vcx, "repo_fit"), "09:30:15 \u{b7} 6 knots");
    assert!(h.notices(&vcx).is_empty(), "{:?}", h.notices(&vcx));

    // `h` steps back: the draft no longer differs, so it is dropped and
    // nothing is evaluated for it; the draft curve goes with it.
    h.press(&mut vcx, "h");
    assert_eq!(h.draft_params(&vcx, "repo_fit"), None, "back on the filter");
    assert!(evaluates(&h.requests()).is_empty());
    assert_eq!(h.draft_fit_level(&vcx), None);
    assert_eq!(h.fit_slot_labels(&mut vcx), ["repo", "filter", "residual"]);

    // A full queue refuses with a status notice; the draft stands.
    h.press(&mut vcx, "l");
    let tag = evaluates(&h.requests())[0].0;
    h.deliver(
        &mut vcx,
        Delivery::Calibration(evaluate_outcome(tag, "repo_fit", "repo", 0.0101)),
    );
    h.data.fill_for_tests();
    h.press(&mut vcx, "l");
    assert_eq!(h.notices(&vcx), vec!["calibration queue full".to_string()]);
    let params = h.draft_params(&vcx, "repo_fit").expect("the draft stands");
    assert!(close(params[2], 0.01 + 2.0 * BP), "{params:?}");
    assert_eq!(
        h.draft_fit_level(&vcx),
        Some(0.0101),
        "the last curve stays until a new answer lands"
    );
}

/// A held `l` submits one evaluation per step and only the last one's
/// answer paints: an older tag landing after a newer request is dropped.
#[gpui::test]
fn a_held_key_drops_older_evaluate_answers(cx: &mut gpui::TestAppContext) {
    let (h, mut vcx) = open_spx(cx, Some("repo_fit"));
    h.load_fits(&mut vcx, "SPX");
    h.press(&mut vcx, "enter");
    h.press(&mut vcx, "l");
    h.press(&mut vcx, "l");
    h.press(&mut vcx, "l");
    let reqs = h.requests();
    let evals = evaluates(&reqs);
    assert_eq!(evals.len(), 3, "{reqs:?}");
    let tags: Vec<u64> = evals.iter().map(|e| e.0).collect();
    assert!(tags[0] < tags[1] && tags[1] < tags[2], "{tags:?}");
    assert!(close(evals[2].2[0], 0.01 + 3.0 * BP), "{:?}", evals[2].2);
    assert_eq!(h.evaluate_tag(&vcx), Some(tags[2]));

    h.deliver(
        &mut vcx,
        Delivery::Calibration(evaluate_outcome(tags[0], "repo_fit", "repo", 0.0101)),
    );
    assert_eq!(h.draft_fit_level(&vcx), None, "the first answer is stale");
    h.deliver(
        &mut vcx,
        Delivery::Calibration(evaluate_outcome(tags[2], "repo_fit", "repo", 0.0103)),
    );
    assert_eq!(h.draft_fit_level(&vcx), Some(0.0103));
    h.deliver(
        &mut vcx,
        Delivery::Calibration(evaluate_outcome(tags[1], "repo_fit", "repo", 0.0102)),
    );
    assert_eq!(
        h.draft_fit_level(&vcx),
        Some(0.0103),
        "a late middle answer is dropped"
    );
    // Another tile's answer under the live tag is not this tile's.
    h.deliver(
        &mut vcx,
        Delivery::Calibration(CalibrationOutcome {
            key: geode_core::query::QueryKey(99),
            ..evaluate_outcome(tags[2], "repo_fit", "repo", 0.05)
        }),
    );
    assert_eq!(h.draft_fit_level(&vcx), Some(0.0103));
    // A refused evaluation is a notice, and the curve stays.
    let reason = "the calibration queue is full; resubmit";
    h.deliver(
        &mut vcx,
        Delivery::Calibration(CalibrationOutcome {
            stages: vec![StageResult {
                name: REQUEST_STAGE.into(),
                status: StageStatus::Failed(reason.into()),
                ran_at: None,
                elapsed: std::time::Duration::ZERO,
                summary: reason.into(),
                payload: StagePayload::None,
            }],
            ..evaluate_outcome(tags[2], "repo_fit", "repo", 0.0)
        }),
    );
    assert_eq!(h.notices(&vcx), vec![reason.to_string()]);
    assert_eq!(h.draft_fit_level(&vcx), Some(0.0103));
    assert_eq!(h.result_fit_level(&vcx, "repo_fit"), Some(0.01));
}

/// `shift+l` steps ten; `i` opens a field whose `enter` parses a rate
/// (`1.25%`) into the draft, a bad text being a notice with the field
/// still up and `escape` cancelling the typing alone; `u` walks the edits
/// back, dropping the draft when it no longer differs; `shift+r` drops it
/// outright.
#[gpui::test]
fn shift_steps_ten_i_types_a_percent_and_u_undoes(cx: &mut gpui::TestAppContext) {
    let (h, mut vcx) = open_spx(cx, Some("repo_fit"));
    h.load_fits(&mut vcx, "SPX");
    h.press(&mut vcx, "enter");
    h.press(&mut vcx, "shift-l");
    assert_eq!(
        h.dispatched().last().map(String::as_str),
        Some("calibration::param_step_up_10")
    );
    let params = h.draft_params(&vcx, "repo_fit").expect("a draft");
    assert!(close(params[0], 0.01 + 10.0 * BP), "{params:?}");
    assert_eq!(evaluates(&h.requests()).len(), 1);

    h.press(&mut vcx, "i");
    assert_eq!(
        h.dispatched().last().map(String::as_str),
        Some("calibration::param_type")
    );
    assert_eq!(h.key_context(&vcx), fit_insert());
    vcx.simulate_input("1.25%");
    vcx.run_until_parked();
    h.press(&mut vcx, "enter");
    assert_eq!(
        h.dispatched().last().map(String::as_str),
        Some("calibration::commit")
    );
    assert_eq!(h.key_context(&vcx), fit());
    let params = h.draft_params(&vcx, "repo_fit").expect("a draft");
    assert!(close(params[0], 0.0125), "{params:?}");
    let evals = evaluates(&h.requests());
    assert_eq!(evals.len(), 1);
    assert!(close(evals[0].2[0], 0.0125));
    assert_eq!(h.fit_row_values(&vcx)[0], "1.25%");

    // Bad text: the parse error is the notice and the field stays.
    h.press(&mut vcx, "i");
    vcx.simulate_input("abc");
    vcx.run_until_parked();
    h.press(&mut vcx, "enter");
    assert_eq!(h.key_context(&vcx), fit_insert(), "still up");
    assert_eq!(h.notices(&vcx), vec!["\"abc\" is not a rate".to_string()]);
    assert!(evaluates(&h.requests()).is_empty());
    h.press(&mut vcx, "escape");
    assert_eq!(
        h.dispatched().last().map(String::as_str),
        Some("calibration::cancel")
    );
    assert_eq!(h.key_context(&vcx), fit(), "typing cancelled, view open");
    assert_eq!(h.fit_stage(&vcx).as_deref(), Some("repo_fit"));
    let params = h.draft_params(&vcx, "repo_fit").expect("a draft");
    assert!(close(params[0], 0.0125), "unchanged: {params:?}");

    // Undo: the typed value, then the ten steps, then nothing differs.
    h.press(&mut vcx, "u");
    assert_eq!(
        h.dispatched().last().map(String::as_str),
        Some("calibration::draft_undo")
    );
    let params = h.draft_params(&vcx, "repo_fit").expect("a draft");
    assert!(close(params[0], 0.01 + 10.0 * BP), "{params:?}");
    assert_eq!(evaluates(&h.requests()).len(), 1, "undo evaluates");
    h.press(&mut vcx, "u");
    assert_eq!(
        h.draft_params(&vcx, "repo_fit"),
        None,
        "back on the filter: no draft"
    );
    assert!(evaluates(&h.requests()).is_empty());
    h.press(&mut vcx, "u");
    assert_eq!(h.draft_params(&vcx, "repo_fit"), None, "nothing to undo");
    assert!(h.requests().is_empty());

    // Revert drops the draft and its curve.
    h.press(&mut vcx, "shift-h");
    let tag = evaluates(&h.requests())[0].0;
    h.deliver(
        &mut vcx,
        Delivery::Calibration(evaluate_outcome(tag, "repo_fit", "repo", 0.009)),
    );
    assert_eq!(h.draft_fit_level(&vcx), Some(0.009));
    h.press(&mut vcx, "shift-r");
    assert_eq!(
        h.dispatched().last().map(String::as_str),
        Some("calibration::draft_revert")
    );
    assert_eq!(h.draft_params(&vcx, "repo_fit"), None);
    assert_eq!(h.draft_fit_level(&vcx), None);
    assert!(h.requests().is_empty());
    assert_eq!(h.fit_row_values(&vcx)[0], "1.00%");
    // The residual toggle and the pane switch are the view's too.
    h.press(&mut vcx, "v");
    assert_eq!(h.fit_residuals(&vcx), Some(false));
    assert_eq!(h.fit_slot_labels(&mut vcx), ["repo", "filter", "residual"]);
    h.press(&mut vcx, "tab");
    assert_eq!(
        h.dispatched().last().map(String::as_str),
        Some("calibration::fit_pane")
    );
    assert_eq!(h.fit_stage(&vcx).as_deref(), Some("repo_fit"));
    // The parameter cursor clamps at both ends.
    h.press(&mut vcx, "k");
    assert_eq!(h.fit_cursor(&vcx), Some(0));
    for _ in 0..8 {
        h.press(&mut vcx, "j");
    }
    assert_eq!(h.fit_cursor(&vcx), Some(5));
}

/// A fit stage that never ran opens empty: no filter, no points, the
/// pane's rows at the document's knots showing a dash, and a step is
/// refused since there is nothing to draft from.
#[gpui::test]
fn a_fit_stage_that_never_ran_opens_empty_and_refuses_a_step(cx: &mut gpui::TestAppContext) {
    let (h, mut vcx) = open_spx(cx, Some("repo_fit"));
    let tag = h.load(&mut vcx, "SPX");
    h.deliver(
        &mut vcx,
        Delivery::Calibration(run_outcome(KEY, tag, vec![result("parity", "6 strikes")])),
    );
    h.press(&mut vcx, "enter");
    assert_eq!(h.fit_stage(&vcx).as_deref(), Some("repo_fit"));
    assert!(
        h.fit_slot_labels(&mut vcx).is_empty(),
        "nothing to paint yet"
    );
    let values = h.fit_row_values(&vcx);
    assert_eq!(values.len(), 6, "{values:?}");
    assert!(values.iter().all(|v| v == "\u{2014}"), "{values:?}");
    assert_eq!(
        h.fit_footer(&vcx).as_deref(),
        Some("repo_fit \u{b7} repo \u{b7} 6 knots")
    );
    h.press(&mut vcx, "l");
    assert_eq!(
        h.notices(&vcx),
        vec!["no fit yet \u{2014} run first".to_string()]
    );
    assert!(h.requests().is_empty(), "nothing is evaluated");
    assert_eq!(h.draft_params(&vcx, "repo_fit"), None);
    // Typing is refused the same way.
    h.press(&mut vcx, "i");
    vcx.simulate_input("1%");
    vcx.run_until_parked();
    h.press(&mut vcx, "enter");
    assert_eq!(
        h.notices(&vcx),
        vec!["no fit yet \u{2014} run first".to_string()]
    );
    assert!(h.requests().is_empty());
    assert_eq!(h.key_context(&vcx), fit(), "the field closed");
    assert_eq!(h.draft_params(&vcx, "repo_fit"), None);
    // The fit arriving fills the rows; the next `l` drafts.
    h.deliver(
        &mut vcx,
        Delivery::Calibration(run_outcome(
            KEY,
            tag,
            vec![fit_result("repo_fit", "repo", 0.01)],
        )),
    );
    assert_eq!(h.fit_row_values(&vcx)[0], "1.00%");
    h.press(&mut vcx, "l");
    assert_eq!(evaluates(&h.requests()).len(), 1);
}

/// `]` and `[` cycle the pipeline's fit stages with the view up, the
/// parameter cursor at the top; a draft left on a stage is there again
/// when the view returns to it, and is evaluated again so its curve
/// repaints; leaving to the graph and coming back keeps it too.
#[gpui::test]
fn brackets_cycle_the_fit_stages_and_the_draft_survives_leaving(cx: &mut gpui::TestAppContext) {
    let (h, mut vcx) = open_spx(cx, Some("repo_fit"));
    h.load_fits(&mut vcx, "SPX");
    h.press(&mut vcx, "enter");
    h.press(&mut vcx, "j");
    h.press(&mut vcx, "l");
    let stepped = h.draft_params(&vcx, "repo_fit").expect("a draft");
    let tag = evaluates(&h.requests())[0].0;
    h.deliver(
        &mut vcx,
        Delivery::Calibration(evaluate_outcome(tag, "repo_fit", "repo", 0.0101)),
    );

    h.press(&mut vcx, "]");
    assert_eq!(
        h.dispatched().last().map(String::as_str),
        Some("calibration::fit_next")
    );
    assert_eq!(h.fit_stage(&vcx).as_deref(), Some("box_fit"));
    assert_eq!(h.fit_cursor(&vcx), Some(0));
    assert_eq!(h.title(&vcx), "Calibration \u{b7} SPX \u{203a} box_fit");
    assert_eq!(
        h.fit_footer(&vcx).as_deref(),
        Some("box_fit \u{b7} box \u{b7} 6 knots")
    );
    assert_eq!(h.draft_params(&vcx, "box_fit"), None, "box has no draft");
    assert_eq!(h.draft_fit_level(&vcx), None, "repo's curve is not box's");
    assert_eq!(h.fit_slot_labels(&mut vcx), ["box", "filter", "residual"]);
    assert_eq!(
        h.draft_params(&vcx, "repo_fit"),
        Some(stepped.clone()),
        "repo's draft is parked"
    );
    assert!(h.requests().is_empty(), "nothing to evaluate for box");
    assert_eq!(
        h.cursor(&vcx).as_deref(),
        Some("box_fit"),
        "the graph cursor follows"
    );
    // A late answer for repo's evaluation paints nothing under box.
    h.deliver(
        &mut vcx,
        Delivery::Calibration(evaluate_outcome(tag, "repo_fit", "repo", 0.0101)),
    );
    assert_eq!(h.draft_fit_level(&vcx), None);

    h.press(&mut vcx, "[");
    assert_eq!(
        h.dispatched().last().map(String::as_str),
        Some("calibration::fit_prev")
    );
    assert_eq!(h.fit_stage(&vcx).as_deref(), Some("repo_fit"));
    assert_eq!(h.draft_params(&vcx, "repo_fit"), Some(stepped.clone()));
    let evals = evaluates(&h.requests());
    assert_eq!(evals.len(), 1, "the draft is evaluated again on return");
    assert_eq!(evals[0].2, stepped);
    h.deliver(
        &mut vcx,
        Delivery::Calibration(evaluate_outcome(evals[0].0, "repo_fit", "repo", 0.0101)),
    );
    assert_eq!(h.draft_fit_level(&vcx), Some(0.0101));
    // `]` twice wraps back around.
    h.press(&mut vcx, "]");
    h.press(&mut vcx, "]");
    assert_eq!(h.fit_stage(&vcx).as_deref(), Some("repo_fit"));
    h.requests();

    // Leave to the graph and come back: the draft is there.
    h.press(&mut vcx, "escape");
    assert_eq!(h.fit_stage(&vcx), None);
    assert_eq!(h.draft_params(&vcx, "repo_fit"), Some(stepped.clone()));
    h.press(&mut vcx, "enter");
    assert_eq!(h.fit_stage(&vcx).as_deref(), Some("repo_fit"));
    assert_eq!(h.draft_params(&vcx, "repo_fit"), Some(stepped.clone()));
    assert_eq!(evaluates(&h.requests()).len(), 1);

    // Hidden, an edit updates the draft but evaluates nothing; shown, one
    // evaluation goes out for it.
    h.set_visible(&mut vcx, false);
    assert_eq!(
        h.fit_cursor(&vcx),
        Some(0),
        "a reopened view starts at the top"
    );
    assert!(h.act(&mut vcx, "calibration::param_step_up"));
    let params = h.draft_params(&vcx, "repo_fit").expect("a draft");
    assert!(close(params[0], 0.01 + BP), "{params:?}");
    assert!(
        close(params[1], 0.01 + BP),
        "the earlier step stands: {params:?}"
    );
    assert!(h.requests().is_empty(), "hidden tiles run nothing");
    h.set_visible(&mut vcx, true);
    let evals = evaluates(&h.requests());
    assert_eq!(evals.len(), 1);
    assert_eq!(evals[0].2, params);
}

/// A followed group's scope moving to another underlying closes the view,
/// drops the draft (SPX's parameters are not NDX's) and forgets the
/// evaluation in flight, so its late answer paints nothing; the view
/// reopened under NDX starts clean.
#[gpui::test]
fn a_scope_flip_closes_the_view_and_drops_the_draft(cx: &mut gpui::TestAppContext) {
    let (h, mut vcx) = open_with(cx, Some(builtin_config()), None);
    h.follow_a(&mut vcx);
    h.flip_to(&mut vcx, "SPX");
    h.load_fits(&mut vcx, "SPX");
    assert_eq!(h.command(&mut vcx, "fit repo_fit"), Ok(()));
    assert_eq!(h.title(&vcx), "Calibration \u{b7} SPX \u{203a} repo_fit");
    h.press(&mut vcx, "l");
    let tag = evaluates(&h.requests())[0].0;
    assert_eq!(h.evaluate_tag(&vcx), Some(tag));

    h.flip_to(&mut vcx, "NDX");
    assert_eq!(h.title(&vcx), "Calibration \u{b7} NDX");
    assert_eq!(h.fit_stage(&vcx), None, "the view closed");
    assert_eq!(h.key_context(&vcx), graph());
    assert_eq!(h.draft_params(&vcx, "repo_fit"), None, "the draft is gone");
    assert_eq!(h.evaluate_tag(&vcx), None);
    h.deliver(
        &mut vcx,
        Delivery::Calibration(evaluate_outcome(tag, "repo_fit", "repo", 0.0101)),
    );
    assert_eq!(h.draft_fit_level(&vcx), None);
    let reqs = h.requests();
    let (asked, after) = h.answer_all_from(&mut vcx, reqs, "NDX");
    assert_eq!(asked.len(), 3);
    let runs = calibrates(&after);
    assert_eq!(runs.len(), 1, "{after:?}");
    h.deliver(
        &mut vcx,
        Delivery::Calibration(run_outcome(
            KEY,
            runs[0].tag,
            vec![points_result(), fit_result("repo_fit", "repo", 0.03)],
        )),
    );
    assert_eq!(h.command(&mut vcx, "fit repo_fit"), Ok(()));
    assert_eq!(h.draft_params(&vcx, "repo_fit"), None);
    assert_eq!(h.draft_fit_level(&vcx), None);
    assert_eq!(h.fit_row_values(&vcx)[0], "3.00%", "NDX's filter");
}

/// The session table carries every draft under `drafts.<stage>` and the
/// open view under `fit`; a tile restored from it reopens the view on the
/// stage with the draft and the residual toggle as saved, and a draft
/// whose knot count the stage no longer has is dropped.
#[gpui::test]
fn the_draft_and_the_open_view_round_trip_through_the_session(cx: &mut gpui::TestAppContext) {
    let (h, mut vcx) = open_spx(cx, Some("repo_fit"));
    h.load_fits(&mut vcx, "SPX");
    h.press(&mut vcx, "enter");
    h.press(&mut vcx, "l");
    h.press(&mut vcx, "v");
    let stepped = h.draft_params(&vcx, "repo_fit").expect("a draft");
    let record = h.serialize(&vcx);
    assert_eq!(record["underlying"].as_str(), Some("SPX"));
    assert_eq!(record["cursor"].as_str(), Some("repo_fit"));
    let draft = record["drafts"]["repo_fit"]["params"]
        .as_array()
        .expect("the draft's params");
    assert_eq!(draft.len(), 6);
    assert!(close(draft[0].as_float().unwrap(), 0.01 + BP), "{draft:?}");
    assert_eq!(
        record["drafts"]["repo_fit"]["underlying"].as_str(),
        Some("SPX"),
        "a draft is bound to the underlying it was made under"
    );
    assert_eq!(record["fit"]["stage"].as_str(), Some("repo_fit"));
    assert_eq!(record["fit"]["residuals"].as_bool(), Some(false));
    assert_eq!(record["fit"]["underlying"].as_str(), Some("SPX"));

    // Closed, the view leaves the record and the draft stays in it.
    h.press(&mut vcx, "escape");
    let closed = h.serialize(&vcx);
    assert!(closed.get("fit").is_none(), "{closed:?}");
    assert!(closed["drafts"]["repo_fit"]["params"].is_array());

    // A tile restored from the open record.
    let (h, mut vcx) = open_with(cx, Some(builtin_config()), Some(record.clone()));
    assert_eq!(h.fit_stage(&vcx).as_deref(), Some("repo_fit"));
    assert_eq!(h.title(&vcx), "Calibration \u{b7} SPX \u{203a} repo_fit");
    assert_eq!(h.key_context(&vcx), fit());
    assert_eq!(h.fit_residuals(&vcx), Some(false));
    assert_eq!(h.draft_params(&vcx, "repo_fit"), Some(stepped.clone()));
    assert_eq!(
        h.fit_row_values(&vcx)[0],
        "1.01%",
        "the draft's value shows"
    );
    // The first load keeps the restored draft; the run's answer evaluates
    // it so its curve paints.
    let (asked, after) = h.answer_all(&mut vcx, "SPX");
    assert_eq!(asked.len(), 3);
    let runs = calibrates(&after);
    assert_eq!(runs.len(), 1, "{after:?}");
    assert_eq!(h.draft_params(&vcx, "repo_fit"), Some(stepped.clone()));
    h.deliver(
        &mut vcx,
        Delivery::Calibration(run_outcome(
            KEY,
            runs[0].tag,
            vec![points_result(), fit_result("repo_fit", "repo", 0.01)],
        )),
    );
    let evals = evaluates(&h.requests());
    assert_eq!(
        evals.len(),
        1,
        "the restored draft is evaluated once a fit is in"
    );
    assert_eq!(evals[0].2, stepped);
    assert_eq!(h.serialize(&vcx), record);

    // A draft of the wrong shape is not restored; the view still opens.
    let mut stale = record.clone();
    stale["drafts"]["repo_fit"]["params"] =
        toml::Value::Array(vec![toml::Value::Float(0.01), toml::Value::Float(0.02)]);
    let (h, vcx) = open_with(cx, Some(builtin_config()), Some(stale));
    assert_eq!(h.fit_stage(&vcx).as_deref(), Some("repo_fit"));
    assert_eq!(
        h.draft_params(&vcx, "repo_fit"),
        None,
        "two params, six knots"
    );
    assert!(h.serialize(&vcx).get("drafts").is_none());

    // A record naming a stage the pipeline lacks as the view opens the graph.
    let mut gone = record.clone();
    gone["fit"]["stage"] = toml::Value::String("nope".into());
    let (h, vcx) = open_with(cx, Some(builtin_config()), Some(gone));
    assert_eq!(h.fit_stage(&vcx), None);
    assert_eq!(h.key_context(&vcx), graph());
}

/// `:fit <stage>` opens the view (refused by name for a stage that is not
/// a fit or not in the pipeline), `:graph` returns to the graph, and the
/// line completes fit stage names after `fit `.
#[gpui::test]
fn colon_fit_and_graph_switch_views(cx: &mut gpui::TestAppContext) {
    let (h, mut vcx) = open_spx(cx, Some("parity"));
    h.load_fits(&mut vcx, "SPX");
    assert_eq!(
        h.completions(&vcx, ""),
        ["run", "publish", "pipeline", "layout", "fit", "graph"]
    );
    assert_eq!(h.completions(&vcx, "fit "), ["repo_fit", "box_fit"]);
    assert_eq!(
        h.command(&mut vcx, "fit parity"),
        Err("parity is not a fit stage".to_string())
    );
    assert_eq!(
        h.command(&mut vcx, "fit nope"),
        Err("unknown stage 'nope'".to_string())
    );
    assert_eq!(
        h.command(&mut vcx, "fit"),
        Err("usage: :fit <stage>".to_string())
    );
    assert_eq!(h.fit_stage(&vcx), None);
    assert_eq!(h.command(&mut vcx, "fit box_fit"), Ok(()));
    assert_eq!(h.fit_stage(&vcx).as_deref(), Some("box_fit"));
    assert_eq!(h.cursor(&vcx).as_deref(), Some("box_fit"));
    assert_eq!(h.key_context(&vcx), fit());
    assert_eq!(
        h.command(&mut vcx, "fit repo_fit"),
        Ok(()),
        "switches in place"
    );
    assert_eq!(h.fit_stage(&vcx).as_deref(), Some("repo_fit"));
    assert_eq!(
        h.command(&mut vcx, "graph now"),
        Err("usage: :graph".to_string())
    );
    assert_eq!(h.command(&mut vcx, "graph"), Ok(()));
    assert_eq!(h.fit_stage(&vcx), None);
    assert_eq!(h.cursor(&vcx).as_deref(), Some("repo_fit"));
    assert_eq!(h.command(&mut vcx, "graph"), Ok(()), "already there");
    // Without a live pipeline there is nothing to open.
    h.set_config(&mut vcx, super::harness::dropped_config());
    assert_eq!(
        h.command(&mut vcx, "fit repo_fit"),
        Err(crate::core::menu::NO_PIPELINE.to_string())
    );
}

/// A dropped draft takes its answer with it: an evaluation still out when
/// `shift+r` reverts, when `h` steps back onto the filter, or when a
/// refused resubmission supersedes it, lands on nothing, so no dashed
/// curve ever paints without a draft behind it.
#[gpui::test]
fn a_late_evaluate_answer_after_revert_paints_nothing(cx: &mut gpui::TestAppContext) {
    let (h, mut vcx) = open_spx(cx, Some("repo_fit"));
    h.load_fits(&mut vcx, "SPX");
    h.press(&mut vcx, "enter");

    // Revert with the answer still out.
    h.press(&mut vcx, "l");
    let tag = evaluates(&h.requests())[0].0;
    h.press(&mut vcx, "shift-r");
    assert_eq!(h.draft_params(&vcx, "repo_fit"), None);
    h.deliver(
        &mut vcx,
        Delivery::Calibration(evaluate_outcome(tag, "repo_fit", "repo", 0.0101)),
    );
    assert_eq!(h.draft_fit_level(&vcx), None, "no draft, no curve");
    assert_eq!(h.fit_slot_labels(&mut vcx), ["repo", "filter", "residual"]);

    // Back onto the filter with the answer still out.
    h.press(&mut vcx, "l");
    let tag = evaluates(&h.requests())[0].0;
    h.press(&mut vcx, "h");
    assert_eq!(h.draft_params(&vcx, "repo_fit"), None);
    assert!(evaluates(&h.requests()).is_empty());
    h.deliver(
        &mut vcx,
        Delivery::Calibration(evaluate_outcome(tag, "repo_fit", "repo", 0.0101)),
    );
    assert_eq!(h.draft_fit_level(&vcx), None);
    assert_eq!(h.fit_slot_labels(&mut vcx), ["repo", "filter", "residual"]);

    // A refused resubmission forgets the one before it: the draft has
    // moved on from what that one evaluated.
    h.press(&mut vcx, "l");
    let first = evaluates(&h.requests())[0].0;
    h.data.fill_for_tests();
    h.press(&mut vcx, "l");
    assert_eq!(h.notices(&vcx), vec!["calibration queue full".to_string()]);
    assert_eq!(h.evaluate_tag(&vcx), None);
    h.deliver(
        &mut vcx,
        Delivery::Calibration(evaluate_outcome(first, "repo_fit", "repo", 0.0101)),
    );
    assert_eq!(
        h.draft_fit_level(&vcx),
        None,
        "the first step's curve is not the two-step draft's"
    );
    let params = h.draft_params(&vcx, "repo_fit").expect("the draft stands");
    assert!(close(params[0], 0.01 + 2.0 * BP), "{params:?}");
    // The undo back onto the filter drops the draft the same way; a
    // reverted draft's later answer still paints nothing after a new
    // draft is made and answered under its own tag.
    h.press(&mut vcx, "u");
    h.press(&mut vcx, "u");
    assert_eq!(h.draft_params(&vcx, "repo_fit"), None);
    assert_eq!(h.draft_fit_level(&vcx), None);
}

/// A scope flip while a value is being typed: the view closes with the
/// field, which is blurred in its own window on a deferral rather than
/// dropped focused, so the keyboard still routes to the graph afterwards.
#[gpui::test]
fn a_scope_flip_while_typing_blurs_the_field_and_the_keys_still_route(
    cx: &mut gpui::TestAppContext,
) {
    let (h, mut vcx) = open_with(cx, Some(builtin_config()), None);
    h.follow_a(&mut vcx);
    h.flip_to(&mut vcx, "SPX");
    h.load_fits(&mut vcx, "SPX");
    assert_eq!(h.command(&mut vcx, "fit repo_fit"), Ok(()));
    h.press(&mut vcx, "i");
    assert_eq!(h.key_context(&vcx), fit_insert());
    assert!(h.holds_focus(&mut vcx), "the field holds the keyboard");

    h.flip_to(&mut vcx, "NDX");
    assert_eq!(h.fit_stage(&vcx), None, "the view closed");
    assert_eq!(h.key_context(&vcx), graph());
    assert!(!h.holds_focus(&mut vcx), "the field is gone");
    h.draw(&mut vcx);
    // The graph's keys route again: `l` from repo_fit reaches its consumer.
    assert_eq!(h.cursor(&vcx).as_deref(), Some("repo_fit"));
    h.press(&mut vcx, "l");
    assert_eq!(
        h.dispatched().last().map(String::as_str),
        Some("calibration::cursor_right")
    );
    assert_eq!(h.cursor(&vcx).as_deref(), Some("repo_curve"));
    // The keyboard route is unchanged: `escape` cancels the typing alone.
    let reqs = h.requests();
    let (asked, after) = h.answer_all_from(&mut vcx, reqs, "NDX");
    assert_eq!(asked.len(), 3);
    let runs = calibrates(&after);
    h.deliver(
        &mut vcx,
        Delivery::Calibration(run_outcome(
            KEY,
            runs[0].tag,
            vec![points_result(), fit_result("repo_fit", "repo", 0.03)],
        )),
    );
    assert_eq!(h.command(&mut vcx, "fit repo_fit"), Ok(()));
    h.press(&mut vcx, "i");
    assert_eq!(h.key_context(&vcx), fit_insert());
    h.press(&mut vcx, "escape");
    assert_eq!(h.key_context(&vcx), fit());
    assert!(!h.holds_focus(&mut vcx));
}

/// A session saved under SPX restored on a tile that comes to show NDX:
/// the draft and the view are bound to SPX, so neither is adopted, the
/// graph shows, nothing is evaluated after NDX's first run, and the record
/// no longer carries them. A tile that adopted them under its own SPX and
/// is then flipped to NDX drops them the same way.
#[gpui::test]
fn a_session_saved_under_spx_is_not_restored_under_ndx(cx: &mut gpui::TestAppContext) {
    let (h, mut vcx) = open_spx(cx, Some("repo_fit"));
    h.load_fits(&mut vcx, "SPX");
    h.press(&mut vcx, "enter");
    h.press(&mut vcx, "l");
    let record = h.serialize(&vcx);
    assert_eq!(
        record["drafts"]["repo_fit"]["underlying"].as_str(),
        Some("SPX")
    );

    // A following tile has no underlying of its own until its group's
    // scope names one; the record's drafts and view wait, bound to SPX.
    let mut following = record.clone();
    following.remove("underlying");
    let (h, mut vcx) = open_with(cx, Some(builtin_config()), Some(following));
    assert_eq!(h.fit_stage(&vcx), None, "nothing to adopt yet");
    assert!(
        h.serialize(&vcx).get("drafts").is_some(),
        "parked, still saved"
    );
    h.follow_a(&mut vcx);
    h.flip_to(&mut vcx, "NDX");
    assert_eq!(h.title(&vcx), "Calibration \u{b7} NDX");
    assert_eq!(
        h.fit_stage(&vcx),
        None,
        "SPX's view does not open under NDX"
    );
    assert_eq!(h.key_context(&vcx), graph());
    assert_eq!(h.draft_params(&vcx, "repo_fit"), None);
    let saved = h.serialize(&vcx);
    assert!(saved.get("drafts").is_none(), "{saved:?}");
    assert!(saved.get("fit").is_none(), "{saved:?}");
    let reqs = h.requests();
    let (asked, after) = h.answer_all_from(&mut vcx, reqs, "NDX");
    assert_eq!(asked.len(), 3);
    let runs = calibrates(&after);
    assert_eq!(runs.len(), 1, "{after:?}");
    h.deliver(
        &mut vcx,
        Delivery::Calibration(run_outcome(
            KEY,
            runs[0].tag,
            vec![points_result(), fit_result("repo_fit", "repo", 0.03)],
        )),
    );
    assert!(
        evaluates(&h.requests()).is_empty(),
        "nothing is evaluated for NDX"
    );
    assert_eq!(h.command(&mut vcx, "fit repo_fit"), Ok(()));
    assert_eq!(h.draft_params(&vcx, "repo_fit"), None);
    assert_eq!(h.fit_row_values(&vcx)[0], "3.00%", "NDX's filter alone");

    // Adopted under the tile's own SPX, then flipped to NDX: gone.
    let (h, mut vcx) = open_with(cx, Some(builtin_config()), Some(record));
    assert_eq!(h.fit_stage(&vcx).as_deref(), Some("repo_fit"));
    assert!(h.draft_params(&vcx, "repo_fit").is_some());
    h.follow_a(&mut vcx);
    h.flip_to(&mut vcx, "NDX");
    assert_eq!(h.fit_stage(&vcx), None);
    assert_eq!(h.draft_params(&vcx, "repo_fit"), None);
    assert!(h.serialize(&vcx).get("drafts").is_none());
}

/// The builtin with repo_fit's `process_noise` changed: the stage's
/// definition moves, its knots do not.
fn noisier_repo_fit() -> CalibrationConfig {
    let text = BUILTIN_CALIBRATION.replacen(
        "process_noise     = 1.0e-4",
        "process_noise     = 2.0e-4",
        1,
    );
    assert_ne!(text, BUILTIN_CALIBRATION);
    let config = config_from(&text);
    assert!(config.diagnostics.is_empty(), "{:?}", config.diagnostics);
    config
}

/// The builtin with box_fit's `process_noise` changed (the second such
/// line; repo_fit's stands): box_fit, box_curve and publish go stale,
/// repo_fit and repo_curve do not.
fn noisier_box_fit_text() -> String {
    let (head, tail) = BUILTIN_CALIBRATION
        .split_once("[stages.box_fit]")
        .expect("the box fit's table");
    let tail = tail.replacen(
        "process_noise     = 1.0e-4",
        "process_noise     = 2.0e-4",
        1,
    );
    let text = format!("{head}[stages.box_fit]{tail}");
    assert_ne!(text, BUILTIN_CALIBRATION);
    text
}

fn noisier_box_fit() -> CalibrationConfig {
    let config = config_from(&noisier_box_fit_text());
    assert!(config.diagnostics.is_empty(), "{:?}", config.diagnostics);
    config
}

/// The builtin with repo_fit's knots cut to five (the first `knots` line
/// is repo_fit's; box_fit keeps six).
fn fewer_repo_knots() -> CalibrationConfig {
    let text = BUILTIN_CALIBRATION.replacen(
        "knots             = [0.25, 0.5, 1.0, 2.0, 3.0, 5.0]",
        "knots             = [0.5, 1.0, 2.0, 3.0, 5.0]",
        1,
    );
    assert_ne!(text, BUILTIN_CALIBRATION);
    let config = config_from(&text);
    assert!(config.diagnostics.is_empty(), "{:?}", config.diagnostics);
    config
}

/// A config push keeps the view, its draft and its curve while the stage
/// survives with the knot count it opened on (its result going stale as
/// on the graph); a push that changes the knots closes the view under a
/// status notice and drops its draft, a parked draft of an untouched
/// stage standing.
#[gpui::test]
fn a_config_push_keeps_the_view_while_the_stage_keeps_its_knots(cx: &mut gpui::TestAppContext) {
    let (h, mut vcx) = open_spx(cx, Some("repo_fit"));
    h.load_fits(&mut vcx, "SPX");
    h.press(&mut vcx, "enter");
    // A parked draft on box_fit, then back to repo_fit with one of its own.
    h.press(&mut vcx, "]");
    h.press(&mut vcx, "l");
    h.requests();
    h.press(&mut vcx, "[");
    h.press(&mut vcx, "l");
    let tag = evaluates(&h.requests())[0].0;
    h.deliver(
        &mut vcx,
        Delivery::Calibration(evaluate_outcome(tag, "repo_fit", "repo", 0.0101)),
    );
    // A second step, its evaluation still out when the push lands.
    h.press(&mut vcx, "l");
    let out = evaluates(&h.requests())[0].0;
    assert_eq!(h.evaluate_tag(&vcx), Some(out));
    let stepped = h.draft_params(&vcx, "repo_fit").expect("a draft");

    h.set_config(&mut vcx, noisier_repo_fit());
    assert_eq!(
        h.fit_stage(&vcx).as_deref(),
        Some("repo_fit"),
        "the view stays"
    );
    assert_eq!(h.draft_params(&vcx, "repo_fit"), Some(stepped.clone()));
    assert_eq!(h.draft_fit_level(&vcx), Some(0.0101), "the curve stays");
    assert_eq!(h.card_tone(&vcx, "repo_fit"), Tone::Stale);
    assert_eq!(h.fit_row_values(&vcx)[0], "1.02%");
    assert!(h.notices(&vcx).is_empty(), "{:?}", h.notices(&vcx));
    // The evaluation out was computed over the old definition: forgotten,
    // so its answer cannot paint over the card that says stale.
    assert_eq!(h.evaluate_tag(&vcx), None);
    h.deliver(
        &mut vcx,
        Delivery::Calibration(evaluate_outcome(out, "repo_fit", "repo", 0.0102)),
    );
    assert_eq!(
        h.draft_fit_level(&vcx),
        Some(0.0101),
        "the stale answer painted nothing"
    );

    h.set_config(&mut vcx, fewer_repo_knots());
    assert_eq!(h.fit_stage(&vcx), None, "five knots are not six");
    assert_eq!(h.key_context(&vcx), graph());
    assert_eq!(h.cursor(&vcx).as_deref(), Some("repo_fit"));
    assert_eq!(h.title(&vcx), "Calibration \u{b7} SPX");
    assert_eq!(
        h.notices(&vcx),
        vec!["repo_fit changed \u{2014} fit view closed".to_string()]
    );
    assert_eq!(h.draft_params(&vcx, "repo_fit"), None, "its draft went");
    assert!(
        h.draft_params(&vcx, "box_fit").is_some(),
        "box_fit's parked draft stands"
    );
    let saved = h.serialize(&vcx);
    assert!(saved["drafts"].get("repo_fit").is_none(), "{saved:?}");
    assert!(saved["drafts"].get("box_fit").is_some());
    // A late answer for the closed view paints nothing when it reopens
    // on the reshaped stage.
    h.press(&mut vcx, "enter");
    assert_eq!(h.fit_stage(&vcx).as_deref(), Some("repo_fit"));
    assert_eq!(h.draft_params(&vcx, "repo_fit"), None);
    assert_eq!(h.draft_fit_level(&vcx), None);
}

/// The engine's answer to a `Seed` of `stage` at `params`: the stage and
/// its downstream, as given.
fn seed_outcome(
    tag: u64,
    stage: &str,
    params: Vec<f64>,
    stages: Vec<StageResult>,
) -> CalibrationOutcome {
    CalibrationOutcome {
        key: KEY,
        tag,
        submitted: Instant::now(),
        action: RunAction::Seed {
            stage: stage.into(),
            params,
        },
        stages,
        publish_rows: None,
    }
}

/// The engine's answer to a publish from a draft: the publish stage and
/// one document per series.
fn draft_publish_outcome(
    tag: u64,
    stage: &str,
    params: Vec<f64>,
    rows: Vec<DocumentRows>,
) -> CalibrationOutcome {
    CalibrationOutcome {
        key: KEY,
        tag,
        submitted: Instant::now(),
        action: RunAction::Publish {
            from: PublishSource::Draft {
                stage: stage.into(),
                params,
            },
        },
        stages: vec![result("publish", "2 series")],
        publish_rows: Some(rows),
    }
}

/// The `Seed` requests among `reqs`, as `(tag, stage, params)`.
fn seeds(reqs: &[Request]) -> Vec<(u64, String, Vec<f64>)> {
    calibrates(reqs)
        .into_iter()
        .filter_map(|r| match &r.action {
            RunAction::Seed { stage, params } => Some((r.tag, stage.clone(), params.clone())),
            _ => None,
        })
        .collect()
}

fn upload_count(reqs: &[Request]) -> usize {
    reqs.iter()
        .filter(|r| matches!(r, Request::Upload(_)))
        .count()
}

impl Harness {
    /// `y` on `payload`, through the confirm bar's host door: what the
    /// bar's key hands the tile when the question is answered yes.
    fn confirm_yes(&self, vcx: &mut gpui::VisualTestContext, payload: Pending) {
        vcx.update(|window, cx| {
            self.tile
                .update(cx, |t, cx| ConfirmHost::confirmed(t, payload, window, cx))
        });
        vcx.run_until_parked();
    }

    /// The pane's stat row `name`, as shown.
    fn fit_stat(&self, vcx: &gpui::VisualTestContext, name: &str) -> Option<String> {
        self.tile.read_with(vcx, |t, cx| {
            t.fit_rows(cx)
                .iter()
                .find(|r| r.name == name)
                .map(|r| r.value.to_string())
        })
    }
}

/// In the fit view `p` asks from the filter as on the graph until there
/// is a draft; with one it names the draft's series and says so, and `y`
/// sends `Publish { from: Draft { stage, params } }` with the parameters
/// captured when the question was armed. The answer uploads as a filter
/// publish does, and the draft stands: only a seed consumes it.
#[gpui::test]
fn p_in_the_fit_view_publishes_from_the_draft_and_names_it(cx: &mut gpui::TestAppContext) {
    let (h, mut vcx) = open_spx(cx, Some("repo_fit"));
    h.load_fits(&mut vcx, "SPX");
    h.press(&mut vcx, "enter");
    h.press(&mut vcx, "p");
    assert_eq!(
        h.dispatched().last().map(String::as_str),
        Some("calibration::publish")
    );
    assert_eq!(
        h.confirm_text(&vcx).as_deref(),
        Some("Publish repo, box for SPX to sophis? y/n"),
        "no draft: the filter publish, as on the graph"
    );
    h.press(&mut vcx, "n");
    assert_eq!(h.confirm_text(&vcx), None);

    h.press(&mut vcx, "j");
    h.press(&mut vcx, "l");
    let draft = h.draft_params(&vcx, "repo_fit").expect("a draft");
    h.requests();
    h.press(&mut vcx, "p");
    assert_eq!(
        h.confirm_text(&vcx).as_deref(),
        Some("Publish repo curve for SPX to sophis from draft? y/n")
    );
    assert_eq!(h.key_context(&vcx), fit_insert(), "the bar holds the keys");
    assert!(h.requests().is_empty(), "nothing goes out before y");
    h.press(&mut vcx, "y");
    assert_eq!(h.confirm_text(&vcx), None);
    assert_eq!(h.key_context(&vcx), fit());
    let reqs = h.requests();
    let publish = calibrates(&reqs);
    assert_eq!(publish.len(), 1, "{reqs:?}");
    assert_eq!(
        publish[0].action,
        RunAction::Publish {
            from: PublishSource::Draft {
                stage: "repo_fit".into(),
                params: draft.clone(),
            }
        }
    );
    assert_eq!(publish[0].underlying, "SPX");
    assert_eq!(
        publish[0].inputs.len(),
        3,
        "the documents in hand ride along"
    );
    assert_eq!(
        h.draft_params(&vcx, "repo_fit"),
        Some(draft.clone()),
        "a publish keeps the draft"
    );
    assert!(h.notices(&vcx).is_empty(), "{:?}", h.notices(&vcx));

    h.deliver(
        &mut vcx,
        Delivery::Calibration(draft_publish_outcome(
            publish[0].tag,
            "repo_fit",
            draft.clone(),
            vec![rates_doc("SPX", "repo"), rates_doc("SPX", "box")],
        )),
    );
    let reqs = h.requests();
    assert_eq!(upload_count(&reqs), 2, "{reqs:?}");
    assert_eq!(h.card_status(&vcx, "publish"), "09:30:15 \u{b7} 2 series");
    assert_eq!(h.draft_params(&vcx, "repo_fit"), Some(draft));
    assert_eq!(
        h.result_fit_level(&vcx, "repo_fit"),
        Some(0.01),
        "the filter stands: a publish seeds nothing"
    );
    // The next `p` asks from the draft again.
    h.press(&mut vcx, "p");
    assert_eq!(
        h.confirm_text(&vcx).as_deref(),
        Some("Publish repo curve for SPX to sophis from draft? y/n")
    );
    h.press(&mut vcx, "n");
}

/// `y` sends a draft's publish or seed only while the draft still holds
/// the parameters the question captured: answered (through the confirm
/// bar's host door, since every key and press reaching the tile under an
/// armed question answers it) with parameters the draft has moved off, the
/// publish is refused `draft changed — press p again`; with the view
/// closed under a seed question, the seed is refused `draft changed —
/// press s again`, the draft named before the view. Nothing goes out.
#[gpui::test]
fn y_is_refused_when_the_draft_changed_since_the_prompt(cx: &mut gpui::TestAppContext) {
    let (h, mut vcx) = open_spx(cx, Some("repo_fit"));
    h.load_fits(&mut vcx, "SPX");
    h.press(&mut vcx, "enter");
    h.press(&mut vcx, "l");
    let asked = h.draft_params(&vcx, "repo_fit").expect("a draft");
    h.press(&mut vcx, "p");
    assert_eq!(
        h.confirm_text(&vcx).as_deref(),
        Some("Publish repo curve for SPX to sophis from draft? y/n")
    );
    h.press(&mut vcx, "n");
    h.press(&mut vcx, "l");
    h.requests();
    h.confirm_yes(
        &mut vcx,
        Pending::Publish {
            target: "sophis".into(),
            document: "rate_curve".into(),
            underlying: "SPX".into(),
            source: PublishSource::Draft {
                stage: "repo_fit".into(),
                params: asked.clone(),
            },
        },
    );
    assert_eq!(
        h.notices(&vcx),
        vec!["draft changed \u{2014} press p again".to_string()]
    );
    let reqs = h.requests();
    assert!(calibrates(&reqs).is_empty(), "nothing went out: {reqs:?}");

    // The view closed under a seed question: the draft's change is the
    // answer, not the view's absence.
    let moved = h.draft_params(&vcx, "repo_fit").expect("a draft");
    h.press(&mut vcx, "escape");
    assert_eq!(h.fit_stage(&vcx), None);
    h.confirm_yes(
        &mut vcx,
        Pending::Seed {
            stage: "repo_fit".into(),
            params: moved,
        },
    );
    assert_eq!(
        h.notices(&vcx),
        vec!["draft changed \u{2014} press s again".to_string()]
    );
    let reqs = h.requests();
    assert!(calibrates(&reqs).is_empty(), "nothing went out: {reqs:?}");
}

/// A config push that closes the view and drops its draft withdraws a
/// question armed about that draft: the bar goes, `y` lands on nothing,
/// and asked again the question is about the filter.
#[gpui::test]
fn a_push_that_drops_the_draft_withdraws_its_question(cx: &mut gpui::TestAppContext) {
    let (h, mut vcx) = open_spx(cx, Some("repo_fit"));
    h.load_fits(&mut vcx, "SPX");
    h.press(&mut vcx, "enter");
    h.press(&mut vcx, "l");
    h.requests();
    h.press(&mut vcx, "p");
    assert_eq!(
        h.confirm_text(&vcx).as_deref(),
        Some("Publish repo curve for SPX to sophis from draft? y/n")
    );

    h.set_config(&mut vcx, fewer_repo_knots());
    assert_eq!(h.fit_stage(&vcx), None, "the view closed");
    assert_eq!(h.draft_params(&vcx, "repo_fit"), None, "the draft went");
    assert_eq!(h.confirm_text(&vcx), None, "the question went with it");
    assert_eq!(
        h.notices(&vcx),
        vec!["repo_fit changed \u{2014} fit view closed".to_string()]
    );
    h.press(&mut vcx, "y");
    let reqs = h.requests();
    assert!(calibrates(&reqs).is_empty(), "nothing went out: {reqs:?}");
    assert_eq!(h.key_context(&vcx), graph());

    // Asked again, the question is about the filter, and `y` sends that.
    h.press(&mut vcx, "p");
    assert_eq!(
        h.confirm_text(&vcx).as_deref(),
        Some("Publish repo, box for SPX to sophis? y/n")
    );
    h.press(&mut vcx, "y");
    let reqs = h.requests();
    let publish = calibrates(&reqs);
    assert_eq!(publish.len(), 1, "{reqs:?}");
    assert_eq!(
        publish[0].action,
        RunAction::Publish {
            from: PublishSource::Filter
        }
    );
}

/// `s` asks `Replace the {stage} filter state with the draft? y/n`; `y`
/// sends `Seed { stage, params }` on the user lane and the draft stands
/// until the answer, which replaces the touched stages' results as any
/// outcome does, drops the draft and its curve, and notes `seeded
/// HH:MM:SS` on the card and the pane's last-run row until the next
/// outcome touches the stage. A refused seed is a danger notice, the
/// draft kept.
#[gpui::test]
fn s_seeds_after_confirmation_and_the_answer_drops_the_draft(cx: &mut gpui::TestAppContext) {
    let (h, mut vcx) = open_spx(cx, Some("repo_fit"));
    h.load_fits(&mut vcx, "SPX");
    h.press(&mut vcx, "enter");
    h.press(&mut vcx, "j");
    h.press(&mut vcx, "l");
    let draft = h.draft_params(&vcx, "repo_fit").expect("a draft");
    let evaluate = evaluates(&h.requests())[0].0;
    h.press(&mut vcx, "s");
    assert_eq!(
        h.dispatched().last().map(String::as_str),
        Some("calibration::seed")
    );
    assert_eq!(
        h.confirm_text(&vcx).as_deref(),
        Some("Replace the repo_fit filter state with the draft? y/n")
    );
    assert!(h.requests().is_empty(), "nothing goes out before y");
    h.press(&mut vcx, "y");
    assert_eq!(h.confirm_text(&vcx), None);
    assert_eq!(h.key_context(&vcx), fit());
    let reqs = h.requests();
    let sent = seeds(&reqs);
    assert_eq!(sent.len(), 1, "{reqs:?}");
    let (tag, stage, params) = &sent[0];
    assert!(*tag > evaluate, "the user lane takes the next tag");
    assert_eq!(stage, "repo_fit");
    assert_eq!(*params, draft);
    assert_eq!(calibrates(&reqs)[0].underlying, "SPX");
    assert_eq!(calibrates(&reqs)[0].inputs.len(), 3);
    assert_eq!(
        h.draft_params(&vcx, "repo_fit"),
        Some(draft.clone()),
        "the draft stands until the answer"
    );
    assert!(h.notices(&vcx).is_empty(), "{:?}", h.notices(&vcx));

    h.deliver(
        &mut vcx,
        Delivery::Calibration(seed_outcome(
            *tag,
            "repo_fit",
            draft.clone(),
            vec![
                fit_result("repo_fit", "repo", 0.0101),
                result("repo_curve", "61 points"),
                result("publish", "2 series"),
            ],
        )),
    );
    assert_eq!(
        h.result_fit_level(&vcx, "repo_fit"),
        Some(0.0101),
        "the filter is the draft's now"
    );
    assert_eq!(
        h.card_status(&vcx, "repo_curve"),
        "09:30:15 \u{b7} 61 points"
    );
    assert_eq!(h.draft_params(&vcx, "repo_fit"), None, "the draft went");
    assert_eq!(h.draft_fit_level(&vcx), None, "and its curve");
    assert_eq!(h.fit_slot_labels(&mut vcx), ["repo", "filter", "residual"]);
    assert_eq!(
        h.fit_row_values(&vcx)[1],
        "1.01%",
        "the pane shows the filter"
    );
    let full = h.card_status_full(&vcx, "repo_fit");
    let (text, time) = full.rsplit_once(' ').expect("the time ends the status");
    assert_eq!(text, "09:30:15 \u{b7} 6 knots \u{b7} seeded");
    assert!(is_hms(time), "{time}");
    assert_eq!(
        h.fit_stat(&vcx, "last run"),
        Some(format!("09:30:15 \u{b7} seeded {time}"))
    );
    assert_eq!(
        h.card_status_full(&vcx, "box_fit"),
        "09:30:15 \u{b7} 6 knots"
    );
    assert!(h.notices(&vcx).is_empty(), "{:?}", h.notices(&vcx));
    assert!(
        h.requests().is_empty(),
        "nothing is evaluated for a dropped draft"
    );
    // The draft's evaluation answering late paints nothing.
    h.deliver(
        &mut vcx,
        Delivery::Calibration(evaluate_outcome(evaluate, "repo_fit", "repo", 0.0101)),
    );
    assert_eq!(h.draft_fit_level(&vcx), None);

    // The next outcome touching the stage forgets the seed time.
    assert_eq!(h.command(&mut vcx, "run repo_fit"), Ok(()));
    let run = calibrates(&h.requests())[0].tag;
    h.deliver(
        &mut vcx,
        Delivery::Calibration(run_outcome(
            KEY,
            run,
            vec![fit_result("repo_fit", "repo", 0.012)],
        )),
    );
    assert_eq!(
        h.card_status_full(&vcx, "repo_fit"),
        "09:30:15 \u{b7} 6 knots"
    );
    assert_eq!(h.fit_stat(&vcx, "last run").as_deref(), Some("09:30:15"));
    assert_eq!(h.fit_row_values(&vcx)[1], "1.20%");

    // A refused seed is a danger notice; the draft stands and the flight
    // is over, so `s` asks again.
    h.press(&mut vcx, "l");
    let draft = h.draft_params(&vcx, "repo_fit").expect("a draft");
    h.requests();
    h.press(&mut vcx, "s");
    h.press(&mut vcx, "y");
    let tag = seeds(&h.requests())[0].0;
    let reason = "the calibration queue is full; resubmit";
    h.deliver(
        &mut vcx,
        Delivery::Calibration(CalibrationOutcome {
            stages: vec![StageResult {
                name: REQUEST_STAGE.into(),
                status: StageStatus::Failed(reason.into()),
                ran_at: None,
                elapsed: std::time::Duration::ZERO,
                summary: reason.into(),
                payload: StagePayload::None,
            }],
            ..seed_outcome(tag, "repo_fit", draft.clone(), Vec::new())
        }),
    );
    assert_eq!(h.notices(&vcx), vec![reason.to_string()]);
    assert_eq!(h.draft_params(&vcx, "repo_fit"), Some(draft));
    assert_eq!(
        h.card_status_full(&vcx, "repo_fit"),
        "09:30:15 \u{b7} 6 knots"
    );
    h.press(&mut vcx, "s");
    assert!(h.confirm_text(&vcx).is_some(), "the flight is over");
    h.press(&mut vcx, "n");
    assert!(h.requests().is_empty(), "n sends nothing");
}

/// `s` is refused `no draft to seed` while the view shows the filter's
/// own values, `publish in flight` and `seed in flight` while a user
/// action is out (and `p` is refused while a seed is); the palette's
/// `seed` on the graph is refused `open a fit stage first`; the menu's
/// `Seed…` row says why it cannot act.
#[gpui::test]
fn s_is_refused_without_a_draft_or_while_a_user_action_is_in_flight(cx: &mut gpui::TestAppContext) {
    let (h, mut vcx) = open_spx(cx, Some("repo_fit"));
    h.load_fits(&mut vcx, "SPX");
    assert!(h.act(&mut vcx, "calibration::seed"));
    assert_eq!(h.notices(&vcx), vec!["open a fit stage first".to_string()]);
    assert_eq!(h.confirm_text(&vcx), None);
    h.press(&mut vcx, ".");
    assert_eq!(
        h.tile
            .read_with(&vcx, |t, _| t.menu_reason("calibration::seed")),
        Some("open a fit stage and edit a parameter".to_string())
    );
    h.press(&mut vcx, "escape");

    h.press(&mut vcx, "enter");
    h.press(&mut vcx, "s");
    assert_eq!(
        h.dispatched().last().map(String::as_str),
        Some("calibration::seed")
    );
    assert_eq!(h.notices(&vcx), vec!["no draft to seed".to_string()]);
    assert_eq!(h.confirm_text(&vcx), None);
    assert!(h.requests().is_empty());
    h.press(&mut vcx, ".");
    assert_eq!(
        h.tile
            .read_with(&vcx, |t, _| t.menu_reason("calibration::seed")),
        Some("open a fit stage and edit a parameter".to_string())
    );
    h.press(&mut vcx, "escape");

    h.press(&mut vcx, "l");
    let draft = h.draft_params(&vcx, "repo_fit").expect("a draft");
    h.requests();
    h.press(&mut vcx, ".");
    assert_eq!(
        h.tile
            .read_with(&vcx, |t, _| t.menu_reason("calibration::seed")),
        None,
        "a draft: the row is live"
    );
    h.press(&mut vcx, "escape");
    // A publish in flight blocks the seed (and another publish).
    h.press(&mut vcx, "p");
    h.press(&mut vcx, "y");
    let reqs = h.requests();
    let publish = calibrates(&reqs);
    assert_eq!(publish.len(), 1, "{reqs:?}");
    h.press(&mut vcx, "s");
    assert_eq!(h.notices(&vcx), vec!["publish in flight".to_string()]);
    assert_eq!(h.confirm_text(&vcx), None);
    h.press(&mut vcx, "p");
    assert_eq!(
        h.notices(&vcx),
        vec!["publish already in flight".to_string()]
    );
    assert!(h.requests().is_empty());
    h.deliver(
        &mut vcx,
        Delivery::Calibration(draft_publish_outcome(
            publish[0].tag,
            "repo_fit",
            draft.clone(),
            Vec::new(),
        )),
    );
    // A seed in flight blocks another seed and a publish; the rows agree.
    h.press(&mut vcx, "s");
    h.press(&mut vcx, "y");
    let reqs = h.requests();
    let sent = seeds(&reqs);
    assert_eq!(sent.len(), 1, "{reqs:?}");
    h.press(&mut vcx, "s");
    assert!(
        h.notices(&vcx).contains(&"seed in flight".to_string()),
        "{:?}",
        h.notices(&vcx)
    );
    assert_eq!(h.confirm_text(&vcx), None);
    h.press(&mut vcx, "p");
    assert!(
        h.notices(&vcx).contains(&"seed in flight".to_string()),
        "{:?}",
        h.notices(&vcx)
    );
    assert_eq!(h.confirm_text(&vcx), None);
    assert!(h.requests().is_empty());
    h.press(&mut vcx, ".");
    assert_eq!(
        h.tile
            .read_with(&vcx, |t, _| t.menu_reason("calibration::seed")),
        Some("seed in flight".to_string())
    );
    assert_eq!(
        h.tile
            .read_with(&vcx, |t, _| t.menu_reason("calibration::publish")),
        Some("seed in flight".to_string())
    );
    h.press(&mut vcx, "escape");
    h.deliver(
        &mut vcx,
        Delivery::Calibration(seed_outcome(
            sent[0].0,
            "repo_fit",
            draft,
            vec![fit_result("repo_fit", "repo", 0.0101)],
        )),
    );
    assert_eq!(h.draft_params(&vcx, "repo_fit"), None);
    h.press(&mut vcx, "s");
    // The empty publish's `publish sent no documents` stays beside it.
    assert!(
        h.notices(&vcx).contains(&"no draft to seed".to_string()),
        "{:?}",
        h.notices(&vcx)
    );
    assert_eq!(h.confirm_text(&vcx), None);

    // A full queue at `y` is the queue's notice; the draft stands.
    h.press(&mut vcx, "l");
    let draft = h.draft_params(&vcx, "repo_fit").expect("a draft");
    h.requests();
    h.data.fill_for_tests();
    h.press(&mut vcx, "s");
    assert!(h.confirm_text(&vcx).is_some());
    h.press(&mut vcx, "y");
    assert!(
        h.notices(&vcx).contains(&QUEUE_FULL.to_string()),
        "{:?}",
        h.notices(&vcx)
    );
    assert_eq!(h.draft_params(&vcx, "repo_fit"), Some(draft));
    // The channel holds the fillers alone: no seed went out.
    assert!(seeds(&h.requests()).is_empty());
    // Nothing is in flight after a refusal: `s` asks again.
    h.press(&mut vcx, "s");
    assert!(h.confirm_text(&vcx).is_some());
    h.press(&mut vcx, "n");
}

/// A seed in flight when a config push marks its stage stale is
/// forgotten at the push, under `seed answered after the stage changed —
/// run again`: its late answer, computed over the old definition, is
/// dropped, so the stale cards stand, nothing says `seeded`, the draft
/// stands and `s` may ask again. A publish in flight across a push that
/// stales any stage is forgotten the same way.
#[gpui::test]
fn a_seed_answer_after_a_stale_config_push_is_dropped_with_a_notice(cx: &mut gpui::TestAppContext) {
    let (h, mut vcx) = open_spx(cx, Some("repo_fit"));
    h.load_fits(&mut vcx, "SPX");
    h.press(&mut vcx, "enter");
    h.press(&mut vcx, "l");
    let draft = h.draft_params(&vcx, "repo_fit").expect("a draft");
    h.requests();
    h.press(&mut vcx, "s");
    h.press(&mut vcx, "y");
    let tag = seeds(&h.requests())[0].0;

    h.set_config(&mut vcx, noisier_repo_fit());
    assert_eq!(h.card_tone(&vcx, "repo_fit"), Tone::Stale);
    assert_eq!(
        h.card_status(&vcx, "repo_curve"),
        "not run",
        "downstream never ran here"
    );
    assert_eq!(
        h.notices(&vcx),
        vec!["seed answered after the stage changed \u{2014} run again".to_string()]
    );
    assert_eq!(
        h.fit_stage(&vcx).as_deref(),
        Some("repo_fit"),
        "the view stays"
    );
    assert_eq!(h.draft_params(&vcx, "repo_fit"), Some(draft.clone()));

    h.deliver(
        &mut vcx,
        Delivery::Calibration(seed_outcome(
            tag,
            "repo_fit",
            draft.clone(),
            vec![
                fit_result("repo_fit", "repo", 0.0101),
                result("repo_curve", "61 points"),
                result("publish", "2 series"),
            ],
        )),
    );
    assert_eq!(
        h.card_tone(&vcx, "repo_fit"),
        Tone::Stale,
        "the stale card stands"
    );
    assert_eq!(
        h.card_status(&vcx, "repo_curve"),
        "not run",
        "the dropped answer's downstream results never merge"
    );
    assert_eq!(h.card_status(&vcx, "publish"), "not run");
    assert_eq!(
        h.result_fit_level(&vcx, "repo_fit"),
        Some(0.01),
        "the old filter"
    );
    assert_eq!(
        h.card_status_full(&vcx, "repo_fit"),
        "09:30:15 \u{b7} 6 knots"
    );
    assert_eq!(h.fit_stat(&vcx, "last run").as_deref(), Some("09:30:15"));
    assert_eq!(h.draft_params(&vcx, "repo_fit"), Some(draft.clone()));
    assert_eq!(
        h.notices(&vcx),
        vec!["seed answered after the stage changed \u{2014} run again".to_string()]
    );
    // The flight is over: `s` asks again.
    h.press(&mut vcx, "s");
    assert_eq!(
        h.confirm_text(&vcx).as_deref(),
        Some("Replace the repo_fit filter state with the draft? y/n")
    );
    h.press(&mut vcx, "n");

    // A publish out across a push: forgotten, its rows never uploaded.
    h.press(&mut vcx, "p");
    h.press(&mut vcx, "y");
    let reqs = h.requests();
    let publish = calibrates(&reqs);
    assert_eq!(publish.len(), 1, "{reqs:?}");
    h.set_config(&mut vcx, builtin_config());
    assert_eq!(h.card_tone(&vcx, "repo_fit"), Tone::Stale);
    assert_eq!(
        h.notices(&vcx),
        vec!["publish answered after the stage changed \u{2014} run again".to_string()]
    );
    h.deliver(
        &mut vcx,
        Delivery::Calibration(draft_publish_outcome(
            publish[0].tag,
            "repo_fit",
            draft,
            vec![rates_doc("SPX", "repo"), rates_doc("SPX", "box")],
        )),
    );
    let reqs = h.requests();
    assert_eq!(upload_count(&reqs), 0, "nothing is uploaded: {reqs:?}");
    assert_eq!(
        h.card_status(&vcx, "publish"),
        "not run",
        "the dropped answer's publish result never merges"
    );
    assert_eq!(h.card_tone(&vcx, "repo_fit"), Tone::Stale);
    h.press(&mut vcx, "p");
    assert!(h.confirm_text(&vcx).is_some(), "the flight is over");
    h.press(&mut vcx, "n");
}

/// A seed's answer reports its stage and everything downstream, so a
/// push that stales a downstream stage through another branch (box_fit
/// changes; `publish` reads both rasters) forgets a seed of repo_fit too:
/// its late answer would otherwise clear `publish`'s mark with a result
/// rasterized over the old box fit. A push staling nothing the seed
/// reports leaves it in flight.
#[gpui::test]
fn a_seed_whose_downstream_went_stale_is_forgotten_too(cx: &mut gpui::TestAppContext) {
    let (h, mut vcx) = open_spx(cx, Some("repo_fit"));
    let run = h.load_fits(&mut vcx, "SPX");
    // `publish` holds a result, so its mark is observable.
    h.deliver(
        &mut vcx,
        Delivery::Calibration(run_outcome(KEY, run, vec![result("publish", "2 series")])),
    );
    h.press(&mut vcx, "enter");
    h.press(&mut vcx, "l");
    let draft = h.draft_params(&vcx, "repo_fit").expect("a draft");
    h.requests();
    h.press(&mut vcx, "s");
    h.press(&mut vcx, "y");
    let tag = seeds(&h.requests())[0].0;

    h.set_config(&mut vcx, noisier_box_fit());
    assert_eq!(h.card_tone(&vcx, "repo_fit"), Tone::Plain, "untouched");
    assert_eq!(h.card_tone(&vcx, "box_fit"), Tone::Stale);
    assert_eq!(h.card_tone(&vcx, "publish"), Tone::Stale);
    assert_eq!(
        h.notices(&vcx),
        vec!["seed answered after the stage changed \u{2014} run again".to_string()]
    );
    h.deliver(
        &mut vcx,
        Delivery::Calibration(seed_outcome(
            tag,
            "repo_fit",
            draft.clone(),
            vec![
                fit_result("repo_fit", "repo", 0.0101),
                result("publish", "2 series again"),
            ],
        )),
    );
    assert_eq!(h.card_tone(&vcx, "publish"), Tone::Stale, "the mark stands");
    assert_eq!(h.card_status(&vcx, "publish"), "09:30:15 \u{b7} 2 series");
    assert_eq!(h.result_fit_level(&vcx, "repo_fit"), Some(0.01));
    assert_eq!(h.draft_params(&vcx, "repo_fit"), Some(draft.clone()));

    // A push staling nothing the seed's answer reports (a new stage with
    // no consumer; every builtin stage feeds `publish`): the seed stays in
    // flight and its answer lands.
    h.press(&mut vcx, "s");
    h.press(&mut vcx, "y");
    let tag = seeds(&h.requests())[0].0;
    let with_check2 = config_from(&format!(
        "{}\n[stages.check2]\npipeline = \"implied_forwards\"\nkind = \"check\"\n\
         inputs = [\"parity\"]\ncheck = \"monotone_df\"\n",
        noisier_box_fit_text()
    ));
    assert!(
        with_check2.diagnostics.is_empty(),
        "{:?}",
        with_check2.diagnostics
    );
    h.set_config(&mut vcx, with_check2);
    assert_eq!(h.counts(&vcx).as_deref(), Some("12 stages \u{b7} 2 fits"));
    assert_eq!(h.card_status(&vcx, "check2"), "not run");
    assert_eq!(h.card_tone(&vcx, "repo_fit"), Tone::Plain, "untouched");
    assert_eq!(
        h.card_tone(&vcx, "publish"),
        Tone::Stale,
        "still, from before"
    );
    h.press(&mut vcx, "s");
    assert!(
        h.notices(&vcx).contains(&"seed in flight".to_string()),
        "{:?}",
        h.notices(&vcx)
    );
    h.deliver(
        &mut vcx,
        Delivery::Calibration(seed_outcome(
            tag,
            "repo_fit",
            draft,
            vec![fit_result("repo_fit", "repo", 0.0101)],
        )),
    );
    assert_eq!(h.result_fit_level(&vcx, "repo_fit"), Some(0.0101));
    assert_eq!(h.draft_params(&vcx, "repo_fit"), None);
}

/// The graph's editor verbs reach the fit view only by the palette; each
/// is refused `back to the graph first`, so no picker opens unpainted
/// under the view and the graph cursor stays where the view put it. The
/// whole-pipeline run is the view's too and still goes out.
#[gpui::test]
fn graph_verbs_from_the_palette_are_refused_in_the_fit_view(cx: &mut gpui::TestAppContext) {
    let (h, mut vcx) = open_spx(cx, Some("repo_fit"));
    h.load_fits(&mut vcx, "SPX");
    h.press(&mut vcx, "enter");
    for id in [
        "calibration::connect",
        "calibration::disconnect",
        "calibration::add",
        "calibration::delete",
        "calibration::cursor_down",
        "calibration::jump_1",
        "calibration::relayout",
        "calibration::filter",
        "calibration::run_from",
    ] {
        assert!(h.act(&mut vcx, id), "{id} is the tile's");
        h.draw(&mut vcx);
        assert_eq!(h.notices(&vcx), vec![BACK_TO_GRAPH.to_string()], "{id}");
        assert_eq!(h.key_context(&vcx), fit(), "{id}: no picker, no field");
        assert_eq!(h.fit_stage(&vcx).as_deref(), Some("repo_fit"), "{id}");
        assert_eq!(h.cursor(&vcx).as_deref(), Some("repo_fit"), "{id}");
        assert_eq!(h.confirm_text(&vcx), None, "{id}: nothing asked");
    }
    assert!(h.requests().is_empty(), "nothing went out");
    assert!(h.act(&mut vcx, "calibration::run_all"));
    assert_eq!(
        calibrates(&h.requests()).len(),
        1,
        "the view runs the pipeline"
    );
}

/// `shift+r` is undoable: `u` with no draft brings the reverted draft
/// back, its own step and all, and evaluates it; a new edit after the
/// revert forgets it, so `u` then walks that edit back instead.
#[gpui::test]
fn u_after_shift_r_restores_the_reverted_draft(cx: &mut gpui::TestAppContext) {
    let (h, mut vcx) = open_spx(cx, Some("repo_fit"));
    h.load_fits(&mut vcx, "SPX");
    h.press(&mut vcx, "enter");
    h.press(&mut vcx, "l");
    let stepped = h.draft_params(&vcx, "repo_fit").expect("a draft");
    h.requests();
    h.press(&mut vcx, "shift-r");
    assert_eq!(h.draft_params(&vcx, "repo_fit"), None);
    h.press(&mut vcx, "u");
    assert_eq!(h.draft_params(&vcx, "repo_fit"), Some(stepped.clone()));
    let evals = evaluates(&h.requests());
    assert_eq!(evals.len(), 1, "the restored draft is evaluated");
    assert_eq!(evals[0].2, stepped);
    // Its undo came back with it: `u` walks the step back onto the filter.
    h.press(&mut vcx, "u");
    assert_eq!(
        h.draft_params(&vcx, "repo_fit"),
        None,
        "its one step undone"
    );
    h.press(&mut vcx, "u");
    assert_eq!(h.draft_params(&vcx, "repo_fit"), None, "nothing left");

    // A new edit after the revert: `u` undoes it, not the revert.
    h.press(&mut vcx, "l");
    h.press(&mut vcx, "j");
    h.press(&mut vcx, "l");
    h.press(&mut vcx, "shift-r");
    h.press(&mut vcx, "l");
    let fresh = h.draft_params(&vcx, "repo_fit").expect("a new draft");
    assert!(
        close(fresh[1], 0.01 + BP) && close(fresh[0], 0.01),
        "{fresh:?}"
    );
    h.requests();
    h.press(&mut vcx, "u");
    assert_eq!(h.draft_params(&vcx, "repo_fit"), None, "the step undone");
    h.press(&mut vcx, "u");
    assert_eq!(
        h.draft_params(&vcx, "repo_fit"),
        None,
        "the revert was forgotten by the edit"
    );
    assert!(evaluates(&h.requests()).is_empty());
}

/// `enter` in the fit view is the cursor row's edit: the typed value's
/// field opens on it, and its own `enter` commits the value.
#[gpui::test]
fn enter_in_the_fit_view_types_on_the_cursor_row(cx: &mut gpui::TestAppContext) {
    let (h, mut vcx) = open_spx(cx, Some("repo_fit"));
    h.load_fits(&mut vcx, "SPX");
    h.press(&mut vcx, "enter");
    h.press(&mut vcx, "j");
    h.press(&mut vcx, "enter");
    assert_eq!(
        h.dispatched().last().map(String::as_str),
        Some("calibration::param_type")
    );
    assert_eq!(h.key_context(&vcx), fit_insert());
    vcx.simulate_input("1.5%");
    vcx.run_until_parked();
    h.press(&mut vcx, "enter");
    assert_eq!(h.key_context(&vcx), fit());
    let params = h.draft_params(&vcx, "repo_fit").expect("a draft");
    assert!(
        close(params[1], 0.015) && close(params[0], 0.01),
        "{params:?}"
    );
}

/// A draft moved after `y` on a seed is the trader's newer edit: the
/// seed's answer replaces the filter and keeps the moved draft, step and
/// all, rather than dropping it as the seeded values.
#[gpui::test]
fn a_draft_moved_after_y_survives_the_seed_answer(cx: &mut gpui::TestAppContext) {
    let (h, mut vcx) = open_spx(cx, Some("repo_fit"));
    h.load_fits(&mut vcx, "SPX");
    h.press(&mut vcx, "enter");
    h.press(&mut vcx, "l");
    let seeded = h.draft_params(&vcx, "repo_fit").expect("a draft");
    h.press(&mut vcx, "s");
    h.press(&mut vcx, "y");
    let tag = seeds(&h.requests())[0].0;
    h.press(&mut vcx, "l");
    let moved = h.draft_params(&vcx, "repo_fit").expect("a draft");
    assert!(close(moved[0], seeded[0] + BP), "{moved:?}");
    h.requests();
    h.deliver(
        &mut vcx,
        Delivery::Calibration(seed_outcome(
            tag,
            "repo_fit",
            seeded.clone(),
            vec![fit_result("repo_fit", "repo", 0.0101)],
        )),
    );
    assert_eq!(h.result_fit_level(&vcx, "repo_fit"), Some(0.0101));
    assert_eq!(
        h.draft_params(&vcx, "repo_fit"),
        Some(moved),
        "the moved draft stands"
    );
}
