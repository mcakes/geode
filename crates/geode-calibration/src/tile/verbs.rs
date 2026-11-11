//! The run, publish and seed verbs and the y/n bar they share with the
//! delete verb. `r` runs from the cursor's stage and `shift+r` the whole
//! pipeline, each over the documents in hand under the tile's run counter.
//! `p` asks `Publish {series} for {underlying} to {target}? y/n` on the
//! shared confirm bar; `y` submits `RunAction::Publish { from: Filter }`
//! on the user lane, whose answer carries one document per rasterized
//! series, and each goes to the target as one upload under the tile's
//! upload counter. With the fit view open on a draft, `p` asks `Publish
//! {series} curve for {underlying} to {target} from draft? y/n` instead
//! and `y` sends `Publish { from: Draft { stage, params } }` with the
//! parameters the question captured: a draft that moved or went since
//! (`fit::draft_matches`) is refused `draft changed — press p again`
//! rather than published as it stands now.
//!
//! `s` (the fit view's) asks `Replace the {stage} filter state with the
//! draft? y/n`; `y` sends `RunAction::Seed { stage, params }` on the same
//! lane, remembered as the seed in flight (`Seeding`), and the answer is
//! `data::seed_answered`'s: the touched stages' results replaced, the
//! draft dropped, the time noted on the card.
//!
//! A publish is refused, with the object named, while the pipeline has no
//! publish stage, while that stage's last result is `Held` (its reason),
//! and while a publish or a seed is in flight (a seed likewise while
//! either is): the user lane is never replaceable in the worker, so a
//! second action would queue behind the first and run twice. The checks
//! run again at `y`, since an answer may land between the ask and the
//! answer. An `Evaluate` in flight blocks nothing: it changes no state.
//!
//! A question is armed over one underlying and one publish stage: the
//! payload carries both, `y` compares them with what the tile holds then,
//! and a flip of underlying or pipeline withdraws the question outright
//! (`data::clear_loaded`), so `y` can never publish for an underlying the
//! question did not name.
//!
//! Refusals are a warning notice in the header (replacing the last verb's,
//! cleared when a verb goes out); upload answers are status and danger
//! notices kept until the next publish. An upload never rewrites a stage's
//! result (only an outcome does, so a held publish stays held and keeps
//! refusing `p`): the tile counts the uploads of the last publish and,
//! once every one landed, hands the time to the model, which trails it on
//! the publish card after the engine's words.
//!
//! The graph edits (`core::edits`) leave through one door, `queue_edits`:
//! whole-object edits handed to the shell through the frame, which writes
//! the user layer and answers on the frame (`TileNotice`), read on the
//! next frame change into the header: a fork as a status notice, a
//! refusal as a danger notice. Every batch is read first (`validated`:
//! `core::edits::would_read` over the config's stage tables): an edit the
//! reader would refuse, dropping the pipeline, is a danger notice in the
//! reader's words and is never written. `d` asks `Delete {stage} and its
//! {n} edges? y/n` on the same bar as `p`, only for a stage no lower layer
//! defines (a whole-object `None` removes the user's copy alone, so an
//! inherited stage would stay in force with its readers stripped); `y`
//! queues the stage's removal and every consumer's rewrite as ONE batch,
//! so no reload can see a consumer naming a stage that is gone.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::Arc;

use chrono::{DateTime, Utc};
use geode_core::calibration::{
    Pipeline, PublishSource, RunAction, Stage, StageKind, StageName, StageStatus,
};
use geode_core::config::Diagnostic;
use geode_core::document::DocumentRows;
use geode_data::UploadParams;
use geode_shell::frame::{ConfigEdit, TileNotice};
use geode_shell::module::UploadDelivery;
use geode_tile::confirm::{self, Confirm, ConfirmHost};
use geode_tile::notice::Notice;
use gpui::{App, Context, SharedString, Window};

use super::CalibrationTile;
use super::data::{QUEUE_FULL, no_underlying};
use crate::core::edits::{connect_edit, delete_edits, disconnect_edit, would_read};
use crate::core::menu::{NO_CURSOR, NO_PIPELINE};

/// What an armed y/n asks. Public only because it is the public
/// `CalibrationTile`'s `ConfirmHost` payload; its fields stay private.
pub enum Pending {
    /// `Publish {series} for {underlying} to {target}?`: the underlying,
    /// document and target the question named, each checked again at `y`,
    /// and where the values come from — the filter, or the draft's
    /// parameters as they were when the question was armed, which `y`
    /// sends only while the draft still holds them.
    Publish {
        target: String,
        document: String,
        underlying: String,
        source: PublishSource,
    },
    /// `Replace the {stage} filter state with the draft?`: the stage and
    /// the draft's parameters when the question was armed; `y` sends them
    /// only while the draft still holds them.
    Seed { stage: StageName, params: Vec<f64> },
    /// `Delete {stage} and its {n} edges?`: the stage the question named;
    /// the edits are computed again at `y` over the live pipeline.
    Delete { stage: StageName },
}

/// The publish out now: where its rows go when the answer comes.
pub(super) struct Publishing {
    target: String,
    document: String,
}

/// The seed out now: the stage whose filter it replaces, under the tag it
/// went out with.
pub(super) struct Seeding {
    pub(super) stage: StageName,
    pub(super) tag: u64,
}

/// `s` with the view showing the filter's own values: nothing to seed
/// from.
pub const NO_DRAFT: &str = "no draft to seed";

/// `calibration::seed` reaching the tile on the graph (the palette): the
/// verb is the fit view's.
pub const NO_FIT_VIEW: &str = "open a fit stage first";

/// The menu's `Seed…` row until the fit view is open on a draft.
pub const SEED_ROW_NEEDS_DRAFT: &str = "open a fit stage and edit a parameter";

/// `y` on a publish from a draft whose draft moved or went since the
/// question was armed: the parameters captured are not the draft's any
/// more.
pub const PUBLISH_DRAFT_CHANGED: &str = "draft changed \u{2014} press p again";

/// `y` on a seed whose draft moved or went since the question was armed,
/// the view closed under it included: checked before anything else, so
/// the answer names the draft as the publish's does.
pub const SEED_DRAFT_CHANGED: &str = "draft changed \u{2014} press s again";

/// An upload out now: what its answer names.
pub(super) struct UploadSent {
    document: String,
    key: String,
}

/// The uploads out, by tag; an answer under no tag here is stale or
/// another tile's.
pub(super) type Uploads = BTreeMap<u64, UploadSent>;

/// The last publish's uploads: how many documents it had to send and how
/// each answered. `uploaded_at` is set only when every one succeeded; a
/// failure or a refusal keeps it unset, so the card never says `uploaded`
/// over a document that did not land.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(super) struct Uploading {
    expected: usize,
    succeeded: usize,
    failed: usize,
}

impl Uploading {
    fn complete(&self) -> bool {
        self.expected > 0 && self.failed == 0 && self.succeeded == self.expected
    }
}

/// What `p` would do now.
struct PublishPlan {
    target: String,
    document: String,
    /// The series the publish sends, in port order.
    series: Vec<String>,
    underlying: String,
}

/// `s` while a publish is out, and `s` or `p` while a seed is: the user
/// lane runs one action at a time.
const PUBLISH_IN_FLIGHT: &str = "publish in flight";
const SEED_IN_FLIGHT: &str = "seed in flight";

/// The parts of a document key, joined for a notice.
const KEY_DISPLAY_SEPARATOR: &str = "/";

fn display_key(key: &[String]) -> String {
    key.join(KEY_DISPLAY_SEPARATOR)
}

/// The series `publish` sends: for each rasterize input, the series of
/// the fit behind it (the nearest `kalman_fit` upstream, port order first),
/// else the rasterize stage's own name.
pub(crate) fn publish_series(pipeline: &Pipeline, publish: &Stage) -> Vec<String> {
    publish
        .inputs
        .iter()
        .filter_map(|input| {
            let stage = pipeline.stage(input)?;
            if !matches!(stage.kind, StageKind::Rasterize { .. }) {
                return None;
            }
            Some(series_behind(pipeline, stage).unwrap_or_else(|| stage.name.clone()))
        })
        .collect()
}

fn series_behind(pipeline: &Pipeline, stage: &Stage) -> Option<String> {
    let mut queue: VecDeque<&str> = stage.inputs.iter().map(String::as_str).collect();
    let mut seen: BTreeSet<&str> = BTreeSet::new();
    while let Some(name) = queue.pop_front() {
        if !seen.insert(name) {
            continue;
        }
        let Some(s) = pipeline.stage(name) else {
            continue;
        };
        if let StageKind::KalmanFit { series, .. } = &s.kind {
            return Some(series.clone());
        }
        queue.extend(s.inputs.iter().map(String::as_str));
    }
    None
}

/// The pipeline's publish stage with its document and target.
fn publish_stage(pipeline: &Pipeline) -> Option<(&Stage, &str, &str)> {
    pipeline.stages.iter().find_map(|s| match &s.kind {
        StageKind::Publish { document, target } => Some((s, document.as_str(), target.as_str())),
        _ => None,
    })
}

impl CalibrationTile {
    /// A refusal: one warning notice, replacing the last verb's. `escape`
    /// dismisses it; the next verb that goes out clears it.
    pub(super) fn refuse(&mut self, text: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.verb_notice = Some(Notice::warning(text));
        cx.notify();
    }

    /// Whether a run or publish may go out now: an underlying is loaded
    /// and every source is in. The refusal names what is missing in the
    /// footer's words.
    fn ready(&self, pipeline: &Pipeline, cx: &App) -> Result<(), String> {
        if self.loaded_for.is_none() {
            return Err(no_underlying(self.frame.read(cx).following()));
        }
        if !self.sources.pending.is_empty() {
            let waiting: Vec<&str> = pipeline
                .stages
                .iter()
                .map(|s| s.name.as_str())
                .filter(|name| self.sources.pending.contains(*name))
                .collect();
            return Err(format!("waiting for {}", waiting.join(", ")));
        }
        Ok(())
    }

    /// `r`: run from the cursor's stage; with none, the refusal says so.
    pub(super) fn run_from_cursor(&mut self, cx: &mut Context<Self>) {
        let Some(from) = self.cursor.clone() else {
            self.refuse(NO_CURSOR, cx);
            return;
        };
        if let Err(e) = self.run_verb(Some(from), cx) {
            self.refuse(e, cx);
        }
    }

    /// `shift+r`, `:run [stage]` and `r` behind its cursor check: submit a
    /// run from `from` (every stage with `None`) over the documents in
    /// hand. `Err` with the reason when nothing went out: no pipeline, an
    /// unknown stage, no underlying, a source still owed, or the data
    /// handle's queue full.
    pub(super) fn run_verb(
        &mut self,
        from: Option<StageName>,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        let pipeline = self.pipeline().ok_or(NO_PIPELINE)?;
        if let Some(stage) = &from
            && pipeline.stage(stage).is_none()
        {
            return Err(format!("unknown stage '{stage}'"));
        }
        self.ready(&pipeline, cx)?;
        if self.submit_run(from, cx) {
            self.verb_notice = None;
            cx.notify();
            Ok(())
        } else {
            // The submission's own notice is the verb's answer here.
            self.run_notice = None;
            Err(QUEUE_FULL.into())
        }
    }

    /// What `p` would do now, or the refusal it would give. Also the
    /// menu's `Publish` row, so the row and the key say the same words.
    pub(super) fn publish_check(&self, cx: &App) -> Result<(), String> {
        self.publish_plan(cx).map(|_| ())
    }

    fn publish_plan(&self, cx: &App) -> Result<PublishPlan, String> {
        let pipeline = self.pipeline().ok_or(NO_PIPELINE)?;
        let (publish, document, target) = publish_stage(&pipeline)
            .ok_or_else(|| format!("no publish stage in {}", pipeline.name))?;
        if let Some(StageStatus::Held(reason)) = self.results.get(&publish.name).map(|r| &r.status)
        {
            return Err(format!("publish is held: {reason}"));
        }
        if self.publishing.is_some() {
            return Err("publish already in flight".into());
        }
        if self.seeding.is_some() {
            return Err(SEED_IN_FLIGHT.into());
        }
        self.ready(&pipeline, cx)?;
        let mut series = publish_series(&pipeline, publish);
        // A publish stage fed by no rasterize: the document it writes is
        // the only name there is.
        if series.is_empty() {
            series.push(document.to_string());
        }
        Ok(PublishPlan {
            target: target.to_string(),
            document: document.to_string(),
            series,
            underlying: self.loaded_for.clone().unwrap_or_default(),
        })
    }

    /// `p` and `:publish`: ask on the bar, or refuse with the reason. With
    /// the fit view open on a draft the question is the draft's — its
    /// series named, `from draft` said — and the payload captures the
    /// draft's parameters now, so what `y` sends is what was asked about.
    pub(super) fn publish_verb(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        let plan = self.publish_plan(cx)?;
        self.verb_notice = None;
        let (source, prompt) = match self.draft_source() {
            Some((series, source)) => (
                source,
                format!(
                    "Publish {series} curve for {} to {} from draft? y/n",
                    plan.underlying, plan.target
                ),
            ),
            None => (
                PublishSource::Filter,
                format!(
                    "Publish {} for {} to {}? y/n",
                    plan.series.join(", "),
                    plan.underlying,
                    plan.target
                ),
            ),
        };
        confirm::arm(
            self,
            Pending::Publish {
                target: plan.target,
                document: plan.document,
                underlying: plan.underlying,
                source,
            },
            prompt,
            window,
            cx,
        );
        cx.notify();
        Ok(())
    }

    /// `y`: the checks run again, and the publish must still send
    /// `document` to `target` for `underlying` (a reload or a flip under
    /// the question may have changed one; a flip also withdraws the
    /// question, so this is the second line); a draft publish must still
    /// find the draft at the parameters the question captured, a draft
    /// moved or gone being refused rather than published as it stands;
    /// then the publish goes out on the user lane under the next tag,
    /// remembered as the publish in flight. The last publish's upload
    /// notices and count leave with it.
    fn submit_publish(
        &mut self,
        target: String,
        document: String,
        underlying: String,
        source: PublishSource,
        cx: &mut Context<Self>,
    ) {
        let plan = match self.publish_plan(cx) {
            Ok(plan) => plan,
            Err(reason) => {
                self.refuse(reason, cx);
                return;
            }
        };
        if plan.underlying != underlying {
            self.refuse(
                format!(
                    "the question named {underlying}; the tile now shows {}: ask again",
                    plan.underlying
                ),
                cx,
            );
            return;
        }
        if plan.target != target || plan.document != document {
            self.refuse(
                format!(
                    "publish now sends {} to {}: ask again",
                    plan.document, plan.target
                ),
                cx,
            );
            return;
        }
        if let PublishSource::Draft { stage, params } = &source
            && !self.draft_matches(stage, params)
        {
            self.refuse(PUBLISH_DRAFT_CHANGED, cx);
            return;
        }
        let Some(pipeline) = self.pipeline() else {
            return;
        };
        let request = self.request(
            pipeline,
            plan.underlying,
            RunAction::Publish { from: source },
        );
        let tag = request.tag;
        match self.shared.data.calibrate(request) {
            Ok(()) => {
                self.last_user_tag = Some(tag);
                self.publishing = Some(Publishing {
                    target: plan.target,
                    document: plan.document,
                });
                self.upload_notices.clear();
                self.uploading = Uploading::default();
                self.verb_notice = None;
            }
            Err(_) => self.refuse(QUEUE_FULL, cx),
        }
        cx.notify();
    }

    /// Whether a user action may go out now: none is in flight. The seed's
    /// and the publish's second check, in the words `s` refuses with.
    fn user_lane_free(&self) -> Result<(), String> {
        if self.publishing.is_some() {
            return Err(PUBLISH_IN_FLIGHT.into());
        }
        if self.seeding.is_some() {
            return Err(SEED_IN_FLIGHT.into());
        }
        Ok(())
    }

    /// What the menu's `Seed…` row promises: live only with the fit view
    /// open on a draft, the user lane free and the tile ready (an
    /// underlying loaded, every source in), as `s` checks, else the
    /// reason.
    pub(super) fn seed_check(&self, cx: &App) -> Result<(), String> {
        if self.draft_capture().is_none() {
            return Err(SEED_ROW_NEEDS_DRAFT.into());
        }
        self.user_lane_free()?;
        let pipeline = self.pipeline().ok_or(NO_PIPELINE)?;
        self.ready(&pipeline, cx)
    }

    /// What `s` would seed now — the open view's stage and its draft's
    /// parameters — or the refusal: the graph showing, no draft, a
    /// publish or seed in flight, no underlying, a source still owed.
    fn seed_plan(&self, cx: &App) -> Result<(StageName, Vec<f64>), String> {
        if self.fit_view().is_none() {
            return Err(NO_FIT_VIEW.into());
        }
        let (stage, params) = self.draft_capture().ok_or(NO_DRAFT)?;
        self.user_lane_free()?;
        let pipeline = self.pipeline().ok_or(NO_PIPELINE)?;
        self.ready(&pipeline, cx)?;
        Ok((stage, params))
    }

    /// `s`: ask `Replace the {stage} filter state with the draft? y/n` on
    /// the bar, the draft's parameters captured in the payload, or refuse
    /// with the reason.
    pub(super) fn seed_verb(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        let (stage, params) = self.seed_plan(cx)?;
        self.verb_notice = None;
        let prompt = format!("Replace the {stage} filter state with the draft? y/n");
        confirm::arm(self, Pending::Seed { stage, params }, prompt, window, cx);
        cx.notify();
        Ok(())
    }

    /// `y`: the checks run again and the view must still hold the draft
    /// of `stage` at `params` (a reload under the question may have
    /// dropped it); then the seed goes out on the user lane under the
    /// next tag, remembered as the seed in flight. The draft stands until
    /// the answer, which is the one thing that consumes it.
    fn submit_seed(&mut self, stage: StageName, params: Vec<f64>, cx: &mut Context<Self>) {
        // The draft first: a view closed or a draft moved under the
        // question is the draft's change, whatever else `s` would say now.
        if !self.draft_matches(&stage, &params) {
            self.refuse(SEED_DRAFT_CHANGED, cx);
            return;
        }
        let planned = match self.seed_plan(cx) {
            Ok((planned, _)) => planned,
            Err(reason) => {
                self.refuse(reason, cx);
                return;
            }
        };
        if planned != stage {
            self.refuse(SEED_DRAFT_CHANGED, cx);
            return;
        }
        let (Some(pipeline), Some(underlying)) = (self.pipeline(), self.loaded_for.clone()) else {
            return;
        };
        let request = self.request(
            pipeline,
            underlying,
            RunAction::Seed {
                stage: stage.clone(),
                params,
            },
        );
        let tag = request.tag;
        match self.shared.data.calibrate(request) {
            Ok(()) => {
                self.last_user_tag = Some(tag);
                self.seeding = Some(Seeding { stage, tag });
                self.verb_notice = None;
            }
            Err(_) => self.refuse(QUEUE_FULL, cx),
        }
        cx.notify();
    }

    /// The publish's answer landed (its stages already merged): one
    /// upload per document to the target the publish was armed for, each
    /// under the next upload tag. A refused upload is a notice at once; an
    /// answer carrying no document is a status notice, since nothing goes
    /// out and the card would otherwise say nothing of it.
    pub(super) fn publish_answered(
        &mut self,
        rows: Option<Vec<DocumentRows>>,
        cx: &mut Context<Self>,
    ) {
        let Some(Publishing { target, document }) = self.publishing.take() else {
            return;
        };
        // The uploads still out are the last publish's: forgotten, so a
        // late answer of theirs is dropped by the tag check rather than
        // counted toward this publish's `uploaded`.
        self.uploads.clear();
        let rows = rows.unwrap_or_default();
        self.uploading = Uploading {
            expected: rows.len(),
            ..Uploading::default()
        };
        if rows.is_empty() {
            self.upload_notices
                .push(Notice::status("publish sent no documents"));
        }
        // The last publish's time is the last publish's: the card drops it
        // with this answer (the caller rebuilds the model) and earns it
        // again only when every one of these documents lands.
        self.uploaded_at = None;
        for rows in rows {
            self.upload_tag += 1;
            let tag = self.upload_tag;
            let key = display_key(&rows.key);
            let queued = self.shared.data.upload(UploadParams {
                key: self.key(),
                tag,
                target: target.clone(),
                document: document.clone(),
                rows,
            });
            match queued {
                Ok(()) => {
                    self.uploads.insert(
                        tag,
                        UploadSent {
                            document: document.clone(),
                            key,
                        },
                    );
                }
                Err(refusal) => {
                    self.uploading.failed += 1;
                    self.upload_notices.push(Notice::danger(format!(
                        "upload {document} {key} to {target} refused: {refusal}"
                    )));
                }
            }
        }
        cx.notify();
    }

    /// An upload's answer: a status notice naming the document, its key,
    /// the target and the time, and, once every document of the publish
    /// has landed, that time trails the publish card's status; or a danger
    /// notice with what failed, which keeps the time off the card. The
    /// engine's result is never touched: only an outcome changes a stage's
    /// result, so a publish held since is still held. An answer under a tag
    /// not out, or another tile's, is dropped.
    pub fn deliver_upload(&mut self, u: UploadDelivery, cx: &mut Context<Self>) {
        if u.key != self.key() {
            return;
        }
        let Some(sent) = self.uploads.remove(&u.tag) else {
            return;
        };
        match u.result {
            Ok(()) => {
                let now: DateTime<Utc> = Utc::now();
                let time = self.clock(cx).hms(now);
                self.upload_notices.push(Notice::status(format!(
                    "uploaded {} {} to {} {time}",
                    sent.document, sent.key, u.target
                )));
                self.uploading.succeeded += 1;
                if self.uploading.complete() {
                    self.uploaded_at = Some(now);
                    self.rebuild_model(cx);
                }
            }
            Err(e) => {
                self.uploading.failed += 1;
                // A publish with a document down never reads `uploaded`.
                if self.uploaded_at.take().is_some() {
                    self.rebuild_model(cx);
                }
                self.upload_notices.push(Notice::danger(format!(
                    "upload {} {} to {} failed: {e}",
                    sent.document, sent.key, u.target
                )));
            }
        }
        cx.notify();
    }

    /// The document's stage tables, as the config carries them.
    pub(super) fn sources(&self) -> Option<Arc<BTreeMap<StageName, toml::Table>>> {
        self.shared
            .config
            .borrow()
            .as_ref()
            .map(|c| c.sources.clone())
    }

    /// The one door the graph edits leave through: the batch goes to the
    /// shell as it stands, the last verb's refusal and the last edit's
    /// answers leave with it, and the shell's answer is read off the frame
    /// on the next frame change.
    pub(super) fn queue_edits(&mut self, edits: Vec<ConfigEdit>, cx: &mut Context<Self>) {
        self.frame.queue_config_edits(edits, cx);
        self.verb_notice = None;
        self.edit_notices.clear();
        cx.notify();
    }

    /// The shell's answers to the edits this tile queued, taken off the
    /// frame when it notifies: a fork is status (muted, kept until the
    /// next edit goes out), a refusal danger (`escape` dismisses it).
    pub(super) fn take_edit_notices(&mut self, cx: &mut Context<Self>) {
        let id = self.id;
        let notices = self
            .frame
            .entity()
            .update(cx, |f, _| f.take_tile_notices(id));
        if notices.is_empty() {
            return;
        }
        for n in notices {
            self.edit_notices.push(match n {
                TileNotice::Forked(text) => Notice::status(text),
                TileNotice::Refused(text) => Notice::danger(text),
            });
        }
        cx.notify();
    }

    /// Whether the reader would still accept `pipeline` with `edits`
    /// applied (`core::edits::would_read` over the config's stage tables,
    /// pipelines table, schema and targets). A refusal is a danger notice
    /// in the reader's words and `false`: the caller writes nothing.
    fn validated(&mut self, pipeline: &str, edits: &[ConfigEdit], cx: &mut Context<Self>) -> bool {
        let Some(config) = self.shared.config.borrow().clone() else {
            self.refuse(NO_PIPELINE, cx);
            return false;
        };
        let verdict: Result<(), Diagnostic> = would_read(
            &config.sources,
            &config.pipelines_table,
            &config.schema,
            &config.egress,
            pipeline,
            edits,
        );
        match verdict {
            Ok(()) => true,
            Err(d) => {
                let notice = Notice::danger(d.message);
                // The refusal names its stage by path: a press on the
                // notice lands the cursor there.
                self.note_stage(notice.clone(), d.path.as_deref());
                self.verb_notice = Some(notice);
                cx.notify();
                false
            }
        }
    }

    /// The connect picker's pick: `from` becomes the next input of `stage`,
    /// once the reader agrees.
    pub(super) fn connect(
        &mut self,
        stage: &str,
        from: &str,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        let pipeline = self.pipeline().ok_or(NO_PIPELINE)?;
        let sources = self.sources().ok_or(NO_PIPELINE)?;
        let source = sources
            .get(stage)
            .ok_or_else(|| format!("{stage} is not in the document"))?;
        let edits = vec![connect_edit(&pipeline, stage, from, source)?];
        if self.validated(&pipeline.name, &edits, cx) {
            self.queue_edits(edits, cx);
        }
        Ok(())
    }

    /// The disconnect picker's pick: `input` is struck from `stage`, once
    /// the reader agrees — a required input's loss leaves the stage short
    /// of a port and is refused; a variadic or gate input's is not.
    pub(super) fn disconnect(
        &mut self,
        stage: &str,
        input: &str,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        let pipeline = self.pipeline().ok_or(NO_PIPELINE)?;
        let sources = self.sources().ok_or(NO_PIPELINE)?;
        let source = sources
            .get(stage)
            .ok_or_else(|| format!("{stage} is not in the document"))?;
        let edits = vec![disconnect_edit(&pipeline, stage, input, source)?];
        if self.validated(&pipeline.name, &edits, cx) {
            self.queue_edits(edits, cx);
        }
        Ok(())
    }

    /// The live pipeline, the cursor's stage in it and the delete batch
    /// for it, or the refusal: no pipeline, no cursor, a stage a lower
    /// layer defines (`{stage} comes from the {layer} layer — there is
    /// nothing of yours to delete`, the dialog's words: a `None` removes
    /// the user's copy alone, so the stage would stay in force with its
    /// readers stripped).
    fn delete_plan(&self) -> Result<(Pipeline, StageName, Vec<ConfigEdit>, usize), String> {
        let config = self.shared.config.borrow().clone().ok_or(NO_PIPELINE)?;
        let pipeline = self.pipeline().ok_or(NO_PIPELINE)?;
        let stage = self.cursor.clone().ok_or(NO_CURSOR)?;
        if pipeline.stage(&stage).is_none() {
            return Err(NO_CURSOR.to_string());
        }
        if let Some(layer) = config.inherited.get(&stage) {
            return Err(format!(
                "{stage} comes from the {} layer \u{2014} there is nothing of yours to delete",
                layer.name()
            ));
        }
        let (edits, edges) = delete_edits(&pipeline, &stage, &config.sources);
        Ok((pipeline, stage, edits, edges))
    }

    /// `d`: ask `Delete {stage} and its {n} edges? y/n` on the bar, `n`
    /// being the edges into the stages that read it; a stage nothing reads
    /// asks `Delete {stage}? y/n`. Refused for an inherited stage, and,
    /// in the reader's words, for a stage whose readers would be left
    /// short of a required port.
    pub(super) fn delete_verb(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        let (pipeline, stage, edits, edges) = self.delete_plan()?;
        if !self.validated(&pipeline.name, &edits, cx) {
            return Ok(());
        }
        self.verb_notice = None;
        let prompt = match edges {
            0 => format!("Delete {stage}? y/n"),
            1 => format!("Delete {stage} and its 1 edge? y/n"),
            n => format!("Delete {stage} and its {n} edges? y/n"),
        };
        confirm::arm(self, Pending::Delete { stage }, prompt, window, cx);
        cx.notify();
        Ok(())
    }

    /// `y`: the batch is built and read again over the live pipeline (a
    /// reload may have moved under the question) and queued as one; the
    /// cursor goes to the stage's first input, else its first consumer,
    /// else the first other card in layout order, since the stage's own
    /// card is about to go.
    fn submit_delete(&mut self, stage: StageName, cx: &mut Context<Self>) {
        let (pipeline, planned, edits, _) = match self.delete_plan() {
            Ok(plan) => plan,
            Err(reason) => {
                self.refuse(reason, cx);
                return;
            }
        };
        if planned != stage {
            self.refuse(
                format!("the question named {stage}; the cursor is on {planned}"),
                cx,
            );
            return;
        }
        if !self.validated(&pipeline.name, &edits, cx) {
            return;
        }
        let s = pipeline.stage(&stage).expect("delete_plan found it");
        let next = s
            .inputs
            .first()
            .cloned()
            .or_else(|| pipeline.consumers(&stage).first().map(|c| c.name.clone()))
            .or_else(|| {
                self.model.as_ref().and_then(|m| {
                    m.layout
                        .cards
                        .iter()
                        .map(|c| c.stage.clone())
                        .find(|other| *other != stage)
                })
            });
        self.queue_edits(edits, cx);
        self.set_cursor(next, cx);
    }

    /// The armed question's text, `None` with none armed.
    #[cfg(test)]
    pub(crate) fn confirm_text(&self) -> Option<String> {
        self.confirm.as_ref().map(|c| c.prompt_text().to_string())
    }
}

impl ConfirmHost for CalibrationTile {
    type Payload = Pending;

    fn confirm_slot(&mut self) -> &mut Option<Confirm<Pending>> {
        &mut self.confirm
    }

    fn confirmed(&mut self, pending: Pending, _window: &mut Window, cx: &mut Context<Self>) {
        match pending {
            Pending::Publish {
                target,
                document,
                underlying,
                source,
            } => self.submit_publish(target, document, underlying, source, cx),
            Pending::Seed { stage, params } => self.submit_seed(stage, params, cx),
            Pending::Delete { stage } => self.submit_delete(stage, cx),
        }
        cx.notify();
    }

    /// Any other answer: the question leaves and nothing else changes.
    fn cancelled(&mut self, _pending: Pending, _window: &mut Window, cx: &mut Context<Self>) {
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::testing::builtin_pipeline;

    /// The builtin publish reads two rasters, each behind one fit: the
    /// fits' series, in port order. Its check input names no series.
    #[test]
    fn publish_series_names_the_fits_behind_the_rasters() {
        let pipeline = builtin_pipeline();
        let (publish, document, target) = publish_stage(&pipeline).expect("a publish stage");
        assert_eq!((document, target), ("rate_curve", "sophis"));
        assert_eq!(publish_series(&pipeline, publish), ["repo", "box"]);
        // A raster fed by no fit names itself.
        let mut bare = pipeline.clone();
        let raster = bare
            .stages
            .iter()
            .position(|s| s.name == "repo_curve")
            .unwrap();
        bare.stages[raster].inputs = vec!["implied_rates".into()];
        let publish = publish_stage(&bare).unwrap().0;
        assert_eq!(publish_series(&bare, publish), ["repo_curve", "box"]);
    }
}
