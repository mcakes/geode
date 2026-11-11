//! The fit view: a `kalman_fit` stage's chart and parameter pane taking
//! the tile over from the graph. It opens on a fit stage of the live
//! pipeline (`enter` through the shell's `config::calibration`, which the
//! tile is offered first, `:fit <stage>`, the palette's `fit_open`),
//! `]`/`[` move between the pipeline's fit stages with the view up, and
//! `escape` returns to the graph with the cursor on the stage.
//!
//! The draft is the source of truth: `h`/`l` step the cursor's parameter
//! off the filter's value, `i` types one, `u` walks an edit back and
//! `shift+r` drops the draft. Every edit that leaves the draft differing
//! from the filter submits `RunAction::Evaluate` with the draft's
//! parameters under the tile's run counter; only the latest tag is
//! listened for (`evaluate_tag`), so a held key paints the last answer
//! and no earlier one. The answer's `Fit` is the dashed draft curve and
//! nothing else: it never enters `results`, so the cards and the filter
//! curve stand until a run or a seed replaces them. A refused submission
//! leaves the curve where it was under a status notice. An edit while
//! the tile is hidden updates the draft and evaluates nothing (hidden
//! tiles run nothing); one evaluation goes out on show.
//!
//! The draft leaves the view two ways, both through the y/n bar
//! (`verbs`): `p` publishes from it and `s` seeds the filter with it.
//! Each question captures the draft's parameters when it is armed
//! (`draft_capture`), and `y` sends them only while the draft still holds
//! them (`draft_matches`): a draft that moved or went in between is a
//! refusal, never a publish or a seed of values nobody was asked about.
//! A publish keeps the draft; a seed's answer consumes it
//! (`data::seed_answered`), since the filter then holds its values.
//!
//! A draft parks in `drafts` when the view leaves its stage (`]`, `[`,
//! `escape`) and comes back when the view returns, evaluated again so its
//! curve repaints. Every draft is bound to the underlying it was edited
//! under (`drafts_underlying`): the session saves it beside each draft and
//! the open view (`serialize`), a restored draft is adopted only when the
//! tile shows that underlying and the pipeline holds its stage with the
//! same knot count, and a load of another underlying, or a pipeline
//! switch, drops every draft and closes the view (`data::clear_loaded`):
//! one underlying's parameters are not another's. A dropped draft takes
//! its answer with it: `deliver_evaluate` paints only for a present draft.

use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;
use std::sync::Arc;

use geode_chart::xy::XyModel;
use geode_core::calibration::{
    CalibrationOutcome, Fit, Pipeline, PublishSource, REQUEST_STAGE, RunAction, Stage, StageKind,
    StageName, StagePayload, StageStatus, TermPoints,
};
use geode_core::document::DocumentRows;
use geode_tile::confirm;
use geode_tile::notice::Notice;
use gpui::{
    AnyWindowHandle, App, AppContext as _, Context, Entity, Focusable as _, Hsla, ScrollHandle,
    SharedString, Window,
};
use gpui_component::input::{InputEvent, InputState};

use super::data::QUEUE_FULL;
use super::fitpaint::PaneRows;
use super::verbs::Pending;
use super::{CalibrationTile, TITLE};
use crate::core::fit::{Draft, fit_stages, format_rate, next_fit, parse_value};
use crate::core::fitmodel::{FitInput, ParamRow, chart, legend, rows};
use crate::core::layout::Move;
use crate::core::menu::{NO_CURSOR, NO_PIPELINE};

/// A step or a typed value on a stage that has no filter yet: there is
/// nothing to draft from until a run has fitted it.
pub const NO_FIT_YET: &str = "no fit yet \u{2014} run first";

/// The session keys: every draft under `drafts.<stage>` as `{ params,
/// underlying }`, the open view as `fit = { stage, residuals, underlying
/// }`; the underlying is the one the draft was edited under, which a
/// restore binds it to.
pub(super) const DRAFTS_KEY: &str = "drafts";
pub(super) const FIT_KEY: &str = "fit";
const PARAMS_KEY: &str = "params";
const STAGE_KEY: &str = "stage";
const RESIDUALS_KEY: &str = "residuals";
const UNDERLYING_KEY: &str = "underlying";

/// A draft or view read from the session, awaiting adoption.
pub(super) struct Restored<T> {
    /// The underlying it was saved under: adopted only on a tile showing
    /// it.
    pub underlying: String,
    pub item: T,
}

/// The typed value's field with the window it opened in, so a close that
/// has no window (a scope flip, a config push) can still blur it there.
pub(crate) struct Typing {
    pub input: Entity<InputState>,
    window: AnyWindowHandle,
}

/// Which view holds the tile below the header. The fit view is boxed:
/// it carries a draft, a curve and a field, and the graph carries nothing.
pub(crate) enum View {
    Graph,
    Fit(Box<FitView>),
}

/// Which half of the fit view the keys address when the tile is too
/// narrow for both: `tab` swaps them; wide, both show and the focus is
/// moot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FitFocus {
    Chart,
    Pane,
}

/// The open fit view.
pub(crate) struct FitView {
    pub stage: StageName,
    /// The parameter under the cursor: an index into the draft's (the
    /// filter's) parameters, which the pane shows in order.
    pub cursor: usize,
    /// Whether the residual pane shows.
    pub residuals: bool,
    pub focus: FitFocus,
    /// The stage's parameters as edited; `None` while the view shows the
    /// filter's own.
    pub draft: Option<Draft>,
    /// The draft `shift+r` dropped, which `u` with no draft brings back:
    /// a revert is one key from a lost hour of edits, so it is undoable.
    /// Gone with any new edit, and with the view (a close, a flip).
    pub last_revert: Option<Draft>,
    /// The engine's evaluation of the draft: the dashed curve. Kept until
    /// the next answer lands, so a held key never flickers.
    pub draft_fit: Option<Fit>,
    /// The typed value's field while `i` has it up: the keys are its.
    pub typing: Option<Typing>,
    /// An evaluation owed: an edit made while hidden, or a draft brought
    /// back before its stage had a fit to evaluate against. Sent once on
    /// show, or once the fit is in.
    pub evaluate_due: bool,
    /// `{stage} · {series} · {n} knots`, prepared when the view opens.
    pub footer: SharedString,
    /// The chart's debug selector, `calibration-fit-{tile}-{stage}`,
    /// prepared when the view opens.
    pub chart_selector: SharedString,
    /// The stage's position among the pipeline's fit stages: its hue in
    /// the series palette.
    pub hue: usize,
    /// The pane's rows and their element names, brought up to the fit
    /// version on the first render after it moved (`fitpaint`).
    pub rows: PaneRows,
    /// The pane's scroll: a cursor move scrolls its row into view, so a
    /// short tile never hides the parameter the keys address.
    pub pane_scroll: ScrollHandle,
}

/// The chart's legend: each visible slot's label in its color, then the
/// note of a missing production curve.
pub(super) type Legend = Rc<Vec<(SharedString, Hsla)>>;

/// The three theme colors the chart's slots take, read in render and
/// handed to the model builder; the core stays theme-free.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct FitColors {
    /// The series: the points and the filter's curve.
    pub color: Hsla,
    /// The draft's curve.
    pub ring: Hsla,
    /// The production curve, the residuals and the legend's absence note.
    pub muted: Hsla,
}

/// The chart model and legend last built, with what they were built
/// from: the fit version (results, draft curve, documents, residual
/// toggle, stage) and the colors. Render reads them; nothing is built per
/// frame.
pub(super) struct FitCache {
    version: u64,
    colors: FitColors,
    model: Arc<XyModel>,
    legend: Legend,
}

/// The knot count of `stage` in `pipeline` when it is a `kalman_fit`.
fn knots_of(pipeline: &Pipeline, stage: &str) -> Option<usize> {
    match &pipeline.stage(stage)?.kind {
        StageKind::KalmanFit { knots, .. } => Some(knots.len()),
        _ => None,
    }
}

/// The series a fit stage fits.
fn series_of(stage: &Stage) -> &str {
    match &stage.kind {
        StageKind::KalmanFit { series, .. } => series,
        _ => "",
    }
}

/// `{stage} · {series} · {n} knots`.
fn footer_of(stage: &Stage) -> SharedString {
    let knots = match &stage.kind {
        StageKind::KalmanFit { knots, .. } => knots.len(),
        _ => 0,
    };
    format!(
        "{} \u{b7} {} \u{b7} {knots} knots",
        stage.name,
        series_of(stage)
    )
    .into()
}

/// The `drafts` table of a session record: each stage's draft, from its
/// `params` array of floats, bound to its `underlying`. An entry of
/// another shape, or without an underlying to bind it to, is skipped, not
/// read halfway.
pub(super) fn read_session_drafts(record: &toml::Table) -> BTreeMap<StageName, Restored<Draft>> {
    let mut out = BTreeMap::new();
    let Some(drafts) = record.get(DRAFTS_KEY).and_then(toml::Value::as_table) else {
        return out;
    };
    for (stage, entry) in drafts {
        let Some(params) = entry
            .get(PARAMS_KEY)
            .and_then(toml::Value::as_array)
            .and_then(|a| {
                a.iter()
                    .map(toml::Value::as_float)
                    .collect::<Option<Vec<f64>>>()
            })
        else {
            continue;
        };
        let Some(underlying) = entry.get(UNDERLYING_KEY).and_then(toml::Value::as_str) else {
            continue;
        };
        out.insert(
            stage.clone(),
            Restored {
                underlying: underlying.to_string(),
                item: Draft::from_filter(stage, &params),
            },
        );
    }
    out
}

/// The `fit` table of a session record: the open view's stage and its
/// residual toggle (shown when unsaid), bound to its `underlying`. `None`
/// without a stage or an underlying.
pub(super) fn read_session_fit(record: &toml::Table) -> Option<Restored<(StageName, bool)>> {
    let fit = record.get(FIT_KEY)?.as_table()?;
    let stage = fit.get(STAGE_KEY)?.as_str()?.to_string();
    let residuals = fit
        .get(RESIDUALS_KEY)
        .and_then(toml::Value::as_bool)
        .unwrap_or(true);
    let underlying = fit.get(UNDERLYING_KEY)?.as_str()?.to_string();
    Some(Restored {
        underlying,
        item: (stage, residuals),
    })
}

impl CalibrationTile {
    /// `stage` as a `kalman_fit` of `pipeline`, or why it is not.
    fn fit_stage_in<'a>(pipeline: &'a Pipeline, stage: &str) -> Result<&'a Stage, String> {
        let s = pipeline
            .stage(stage)
            .ok_or_else(|| format!("unknown stage '{stage}'"))?;
        if !matches!(s.kind, StageKind::KalmanFit { .. }) {
            return Err(format!("{stage} is not a fit stage"));
        }
        Ok(s)
    }

    /// The open view, if any.
    pub(super) fn fit_view(&self) -> Option<&FitView> {
        match &self.view {
            View::Fit(v) => Some(v),
            View::Graph => None,
        }
    }

    pub(super) fn fit_view_mut(&mut self) -> Option<&mut FitView> {
        match &mut self.view {
            View::Fit(v) => Some(v.as_mut()),
            View::Graph => None,
        }
    }

    /// Whether the cursor's stage is a `kalman_fit` of the live pipeline
    /// and the graph is showing: when `config::calibration` is the fit
    /// view's rather than the dialog's.
    pub(super) fn cursor_opens_fit(&self) -> bool {
        matches!(self.view, View::Graph)
            && self.cursor.as_deref().is_some_and(|c| {
                self.pipeline()
                    .is_some_and(|p| Self::fit_stage_in(&p, c).is_ok())
            })
    }

    /// The view opened on the cursor's stage, as the shell's
    /// `config::calibration` and a double press on a fit card both end:
    /// the menu, the picker and an armed question close first (each is
    /// about the graph the view replaces). `false`, under the refusal,
    /// when the view could not open.
    pub(super) fn open_fit_at_cursor(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let cursor = self.cursor.clone().unwrap_or_default();
        self.close_menu(cx);
        self.close_picker(window, cx);
        confirm::cancel(self, window, cx);
        match self.open_fit(&cursor, window, cx) {
            Ok(()) => true,
            Err(reason) => {
                self.refuse(reason, cx);
                false
            }
        }
    }

    /// Open the view on `stage`, a `kalman_fit` of the live pipeline
    /// (`Err` naming the stage or `no pipeline` otherwise). The filter
    /// field and a typed value close first; a draft parked for the stage
    /// comes back and is evaluated so its curve paints.
    pub(crate) fn open_fit(
        &mut self,
        stage: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        let pipeline = self.pipeline().ok_or(NO_PIPELINE)?;
        Self::fit_stage_in(&pipeline, stage)?;
        self.cancel_filter(window, cx);
        self.cancel_typing(window, cx);
        self.enter_fit(&pipeline, stage, None, cx)
    }

    /// `open_fit` short of the window: the view is built over `stage`,
    /// the view it replaces (if any) parking its draft, the residual
    /// toggle and the focus carried over unless `residuals` says
    /// otherwise (a restored view). The graph cursor follows, so `escape`
    /// lands on the card and `config_object` names the stage. The same
    /// stage again is nothing.
    fn enter_fit(
        &mut self,
        pipeline: &Pipeline,
        stage: &str,
        residuals: Option<bool>,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        let s = Self::fit_stage_in(pipeline, stage)?;
        if self.fit_view().is_some_and(|v| v.stage == stage) {
            return Ok(());
        }
        let footer = footer_of(s);
        let hue = fit_stages(pipeline)
            .iter()
            .position(|name| name == stage)
            .unwrap_or(0);
        let (kept_residuals, focus) = match self.fit_view() {
            Some(v) => (v.residuals, v.focus),
            None => (true, FitFocus::Chart),
        };
        self.park_draft();
        let draft = self.drafts.remove(stage);
        self.view = View::Fit(Box::new(FitView {
            stage: stage.to_string(),
            cursor: 0,
            residuals: residuals.unwrap_or(kept_residuals),
            focus,
            draft,
            last_revert: None,
            draft_fit: None,
            typing: None,
            evaluate_due: false,
            footer,
            chart_selector: format!("calibration-fit-{}-{stage}", self.id.0).into(),
            hue,
            rows: PaneRows::default(),
            pane_scroll: ScrollHandle::new(),
        }));
        self.set_cursor(Some(stage.to_string()), cx);
        self.refresh_title();
        self.touch_fit();
        self.submit_evaluate(cx);
        cx.notify();
        Ok(())
    }

    /// Back to the graph with the cursor on the stage; the draft parks in
    /// `drafts` and an evaluation out is forgotten (its answer would paint
    /// no view). A typed value still up (a scope flip or a config push
    /// closing the view, which have no window) is blurred in its own
    /// window on a deferral, as the confirm bar's withdrawal blurs its
    /// prompt: a focused handle dropped unblurred would leave the window
    /// with no focus the shell can route keys through. The keyboard route
    /// cancels it first (`leave_fit`).
    pub(crate) fn close_fit(&mut self, cx: &mut Context<Self>) {
        let Some(v) = self.fit_view_mut() else {
            return;
        };
        let stage = v.stage.clone();
        if let Some(typing) = v.typing.take() {
            let focus = typing.input.read(cx).focus_handle(cx);
            cx.defer(move |cx| {
                let _ = typing.window.update(cx, |_, window, cx| {
                    if focus.is_focused(window) {
                        window.blur(cx);
                    }
                });
            });
        }
        self.park_draft();
        self.view = View::Graph;
        self.evaluate_tag = None;
        self.set_cursor(Some(stage), cx);
        self.refresh_title();
        self.touch_fit();
        cx.notify();
    }

    /// `escape` and `:graph`: the typed value is cancelled (blurred), then
    /// the view closes.
    pub(super) fn leave_fit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.cancel_typing(window, cx);
        self.close_fit(cx);
    }

    /// The open view's draft into `drafts`, under its stage, and the
    /// evaluation out for it forgotten: the view is leaving the stage.
    fn park_draft(&mut self) {
        let Some(v) = self.fit_view_mut() else {
            return;
        };
        let stage = v.stage.clone();
        if let Some(draft) = v.draft.take() {
            self.drafts.insert(stage, draft);
        }
        self.evaluate_tag = None;
    }

    /// Every draft gone, open or parked, and the view closed: the
    /// underlying or the pipeline changed under them.
    pub(super) fn forget_drafts(&mut self, cx: &mut Context<Self>) {
        if self.fit_view().is_some() {
            self.drop_draft();
            self.close_fit(cx);
        }
        self.drafts.clear();
        self.drafts_underlying = None;
        self.evaluate_tag = None;
        self.touch_fit();
    }

    /// The open view's draft and its curve go, and nothing is owed for
    /// it. An evaluation still out keeps its tag: `deliver_evaluate`
    /// paints only for a present draft, so its answer lands on nothing.
    pub(super) fn drop_draft(&mut self) {
        if let Some(v) = self.fit_view_mut() {
            v.draft = None;
            v.last_revert = None;
            v.draft_fit = None;
            v.evaluate_due = false;
        }
        self.touch_fit();
    }

    /// The draft of `stage` goes wherever it is — the open view's when the
    /// view is on the stage (`drop_draft`), else the parked one — while it
    /// still holds `params`. A seed's answer: the filter holds `params`
    /// now, and a draft moved since `y` is the trader's newer edit, kept.
    pub(super) fn drop_draft_at(&mut self, stage: &str, params: &[f64]) {
        if self.fit_view().is_some_and(|v| v.stage == stage) {
            if self.draft_matches(stage, params) {
                self.drop_draft();
            }
        } else if self
            .drafts
            .get(stage)
            .is_some_and(|parked| !parked.differs_from(params))
        {
            self.drafts.remove(stage);
        }
    }

    /// The open view's stage and its draft's parameters as they stand:
    /// what a question about the draft captures when it is armed. `None`
    /// on the graph or while the view shows the filter's own values.
    pub(super) fn draft_capture(&self) -> Option<(StageName, Vec<f64>)> {
        let v = self.fit_view()?;
        let draft = v.draft.as_ref()?;
        Some((v.stage.clone(), draft.params.clone()))
    }

    /// The open view's draft as a publish source, with the series it
    /// drafts (named in the question). `None` without a draft: the publish
    /// is then the filter's.
    pub(super) fn draft_source(&self) -> Option<(String, PublishSource)> {
        let (stage, params) = self.draft_capture()?;
        let pipeline = self.pipeline()?;
        let series = series_of(pipeline.stage(&stage)?).to_string();
        Some((series, PublishSource::Draft { stage, params }))
    }

    /// Whether the open view still holds a draft of `stage` at `params`,
    /// by the draft's own notion of moved: `y`'s check that the parameters
    /// a question captured are the draft's now. A view that left the stage
    /// or a draft dropped since counts as changed.
    pub(super) fn draft_matches(&self, stage: &str, params: &[f64]) -> bool {
        self.fit_view()
            .filter(|v| v.stage == stage)
            .and_then(|v| v.draft.as_ref())
            .is_some_and(|d| !d.differs_from(params))
    }

    /// A draft is being made or brought back: every draft is bound to the
    /// underlying loaded now, so a load of another drops them.
    fn bind_drafts(&mut self) {
        if self.drafts_underlying.is_none() {
            self.drafts_underlying = self.loaded_for.clone();
        }
    }

    /// `]` and `[`: the next or previous fit stage of the live pipeline,
    /// wrapping, with the view up.
    fn step_fit(&mut self, forward: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(v) = self.fit_view() else {
            return;
        };
        let Some(pipeline) = self.pipeline() else {
            self.refuse(NO_PIPELINE, cx);
            return;
        };
        let Some(next) = next_fit(&pipeline, &v.stage, forward) else {
            return;
        };
        self.cancel_typing(window, cx);
        if let Err(reason) = self.enter_fit(&pipeline, &next, None, cx) {
            self.refuse(reason, cx);
        }
    }

    /// The session's record read when the tile was built, adopted once
    /// the tile's underlying and the live pipeline are known: a draft or
    /// view saved under another underlying is dropped at once (its
    /// parameters are not this underlying's), one saved under this
    /// underlying waits for the pipeline, and then a draft whose stage is
    /// a fit with as many knots as it has parameters is kept, any other
    /// dropped, and the saved view reopens on its stage. Runs when the
    /// tile is built, when a config arrives and when an underlying loads.
    pub(super) fn adopt_restored(&mut self, cx: &mut Context<Self>) {
        if self.restored_drafts.is_empty() && self.restored_fit.is_none() {
            return;
        }
        let Some(underlying) = self.underlying(cx) else {
            return;
        };
        self.restored_drafts
            .retain(|_, r| r.underlying == underlying);
        if self
            .restored_fit
            .as_ref()
            .is_some_and(|r| r.underlying != underlying)
        {
            self.restored_fit = None;
        }
        let Some(pipeline) = self.pipeline() else {
            return;
        };
        let mut adopted = false;
        for (stage, r) in std::mem::take(&mut self.restored_drafts) {
            if knots_of(&pipeline, &stage) == Some(r.item.params.len()) {
                self.drafts.insert(stage, r.item);
                adopted = true;
            }
        }
        if adopted {
            self.drafts_underlying = Some(underlying);
        }
        if let Some(r) = self.restored_fit.take() {
            let (stage, residuals) = r.item;
            // A stage the pipeline lacks, or no longer a fit: the graph.
            let _ = self.enter_fit(&pipeline, &stage, Some(residuals), cx);
        }
    }

    /// A config push with the live pipeline `new`: a draft whose stage is
    /// no longer a fit of as many knots is dropped (its parameters name
    /// knots that are gone), and the view stays open only while its stage
    /// survives with the knot count it opened on; otherwise it closes,
    /// its draft with it, under a status notice. A question armed about
    /// the draft it drops is withdrawn, so `y` cannot land on a prompt
    /// about parameters that are gone. A view whose stage went `stale`
    /// but kept its knots stays, and the evaluation out for it is
    /// forgotten: its answer was computed over the old definition and
    /// must not paint over a card that says stale.
    pub(super) fn reconcile_fit(
        &mut self,
        new: &Pipeline,
        stale: &BTreeSet<StageName>,
        cx: &mut Context<Self>,
    ) {
        self.drafts
            .retain(|stage, d| knots_of(new, stage) == Some(d.params.len()));
        let Some((stage, draft_len)) = self
            .fit_view()
            .map(|v| (v.stage.clone(), v.draft.as_ref().map(|d| d.params.len())))
        else {
            return;
        };
        let knots = knots_of(new, &stage);
        let before = self
            .last_pipeline
            .as_ref()
            .and_then(|p| knots_of(p, &stage));
        let survives = knots.is_some() && before.is_none_or(|b| Some(b) == knots);
        if !survives {
            self.withdraw_draft_question(&stage, cx);
            self.drop_draft();
            self.close_fit(cx);
            self.verb_notice = Some(Notice::status(format!(
                "{stage} changed \u{2014} fit view closed"
            )));
            return;
        }
        if draft_len.is_some_and(|n| Some(n) != knots) {
            self.withdraw_draft_question(&stage, cx);
            self.drop_draft();
        }
        if stale.contains(&stage) {
            self.evaluate_tag = None;
        }
        self.touch_fit();
    }

    /// An armed publish from the draft of `stage`, or seed of it,
    /// withdrawn: the draft it captured is being dropped.
    fn withdraw_draft_question(&mut self, stage: &str, cx: &mut Context<Self>) {
        let about_draft = self.confirm.as_ref().is_some_and(|c| match c.payload() {
            Pending::Seed { stage: s, .. } => s == stage,
            Pending::Publish {
                source: PublishSource::Draft { stage: s, .. },
                ..
            } => s == stage,
            _ => false,
        });
        if about_draft {
            let _ = confirm::withdraw(self, cx);
        }
    }

    /// The filter's curve for `stage`: its last result's `Fit` payload.
    pub(super) fn filter_of(&self, stage: &str) -> Option<&Fit> {
        match &self.results.get(stage)?.payload {
            StagePayload::Fit(fit) => Some(fit),
            _ => None,
        }
    }

    /// The filter's parameter values for the open view's stage.
    fn filter_params(&self) -> Option<Vec<f64>> {
        let v = self.fit_view()?;
        Some(
            self.filter_of(&v.stage)?
                .params
                .iter()
                .map(|(_, value)| *value)
                .collect(),
        )
    }

    /// How many parameters the pane shows: the filter's once it has run,
    /// else the stage's knots.
    fn param_count(&self) -> usize {
        let Some(v) = self.fit_view() else {
            return 0;
        };
        if let Some(fit) = self.filter_of(&v.stage) {
            return fit.params.len();
        }
        self.graph_pipeline()
            .and_then(|p| knots_of(&p, &v.stage))
            .unwrap_or(0)
    }

    /// `j`/`k`: the parameter cursor, clamped to the parameters.
    fn move_param(&mut self, delta: i64, cx: &mut Context<Self>) {
        let count = self.param_count();
        let Some(v) = self.fit_view_mut() else {
            return;
        };
        if count == 0 {
            return;
        }
        let next = (v.cursor as i64 + delta).clamp(0, count as i64 - 1) as usize;
        if next != v.cursor {
            v.cursor = next;
            // The parameters lead the pane, so a parameter's index is its
            // row's.
            v.pane_scroll.scroll_to_item(next);
            cx.notify();
        }
    }

    /// A press on a parameter row: the cursor lands on `index`, clamped
    /// to the parameters, as `j`/`k` end.
    pub(super) fn set_param_cursor(&mut self, index: usize, cx: &mut Context<Self>) {
        let count = self.param_count();
        let Some(v) = self.fit_view_mut() else {
            return;
        };
        if count == 0 {
            return;
        }
        let next = index.min(count - 1);
        if next != v.cursor {
            v.cursor = next;
            v.pane_scroll.scroll_to_item(next);
            cx.notify();
        }
    }

    /// `h`/`l` (`shift` ten): the cursor's parameter moves `steps` basis
    /// points, the draft starting from the filter when there is none;
    /// refused while the stage has no fit. Then the draft is evaluated.
    pub(super) fn fit_step(&mut self, steps: i64, cx: &mut Context<Self>) {
        let Some(filter) = self.filter_params() else {
            if self.fit_view().is_some() {
                self.refuse(NO_FIT_YET, cx);
            }
            return;
        };
        let Some(v) = self.fit_view_mut() else {
            return;
        };
        let draft = v
            .draft
            .get_or_insert_with(|| Draft::from_filter(&v.stage, &filter));
        if !draft.step(v.cursor, steps) {
            return;
        }
        v.last_revert = None;
        self.bind_drafts();
        self.after_edit(cx);
    }

    /// `u`: the latest edit walked back, then evaluated; with no draft,
    /// the one `shift+r` dropped comes back, undo stack and all, and is
    /// evaluated.
    fn fit_undo(&mut self, cx: &mut Context<Self>) {
        let Some(v) = self.fit_view_mut() else {
            return;
        };
        if v.draft.is_none() {
            let Some(reverted) = v.last_revert.take() else {
                return;
            };
            v.draft = Some(reverted);
            self.bind_drafts();
            self.touch_fit();
            self.submit_evaluate(cx);
            cx.notify();
            return;
        }
        if !v.draft.as_mut().is_some_and(Draft::undo) {
            return;
        }
        self.after_edit(cx);
    }

    /// `shift+r`: the draft and its curve go; the view shows the filter.
    /// The draft is kept aside for `u` (`last_revert`).
    fn fit_revert(&mut self, cx: &mut Context<Self>) {
        let Some(v) = self.fit_view_mut() else {
            return;
        };
        let Some(dropped) = v.draft.take() else {
            return;
        };
        self.drop_draft();
        if let Some(v) = self.fit_view_mut() {
            v.last_revert = Some(dropped);
        }
        cx.notify();
    }

    /// After an edit: a draft back on the filter's values is no draft
    /// (dropped with its curve, nothing evaluated); one that differs is
    /// evaluated.
    fn after_edit(&mut self, cx: &mut Context<Self>) {
        let filter = self.filter_params();
        let Some(v) = self.fit_view_mut() else {
            return;
        };
        let differs = match (&v.draft, &filter) {
            (Some(d), Some(f)) => d.differs_from(f),
            (Some(_), None) => true,
            (None, _) => false,
        };
        if !differs {
            self.drop_draft();
            cx.notify();
            return;
        }
        // The pane shows the draft's values at once; the curve follows
        // the answer.
        self.touch_fit();
        self.submit_evaluate(cx);
        cx.notify();
    }

    /// `v`: the residual pane shown or hidden.
    fn toggle_residuals(&mut self, cx: &mut Context<Self>) {
        let Some(v) = self.fit_view_mut() else {
            return;
        };
        v.residuals = !v.residuals;
        self.touch_fit();
        cx.notify();
    }

    /// `tab`: the chart or the pane, when the tile shows one at a time.
    fn toggle_pane(&mut self, cx: &mut Context<Self>) {
        let Some(v) = self.fit_view_mut() else {
            return;
        };
        v.focus = match v.focus {
            FitFocus::Chart => FitFocus::Pane,
            FitFocus::Pane => FitFocus::Chart,
        };
        cx.notify();
    }

    /// `i`: a field in the footer for the cursor's row, its placeholder
    /// the value shown; refused while the stage has no fit to set a value
    /// against.
    pub(super) fn open_typing(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(filter) = self.filter_params() else {
            if self.fit_view().is_some() {
                self.refuse(NO_FIT_YET, cx);
            }
            return;
        };
        let Some(v) = self.fit_view() else {
            return;
        };
        if v.typing.is_some() {
            return;
        }
        let shown = v
            .draft
            .as_ref()
            .and_then(|d| d.params.get(v.cursor).copied())
            .or_else(|| filter.get(v.cursor).copied());
        let placeholder = shown.map(format_rate).unwrap_or_default();
        let input = cx.new(|cx| InputState::new(window, cx).placeholder(placeholder));
        // A keystroke clears the last refusal: the field answers afresh.
        cx.subscribe_in(&input, window, |this, _, event, _window, cx| {
            if let InputEvent::Change = event
                && this.verb_notice.take().is_some()
            {
                cx.notify();
            }
        })
        .detach();
        input.read(cx).focus_handle(cx).focus(window, cx);
        let typing = Typing {
            input,
            window: window.window_handle(),
        };
        if let Some(v) = self.fit_view_mut() {
            v.typing = Some(typing);
        }
        cx.notify();
    }

    /// Whether the typed value's field is up (the keys are its).
    pub(super) fn fit_typing_up(&self) -> bool {
        self.fit_view().is_some_and(|v| v.typing.is_some())
    }

    /// The typed value's field, for the footer and the focus check.
    pub(super) fn fit_typing(&self) -> Option<&Entity<InputState>> {
        self.fit_view()
            .and_then(|v| v.typing.as_ref().map(|t| &t.input))
    }

    /// `enter` in the field: the text read as a rate (`1.25%`, `125bp`, a
    /// ratio) into the cursor's parameter, then evaluated; a text that is
    /// not a rate is the notice and the field stays. `true` when a field
    /// was up.
    pub(super) fn commit_typing(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(input) = self.fit_typing().cloned() else {
            return false;
        };
        let text = input.read(cx).value().to_string();
        let value = match parse_value(&text) {
            Ok(value) => value,
            Err(reason) => {
                self.refuse(reason, cx);
                return true;
            }
        };
        self.cancel_typing(window, cx);
        let Some(filter) = self.filter_params() else {
            self.refuse(NO_FIT_YET, cx);
            return true;
        };
        let Some(v) = self.fit_view_mut() else {
            return true;
        };
        let draft = v
            .draft
            .get_or_insert_with(|| Draft::from_filter(&v.stage, &filter));
        if draft.set(v.cursor, value) {
            v.last_revert = None;
            self.bind_drafts();
            self.after_edit(cx);
        }
        true
    }

    /// `escape` in the field: the typing alone is cancelled, the view
    /// stays. The field is blurred first when it holds the keyboard: a
    /// focused handle dropped unblurred leaves the window with no focus
    /// the shell can route keys through. `true` when a field was up.
    pub(super) fn cancel_typing(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(typing) = self.fit_view_mut().and_then(|v| v.typing.take()) else {
            return false;
        };
        if typing.input.read(cx).focus_handle(cx).is_focused(window) {
            window.blur(cx);
        }
        cx.notify();
        true
    }

    /// Submit `RunAction::Evaluate` for the draft under the next tag,
    /// remembered as the evaluation listened for. Nothing goes out while
    /// the tile is hidden, while the stage has no fit (the engine has no
    /// filter state to evaluate against) or before an underlying is
    /// loaded: the evaluation is owed and goes out on show or once the
    /// fit is in. A refusal (the queue full) is a status notice and the
    /// curve stands; the next edit retries. A refusal also forgets the
    /// evaluation before it: the draft has moved on from what that one
    /// evaluated, so its late answer must not paint as the draft's curve.
    fn submit_evaluate(&mut self, cx: &mut Context<Self>) {
        let Some(v) = self.fit_view() else {
            return;
        };
        let Some(draft) = &v.draft else {
            return;
        };
        let ready = self.filter_of(&v.stage).is_some() && self.loaded_for.is_some();
        if !self.visible || !ready {
            if let Some(v) = self.fit_view_mut() {
                v.evaluate_due = true;
            }
            return;
        }
        let (Some(pipeline), Some(underlying)) = (self.pipeline(), self.loaded_for.clone()) else {
            return;
        };
        let action = RunAction::Evaluate {
            stage: v.stage.clone(),
            params: draft.params.clone(),
        };
        let request = self.request(pipeline, underlying, action);
        let tag = request.tag;
        match self.shared.data.calibrate(request) {
            Ok(()) => {
                self.evaluate_tag = Some(tag);
                self.verb_notice = None;
                if let Some(v) = self.fit_view_mut() {
                    v.evaluate_due = false;
                }
            }
            Err(_) => {
                self.evaluate_tag = None;
                self.verb_notice = Some(Notice::status(QUEUE_FULL));
            }
        }
        cx.notify();
    }

    /// An evaluation owed (an edit while hidden, a draft restored before
    /// its fit was in) goes out now if it can.
    pub(super) fn evaluate_if_due(&mut self, cx: &mut Context<Self>) {
        if self
            .fit_view()
            .is_some_and(|v| v.evaluate_due && v.draft.is_some())
        {
            self.submit_evaluate(cx);
        }
    }

    /// An `Evaluate` answer: only the evaluation last sent is listened
    /// for, so an older answer (a held key's earlier steps) or another
    /// tile's is dropped, as is one for a stage the view has since left
    /// and one for a draft that has since gone (reverted, undone back
    /// onto the filter, dropped by a reload): a dropped draft takes its
    /// answer with it, whatever tag it carries, so no dashed curve ever
    /// paints without a draft behind it. The stage's `Fit` is the draft
    /// curve; the synthetic `request` stage (a refused or failed request)
    /// or a failed stage is a danger notice and the curve stands. Nothing
    /// here touches `results`: the cards and the filter curve are a run's
    /// or a seed's to change.
    pub(crate) fn deliver_evaluate(&mut self, outcome: CalibrationOutcome) {
        if outcome.key != self.key() || self.evaluate_tag != Some(outcome.tag) {
            return;
        }
        let RunAction::Evaluate { stage, .. } = &outcome.action else {
            return;
        };
        if self.fit_view().is_none_or(|v| v.stage != *stage) {
            return;
        }
        if self.fit_view().is_none_or(|v| v.draft.is_none()) {
            return;
        }
        let failed = match outcome.stages.as_slice() {
            [only] if only.name == REQUEST_STAGE => Some(match &only.status {
                StageStatus::Failed(reason) => reason.clone(),
                _ => only.summary.clone(),
            }),
            stages => stages
                .iter()
                .find(|s| s.name == *stage)
                .and_then(|s| match &s.status {
                    StageStatus::Failed(reason) => Some(reason.clone()),
                    _ => None,
                }),
        };
        if let Some(reason) = failed {
            self.verb_notice = Some(Notice::danger(reason));
            return;
        }
        let fit = outcome
            .stages
            .into_iter()
            .find(|s| s.name == *stage)
            .and_then(|s| match s.payload {
                StagePayload::Fit(fit) => Some(fit),
                _ => None,
            });
        let Some(fit) = fit else {
            return;
        };
        if let Some(v) = self.fit_view_mut() {
            v.draft_fit = Some(fit);
        }
        self.verb_notice = None;
        self.touch_fit();
    }

    /// Something the chart or the pane reads changed: the next render
    /// builds the model again.
    pub(super) fn touch_fit(&mut self) {
        self.fit_version += 1;
    }

    /// The production curve for `stage`'s series: among the pipeline's
    /// source stages, first the one reading the document the publish
    /// stage writes (the builtin's `rates` reads `rate_curve`, which
    /// `publish` writes back), then any other in document order, the
    /// first document in hand keyed `[underlying, series]`. `None` when
    /// none is: the chart paints without it and the legend says so.
    fn prod_curve<'a>(&'a self, pipeline: &Pipeline, stage: &Stage) -> Option<&'a DocumentRows> {
        let series = series_of(stage);
        let underlying = self.loaded_for.as_deref()?;
        let published = pipeline.stages.iter().find_map(|s| match &s.kind {
            StageKind::Publish { document, .. } => Some(document.as_str()),
            _ => None,
        });
        let mut sources: Vec<&Stage> = pipeline
            .stages
            .iter()
            .filter(|s| matches!(s.kind, StageKind::Source { .. }))
            .collect();
        // Stable: the publish document's source first, the rest as the
        // document orders them.
        sources.sort_by_key(|s| {
            !matches!(&s.kind, StageKind::Source { dataset, .. } if Some(dataset.as_str()) == published)
        });
        sources.iter().find_map(|s| {
            self.sources.rows.get(&s.name)?.iter().find_map(|doc| {
                (doc.key.len() == 2 && doc.key[0] == underlying && doc.key[1] == series)
                    .then_some(&**doc)
            })
        })
    }

    /// The term points the fit stage reads: its first input's last
    /// `TermPoints` result.
    fn points_of(&self, stage: &Stage) -> Option<&TermPoints> {
        let input = stage.inputs.first()?;
        match &self.results.get(input)?.payload {
            StagePayload::TermPoints(points) => Some(points),
            _ => None,
        }
    }

    /// The chart model and legend for the open view in `colors`, built
    /// again only when the fit version (results, the draft curve, the
    /// documents in hand, the residual toggle, the stage) or the colors
    /// moved; an empty model and legend with no view or no pipeline. The
    /// painted pipeline, held or live, names the stage, so a view open
    /// under a dropped reload keeps its chart.
    pub(super) fn fit_prepared(&mut self, colors: FitColors) -> (Arc<XyModel>, Legend) {
        if let Some(cache) = &self.fit_cache
            && cache.version == self.fit_version
            && cache.colors == colors
        {
            return (Arc::clone(&cache.model), Rc::clone(&cache.legend));
        }
        let (model, legend) = self.build_fit_model(colors);
        let legend = Rc::new(legend);
        self.fit_cache = Some(FitCache {
            version: self.fit_version,
            colors,
            model: Arc::clone(&model),
            legend: Rc::clone(&legend),
        });
        (model, legend)
    }

    /// The chart model alone (`fit_prepared`), for the slot tests.
    #[cfg(test)]
    pub(crate) fn fit_model(&mut self, colors: FitColors) -> Arc<XyModel> {
        self.fit_prepared(colors).0
    }

    fn build_fit_model(&self, colors: FitColors) -> (Arc<XyModel>, Vec<(SharedString, Hsla)>) {
        let Some(v) = self.fit_view() else {
            return (XyModel::empty(), Vec::new());
        };
        let Some(pipeline) = self.graph_pipeline() else {
            return (XyModel::empty(), Vec::new());
        };
        let Some(stage) = pipeline.stage(&v.stage) else {
            return (XyModel::empty(), Vec::new());
        };
        let input = FitInput {
            stage,
            filter: self.filter_of(&v.stage),
            draft: v.draft_fit.as_ref(),
            points: self.points_of(stage),
            prod: self.prod_curve(&pipeline, stage),
            residuals: v.residuals,
            color: colors.color,
            ring: colors.ring,
            muted: colors.muted,
            version: self.fit_version,
        };
        (chart(&input), legend(&input))
    }

    /// The pane's rows for the open view: the parameters (the draft's
    /// values over the filter's), the separator and the stats, the last
    /// run row trailing the seed time while the stage's filter is a seed's.
    pub(crate) fn fit_rows(&self, cx: &App) -> Vec<ParamRow> {
        let Some(v) = self.fit_view() else {
            return Vec::new();
        };
        let Some(pipeline) = self.graph_pipeline() else {
            return Vec::new();
        };
        let Some(stage) = pipeline.stage(&v.stage) else {
            return Vec::new();
        };
        let seeded_at = self
            .seeded_at
            .as_ref()
            .filter(|(seeded, _)| *seeded == v.stage)
            .map(|(_, at)| *at);
        rows(
            stage,
            self.filter_of(&v.stage),
            v.draft.as_ref(),
            self.results.get(&v.stage).and_then(|r| r.ran_at),
            seeded_at,
            &self.clock(cx),
        )
    }

    /// The shell's shared `motion::*` steps in the fit view: rows walk
    /// the parameters, columns step the one under the cursor.
    pub(super) fn fit_motion(&mut self, step: Move, cx: &mut Context<Self>) -> bool {
        if self.fit_view().is_none() {
            return false;
        }
        match step {
            Move::Up => self.move_param(-1, cx),
            Move::Down => self.move_param(1, cx),
            Move::Left => self.fit_step(-1, cx),
            Move::Right => self.fit_step(1, cx),
        }
        true
    }

    /// The fit view's own verbs, by their id's tail. `false` for any
    /// other verb.
    pub(super) fn fit_verb(
        &mut self,
        verb: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        match verb {
            "fit_open" => {
                let Some(cursor) = self.cursor.clone() else {
                    self.refuse(NO_CURSOR, cx);
                    return true;
                };
                if let Err(reason) = self.open_fit(&cursor, window, cx) {
                    self.refuse(reason, cx);
                }
            }
            "fit_close" => self.leave_fit(window, cx),
            "fit_next" => self.step_fit(true, window, cx),
            "fit_prev" => self.step_fit(false, window, cx),
            "param_down" => self.move_param(1, cx),
            "param_up" => self.move_param(-1, cx),
            "param_step_up" => self.fit_step(1, cx),
            "param_step_down" => self.fit_step(-1, cx),
            "param_step_up_10" => self.fit_step(10, cx),
            "param_step_down_10" => self.fit_step(-10, cx),
            "param_type" => self.open_typing(window, cx),
            "draft_undo" => self.fit_undo(cx),
            "draft_revert" => self.fit_revert(cx),
            // Unbound on the graph; reached there by the palette alone,
            // where the refusal names the view.
            "seed" => {
                if let Err(reason) = self.seed_verb(window, cx) {
                    self.refuse(reason, cx);
                }
            }
            "residuals" => self.toggle_residuals(cx),
            "fit_pane" => self.toggle_pane(cx),
            _ => return false,
        }
        true
    }

    /// `Calibration · {underlying} › {stage}` while the view is open,
    /// `Calibration · {underlying}` on the graph, `Calibration` with no
    /// underlying. Prepared when the underlying or the view changes.
    pub(super) fn refresh_title(&mut self) {
        let stage = self.fit_view().map(|v| v.stage.clone());
        self.header.title = match (&self.header.underlying, stage) {
            (Some(u), Some(s)) => format!("{TITLE} \u{b7} {u} \u{203a} {s}").into(),
            (Some(u), None) => format!("{TITLE} \u{b7} {u}").into(),
            (None, Some(s)) => format!("{TITLE} \u{203a} {s}").into(),
            (None, None) => SharedString::new_static(TITLE),
        };
    }

    /// The footer's text while the view is open: `{stage} · {series} ·
    /// {n} knots`.
    pub(super) fn fit_footer_text(&self) -> Option<SharedString> {
        self.fit_view().map(|v| v.footer.clone())
    }

    /// The `drafts` table of the session record: every draft, open or
    /// parked, as `{ params, underlying }` under its stage, and every
    /// restored one still awaiting adoption under the underlying it was
    /// saved with. `None` with none.
    pub(super) fn session_drafts(&self) -> Option<toml::Table> {
        let mut table = toml::Table::new();
        let entry = |draft: &Draft, underlying: &str| {
            let mut t = toml::Table::new();
            t.insert(
                PARAMS_KEY.into(),
                toml::Value::Array(
                    draft
                        .params
                        .iter()
                        .map(|p| toml::Value::Float(*p))
                        .collect(),
                ),
            );
            t.insert(
                UNDERLYING_KEY.into(),
                toml::Value::String(underlying.to_string()),
            );
            toml::Value::Table(t)
        };
        for (stage, r) in &self.restored_drafts {
            table.insert(stage.clone(), entry(&r.item, &r.underlying));
        }
        if let Some(underlying) = &self.drafts_underlying {
            for (stage, draft) in &self.drafts {
                table.insert(stage.clone(), entry(draft, underlying));
            }
            if let Some(v) = self.fit_view()
                && let Some(draft) = &v.draft
            {
                table.insert(v.stage.clone(), entry(draft, underlying));
            }
        }
        (!table.is_empty()).then_some(table)
    }

    /// The `fit` table of the session record while the view is open (or
    /// restored and awaiting adoption): `{ stage, residuals, underlying }`.
    /// An open view has no underlying only before any loaded, when
    /// nothing was drafted; it is then not saved.
    pub(super) fn session_fit(&self) -> Option<toml::Table> {
        let (stage, residuals, underlying) = match self.fit_view() {
            Some(v) => (
                v.stage.clone(),
                v.residuals,
                self.loaded_for
                    .clone()
                    .or_else(|| self.drafts_underlying.clone())?,
            ),
            None => {
                let r = self.restored_fit.as_ref()?;
                (r.item.0.clone(), r.item.1, r.underlying.clone())
            }
        };
        let mut t = toml::Table::new();
        t.insert(STAGE_KEY.into(), toml::Value::String(stage));
        t.insert(RESIDUALS_KEY.into(), toml::Value::Boolean(residuals));
        t.insert(UNDERLYING_KEY.into(), toml::Value::String(underlying));
        Some(t)
    }

    /// The open view's stage.
    #[cfg(test)]
    pub(crate) fn fit_stage(&self) -> Option<String> {
        self.fit_view().map(|v| v.stage.clone())
    }

    #[cfg(test)]
    pub(crate) fn fit_cursor(&self) -> Option<usize> {
        self.fit_view().map(|v| v.cursor)
    }

    /// Whether the pane is the focused side (`tab`), `None` with no view.
    #[cfg(test)]
    pub(crate) fn fit_focus_pane(&self) -> Option<bool> {
        self.fit_view().map(|v| v.focus == FitFocus::Pane)
    }

    #[cfg(test)]
    pub(crate) fn fit_residuals(&self) -> Option<bool> {
        self.fit_view().map(|v| v.residuals)
    }

    /// The draft of `stage`: the open view's when it is on the stage,
    /// else the parked one.
    #[cfg(test)]
    pub(crate) fn draft_params(&self, stage: &str) -> Option<Vec<f64>> {
        if let Some(v) = self.fit_view()
            && v.stage == stage
        {
            return v.draft.as_ref().map(|d| d.params.clone());
        }
        self.drafts.get(stage).map(|d| d.params.clone())
    }

    /// The first value of the evaluated draft curve, if one landed.
    #[cfg(test)]
    pub(crate) fn draft_fit_level(&self) -> Option<f64> {
        self.fit_view()?
            .draft_fit
            .as_ref()
            .and_then(|f| f.values.first().copied())
    }

    /// The first value of `stage`'s filter curve in `results`.
    #[cfg(test)]
    pub(crate) fn result_fit_level(&self, stage: &str) -> Option<f64> {
        self.filter_of(stage)
            .and_then(|f| f.values.first().copied())
    }

    /// The chart's slot labels, in slot order, over fixed colors.
    #[cfg(test)]
    pub(crate) fn fit_slot_labels(&mut self, _cx: &App) -> Vec<String> {
        let colors = FitColors {
            color: gpui::hsla(0.6, 0.7, 0.5, 1.0),
            ring: gpui::hsla(0.1, 0.8, 0.5, 1.0),
            muted: gpui::hsla(0.0, 0.0, 0.5, 1.0),
        };
        self.fit_model(colors)
            .slots
            .iter()
            .map(|s| s.label.to_string())
            .collect()
    }

    /// The pane's parameter rows' values, as shown.
    #[cfg(test)]
    pub(crate) fn fit_row_values(&self, cx: &App) -> Vec<String> {
        self.fit_rows(cx)
            .iter()
            .filter(|r| matches!(r.kind, crate::core::fitmodel::RowKind::Param { .. }))
            .map(|r| r.value.to_string())
            .collect()
    }

    #[cfg(test)]
    pub(crate) fn fit_footer(&self) -> Option<String> {
        self.fit_footer_text().map(|s| s.to_string())
    }

    #[cfg(test)]
    pub(crate) fn evaluate_tag(&self) -> Option<u64> {
        self.evaluate_tag
    }
}
