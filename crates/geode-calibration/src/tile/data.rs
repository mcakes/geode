//! The tile's data flow: the source documents in, the runs out.
//!
//! Every source stage's dataset is read by the underlying's key prefix, so
//! a two-part-key dataset (a chain per expiry, a curve per series) answers
//! every document of the underlying in one snapshot. The reads go out in
//! sequence under ONE `FollowingQuery` tag, all keyed by the tile: the
//! query pool keeps one request per key and the flip barrier one entry per
//! key, so concurrent reads would supersede each other. The set is the
//! tile's one arrival; when it is complete and the pipeline runs on input,
//! a run goes out, tagged by the tile's own run counter.
//!
//! Each source is watched for publications under the underlying. A publish
//! asks that source again and no other; the rest keep their rows, and the
//! run goes out again once the set is complete. A followed group's scope
//! naming another underlying clears the results and the documents at once,
//! before the new underlying's arrive: a card must never show one
//! underlying's fit under another's name.
//!
//! A config push (`config_changed`) keeps the results and the documents:
//! a stage whose definition changed, and every stage downstream of it,
//! paints stale until its next outcome, and only a source stage's change
//! asks the documents again. A run, seed or publish out across the push
//! was computed over the old definition: its tag is forgotten so the late
//! answer is dropped, the user lane's under a notice saying so.
//!
//! Each source's publication time in hand is read against the shared
//! `stale_after` (`Shared::stale_after`, `[blotter] stale_after`): a
//! source older than it paints its card's status time stale, and the
//! header's time when it is the newest. The verdict is a comparison with
//! the wall clock OR the stale timer's fire for that time, so an idle
//! tile turns stale on time (`arm_stale`); a newer publication re-arms
//! and forgets the old verdict, so a fresh delivery never paints stale.
//!
//! An `Evaluate` answer (the fit view's draft curve) is routed apart: it
//! is matched against its own tag and handed to `fit::deliver_evaluate`,
//! and never merges into the results. A `Seed` answer merges as any
//! outcome does and then consumes the draft it came from
//! (`seed_answered`), noting the time on the stage until its next outcome.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use chrono::{DateTime, Utc};
use geode_core::calibration::{
    CalibrationOutcome, CalibrationRequest, Pipeline, REQUEST_STAGE, RunAction, RunMode, Stage,
    StageInput, StageKind, StageName, StageStatus,
};
use geode_core::clock::Clock;
use geode_core::document::{DocumentRows, documents_from_snapshot, join_key};
use geode_core::link::{Group, underlying_of};
use geode_core::query::{DocumentParams, QueryKey, QueryOutcome};
use geode_core::snapshot::Snapshot;
use geode_shell::frame::{FrameVersions, PublicationWatch};
use geode_tile::following::{Arrival, DeferredDoor, Delivered, FrameDoor, Promotion, Unanswered};
use geode_tile::header::TimeRun;
use geode_tile::notice::Notice;
use geode_tile::stale::StaleTimer;
use gpui::{App, Context};

use super::CalibrationTile;
use super::paint::Chrome;
use crate::core::layout::{LayoutInput, layout, nth};
use crate::core::model::{ModelInput, build};

/// The run refusal's notice: the data handle's calibration queue is full.
pub const QUEUE_FULL: &str = "calibration queue full";

/// A seed or a publish out when a config push staled its stage: the
/// answer is dropped when it lands, and the trader learns at the push.
pub const SEED_STALE: &str = "seed answered after the stage changed \u{2014} run again";
pub const PUBLISH_STALE: &str = "publish answered after the stage changed \u{2014} run again";

/// The source documents in hand and what is still owed.
#[derive(Default)]
pub(super) struct Sources {
    /// Each source stage's documents, one per key tuple under the
    /// underlying, in the answer's order.
    pub rows: BTreeMap<StageName, Vec<Arc<DocumentRows>>>,
    /// Source stages asked and not yet answered, or whose read failed: the
    /// model paints them `waiting` and no run goes out while one remains.
    pub pending: BTreeSet<StageName>,
    /// One publication watch per source stage, on its dataset under the
    /// underlying.
    pub watches: Vec<(StageName, PublicationWatch)>,
    /// The source time of each source's documents in hand, with its
    /// dataset: the snapshot's provenance for that dataset, which a
    /// document read reports as its partition's publication time. The
    /// header shows the newest (`refresh_times`). A source whose answer
    /// carried no parseable time has no entry.
    pub times: BTreeMap<StageName, (String, DateTime<Utc>)>,
    /// Each source's watch revision when it was last asked; a watch past
    /// its entry is a source to ask again.
    asked: BTreeMap<StageName, u64>,
}

/// Which read is out. Any outcome under another tag is dropped.
pub(super) enum Fetch {
    Idle,
    Reading {
        tag: u64,
        underlying: String,
        /// The stage and dataset of the read out now.
        out: (StageName, String),
        /// The reads still to make, in pipeline order.
        queue: VecDeque<(StageName, String)>,
        /// The notices the reads so far earned (a failed read, an empty
        /// answer), kept until the sequence ends.
        notices: Vec<Notice>,
    },
}

/// The counters the documents depend on: the as-of and the watched
/// publications always; the scope too while following a group, because a
/// group's scope names the underlying. Unfollowed, the tile reads no scope.
fn differs(following: bool) -> impl Fn(FrameVersions, FrameVersions) -> bool {
    move |a, b| a.as_of != b.as_of || a.data != b.data || (following && a.scope != b.scope)
}

/// The source stages of `pipeline` with their datasets, in document order.
fn source_stages(pipeline: &Pipeline) -> Vec<(StageName, String)> {
    pipeline
        .stages
        .iter()
        .filter_map(|s| match &s.kind {
            StageKind::Source { dataset, .. } => Some((s.name.clone(), dataset.clone())),
            _ => None,
        })
        .collect()
}

/// What a new definition of the shown pipeline means for the results in
/// hand, read against the old one (`None` when the results belong to no
/// pipeline of this name: every stage is then new).
struct Reconciled {
    /// The stages whose definition changed (their merged table, or their
    /// kind or inputs) or that are new, and every stage downstream of one
    /// in the new pipeline: a result they hold is stale.
    stale: BTreeSet<StageName>,
    /// The source stages added or whose dataset or series changed: the
    /// documents in hand are not theirs.
    sources_changed: BTreeSet<StageName>,
}

fn reconcile(
    old: Option<(&Pipeline, &BTreeMap<StageName, toml::Table>)>,
    new: &Pipeline,
    new_tables: &BTreeMap<StageName, toml::Table>,
) -> Reconciled {
    let before = |s: &Stage| old.and_then(|(p, _)| p.stage(&s.name));
    let changed: Vec<&Stage> = new
        .stages
        .iter()
        .filter(|s| match (before(s), old) {
            (Some(was), Some((_, tables))) => {
                was != *s || tables.get(&s.name) != new_tables.get(&s.name)
            }
            _ => true,
        })
        .collect();
    // Every stage a changed one feeds, transitively, over the new edges.
    let mut stale = BTreeSet::new();
    let mut frontier: Vec<&str> = changed.iter().map(|s| s.name.as_str()).collect();
    while let Some(name) = frontier.pop() {
        if !stale.insert(name.to_string()) {
            continue;
        }
        frontier.extend(new.consumers(name).iter().map(|c| c.name.as_str()));
    }
    let sources_changed = changed
        .iter()
        .filter(|s| matches!(s.kind, StageKind::Source { .. }))
        .filter(|s| before(s).is_none_or(|was| was.kind != s.kind))
        .map(|s| s.name.clone())
        .collect();
    Reconciled {
        stale,
        sources_changed,
    }
}

/// Whether `from`, or any stage downstream of it in `pipeline`, is in
/// `set`: the stages a `Seed { stage: from }` answer reports, against the
/// stale set.
fn reaches(pipeline: &Pipeline, from: &str, set: &BTreeSet<StageName>) -> bool {
    let mut seen: BTreeSet<&str> = BTreeSet::new();
    let mut frontier: Vec<&str> = vec![from];
    while let Some(name) = frontier.pop() {
        if !seen.insert(name) {
            continue;
        }
        if set.contains(name) {
            return true;
        }
        frontier.extend(pipeline.consumers(name).iter().map(|c| c.name.as_str()));
    }
    false
}

/// The source time a document read of `dataset` reports: the snapshot's
/// provenance entry for the dataset, parsed. `None` when the answer names
/// no time or one that does not parse; such a source shows no time.
fn source_time_of(snapshot: &Snapshot, dataset: &str) -> Option<DateTime<Utc>> {
    snapshot
        .provenance()
        .datasets
        .iter()
        .find(|f| f.dataset == dataset)
        .and_then(|f| f.as_of.as_deref())
        .and_then(|t| DateTime::parse_from_rfc3339(t).ok())
        .map(|t| t.with_timezone(&Utc))
}

/// The notice while no underlying is set: the group's, when following.
pub(super) fn no_underlying(following: Option<Group>) -> String {
    match following {
        Some(g) => format!("no underlying in {}", g.letter()),
        None => "no underlying".to_string(),
    }
}

impl CalibrationTile {
    pub(super) fn key(&self) -> QueryKey {
        QueryKey(self.id.0)
    }

    fn versions(&self, cx: &App) -> FrameVersions {
        self.frame
            .read(cx)
            .versions_for(self.sources.watches.iter().map(|(_, w)| w))
    }

    fn is_following(&self, cx: &App) -> bool {
        self.frame.read(cx).following().is_some()
    }

    /// The underlying, owned: the followed group's single value, else the
    /// tile's own.
    pub(super) fn underlying(&self, cx: &App) -> Option<String> {
        let frame = self.frame.read(cx);
        match frame.following() {
            Some(_) => underlying_of(frame.scope()).map(str::to_string),
            None => self.underlying.clone(),
        }
    }

    /// The pipeline shown, cloned out of the shared config; `None` with no
    /// config or no pipeline of the tile's name.
    pub(super) fn pipeline(&self) -> Option<Pipeline> {
        let config = self.shared.config.borrow();
        config.as_ref().and_then(|c| self.pipeline_in(c)).cloned()
    }

    pub(super) fn clock(&self, cx: &App) -> Clock {
        cx.try_global::<geode_shell::clock::AppClock>()
            .map(|c| c.0)
            .unwrap_or_else(|| Clock::machine().0)
    }

    /// Report a submission through the door `arrival` names.
    fn submitted(
        &mut self,
        ok: bool,
        unanswered: Unanswered,
        arrival: Arrival,
        cx: &mut Context<Self>,
    ) {
        let key = self.key();
        self.following
            .submitted(ok, unanswered, &mut arrival.door(&self.frame, cx), key);
    }

    /// Rebuild the render model from the pipeline, the results, the
    /// waiting sources, the stale sources, the cursor, the filter and the
    /// viewport paint measured. Called after every change to one of them,
    /// never in render.
    pub(super) fn rebuild_model(&mut self, cx: &App) {
        // The stale verdict per source, read once here for the cards and
        // the header's time, and recorded (`model_stale`) even with no
        // graph to build, so a notify finds nothing moved until it does.
        let stale = self.stale_sources_now(Utc::now());
        let newest_stale = self
            .sources
            .times
            .iter()
            .max_by_key(|(_, (_, at))| *at)
            .is_some_and(|(stage, _)| stale.contains(stage));
        if let Some(run) = self.header.time.as_mut() {
            run.stale = newest_stale;
        }
        // The live pipeline, or the held one while the config has dropped
        // it (`graph_pipeline`): the graph stays under the finding.
        let Some(pipeline) = self.graph_pipeline() else {
            self.model = None;
            self.model_pipeline = None;
            self.model_stale = stale;
            self.chrome = Chrome::default();
            return;
        };
        let pipeline = Rc::new(pipeline);
        self.model_pipeline = Some(Rc::clone(&pipeline));
        let pipeline = &*pipeline;
        self.model_version += 1;
        let placed = layout(LayoutInput {
            pipeline,
            width: self.viewport.width,
            height: self.viewport.height,
            rem: self.viewport.rem,
        });
        let model = build(ModelInput {
            pipeline,
            results: &self.results,
            waiting: &self.sources.pending,
            cursor: self.cursor.as_deref(),
            filter: self.filter.as_deref(),
            // The connect picker's highlighted candidate into its stage.
            preview_edge: self
                .preview_edge
                .as_ref()
                .map(|(from, to)| (from.as_str(), to.as_str())),
            uploaded_at: self.uploaded_at,
            seeded_at: self
                .seeded_at
                .as_ref()
                .map(|(stage, at)| (stage.as_str(), *at)),
            stale_sources: &stale,
            layout: placed,
            clock: self.clock(cx),
            version: self.model_version,
        });
        self.model_stale = stale;
        self.chrome = Chrome::prepare(self.id.0, &model);
        self.model = Some(Rc::new(model));
        // An open menu's rows promise what the results allow.
        self.refresh_menu(cx);
    }

    /// The header's time: the newest source time among the documents in
    /// hand, as `{dataset} HH:MM` on the display clock; none with no
    /// document. Rebuilt when a source answers, when the documents are
    /// cleared and when a config push drops or changes a source, never in
    /// render. The source times changed, so the stale wake-ups are armed
    /// again here; the run's `stale` flag is set with the model, which
    /// every caller rebuilds next.
    fn refresh_times(&mut self, cx: &mut Context<Self>) {
        let clock = self.clock(cx);
        self.header.time =
            self.sources
                .times
                .values()
                .max_by_key(|(_, at)| *at)
                .map(|(dataset, at)| TimeRun {
                    label: format!("{dataset} {}", clock.hm(*at)).into(),
                    stale_label: None,
                    stale: false,
                });
        self.arm_stale(cx);
    }

    fn stale_slot(t: &mut Self) -> &mut StaleTimer {
        &mut t.stale_timer
    }

    /// A wake-up at each source's publication time plus `stale_after`, so
    /// an idle tile's card turns stale on time; none while hidden (the
    /// show arms again, and the clock comparison covers what passed
    /// meanwhile). Armed with the wall clock: the displayed time goes
    /// through the display clock, the deadline does not. The kit keeps
    /// the first deadline for an unchanged set and forgets its verdict
    /// for a changed one.
    pub(super) fn arm_stale(&mut self, cx: &mut Context<Self>) {
        if !self.visible {
            self.stale_timer.disarm();
            return;
        }
        let times = self.sources.times.values().map(|(_, at)| *at).collect();
        let after = self.shared.stale_after.get();
        self.stale_timer
            .arm_each(times, after, Utc::now(), cx, Self::stale_slot);
    }

    /// The factory stored a new `stale_after`: every deadline moves, so
    /// the wake-ups are re-armed at the new threshold (the old verdict
    /// forgotten with it) and the cards and header re-read against it.
    pub(crate) fn stale_after_changed(&mut self, cx: &mut Context<Self>) {
        self.arm_stale(cx);
        self.rebuild_model(cx);
        cx.notify();
    }

    /// Whether a source publication at `at` reads stale under `after`:
    /// older than it by the wall clock `now`, or its wake-up fired under
    /// that same threshold (the timer's verdict holds where the wall clock
    /// disagrees: a test clock, a clock stepped back).
    fn source_stale(&self, at: DateTime<Utc>, after: Duration, now: DateTime<Utc>) -> bool {
        (now - at).to_std().is_ok_and(|age| age > after) || self.stale_timer.fired_for(at, after)
    }

    /// The source stages whose publication in hand reads stale at `now`.
    fn stale_sources_now(&self, now: DateTime<Utc>) -> BTreeSet<StageName> {
        let after = self.shared.stale_after.get();
        self.sources
            .times
            .iter()
            .filter(|(_, (_, at))| self.source_stale(*at, after, now))
            .map(|(stage, _)| stage.clone())
            .collect()
    }

    /// After any notify: whether a source's verdict differs from the one
    /// the model was built with, which only a wake-up (or the wall clock
    /// crossing a threshold between rebuilds) can bring about; a scan of
    /// the few source times, nothing allocated.
    pub(super) fn stale_moved(&self) -> bool {
        let after = self.shared.stale_after.get();
        let now = Utc::now();
        self.sources.times.iter().any(|(stage, (_, at))| {
            self.source_stale(*at, after, now) != self.model_stale.contains(stage)
        })
    }

    /// The factory stored a new config (the bridge's startup push or a
    /// reload). The pipeline is read again by name and compared, stage by
    /// stage, with the definition the results in hand were computed over
    /// (`last_pipeline` and `definition`, `reconcile`): a stage whose
    /// table, kind or inputs changed, and every stage downstream of it in
    /// the new pipeline, has its result marked `Stale` — its time and
    /// summary kept, so the card still says what ran — until the next
    /// outcome replaces it; a stage the new pipeline lacks loses its
    /// result; a new stage has none. Nothing else is reset: the cursor
    /// stays (moving to the first card in layout order only when its stage
    /// is gone), as do the filter, the scroll and the documents in hand.
    /// The documents are asked again only when a source stage's dataset or
    /// series changed or a source was added, since the documents in hand
    /// are the old source's: at once when shown, else on the next show.
    /// The push itself submits no run; the next publication or `r` runs.
    /// A run still out when a stage went stale is forgotten (its tag
    /// dropped), since its answer was computed over the old definition and
    /// would repaint the stale card as current. So is a seed when its
    /// stage or any stage downstream of it went stale (its answer reports
    /// all of them), and a publish out while any stage did (its rows were
    /// rasterized over the old definition): the flight ends here, under a
    /// status notice naming it, so the trader learns at the push rather
    /// than waiting on an answer that will be dropped.
    ///
    /// A pipeline the reader dropped compares nothing: the held graph and
    /// its results stand under the finding's notice (`graph_pipeline`),
    /// and the baseline waits for the document to be fixed, so a change
    /// made while it was dropped is still found. An open picker list
    /// (about the old pipeline) closes. The model is rebuilt once.
    pub(crate) fn config_changed(&mut self, cx: &mut Context<Self>) {
        self.drop_stale_picker(cx);
        let mut ask = false;
        if let Some(new) = self.pipeline() {
            let tables = {
                let config = self.shared.config.borrow();
                config
                    .as_ref()
                    .map(|c| Arc::clone(&c.sources))
                    .unwrap_or_default()
            };
            let old = self
                .last_pipeline
                .as_ref()
                .filter(|p| p.name == new.name)
                .map(|p| (p, &self.definition));
            let found = reconcile(old, &new, &tables);
            self.results.retain(|name, _| new.stage(name).is_some());
            for name in &found.stale {
                if let Some(result) = self.results.get_mut(name) {
                    result.status = StageStatus::Stale;
                }
            }
            // The fit view stays only while its stage survives with its
            // knot count; a draft of a gone or reshaped stage goes, and an
            // evaluation of a stage gone stale is forgotten.
            self.reconcile_fit(&new, &found.stale, cx);
            // A run out now was computed over the old definition: its
            // answer would repaint a stale card as current. The tag is
            // forgotten, so the late answer is dropped; the next
            // publication or `r` runs over the new definition.
            if !found.stale.is_empty() {
                self.last_run_tag = None;
                // The user lane too: a seed answers for its stage and
                // every stage downstream of it, so one of those going
                // stale makes its answer the old definition's; a publish
                // of anything does.
                let seed_stale = self
                    .seeding
                    .as_ref()
                    .is_some_and(|s| reaches(&new, &s.stage, &found.stale));
                if seed_stale {
                    self.seeding = None;
                    self.last_user_tag = None;
                    self.run_notice = Some(Notice::status(SEED_STALE));
                }
                if self.publishing.take().is_some() {
                    self.last_user_tag = None;
                    self.run_notice = Some(Notice::status(PUBLISH_STALE));
                }
            }
            // A source gone takes its documents and its wait with it: a
            // wait on a stage the pipeline lacks would hold every run.
            let sources: BTreeSet<StageName> = source_stages(&new)
                .into_iter()
                .map(|(stage, _)| stage)
                .collect();
            self.sources.rows.retain(|s, _| sources.contains(s));
            self.sources.times.retain(|s, _| sources.contains(s));
            self.sources.pending.retain(|s| sources.contains(s));
            self.sources.asked.retain(|s, _| sources.contains(s));
            // A changed source's documents in hand are the old source's:
            // they go and the source waits, so no run reads them.
            for stage in &found.sources_changed {
                self.sources.rows.remove(stage);
                self.sources.times.remove(stage);
                self.sources.pending.insert(stage.clone());
            }
            self.refresh_times(cx);
            ask = !found.sources_changed.is_empty();
            if self
                .cursor
                .as_deref()
                .is_some_and(|c| new.stage(c).is_none())
            {
                let placed = layout(LayoutInput {
                    pipeline: &new,
                    width: self.viewport.width,
                    height: self.viewport.height,
                    rem: self.viewport.rem,
                });
                self.cursor = nth(&placed, 1);
            }
        }
        self.refresh_chrome(cx);
        // A session's drafts and view waiting for the pipeline.
        self.adopt_restored(cx);
        self.touch_fit();
        if ask && self.visible {
            self.requery(cx);
        } else {
            self.requery_due |= ask;
            self.rebuild_model(cx);
        }
        cx.notify();
    }

    pub(crate) fn requery(&mut self, cx: &mut Context<Self>) {
        self.requery_with(Arrival::Now, cx);
    }

    /// Ask every source for the current underlying's documents.
    pub(super) fn requery_with(&mut self, arrival: Arrival, cx: &mut Context<Self>) {
        self.requery_sources(None, arrival, cx);
    }

    /// Forget the last underlying's documents and results. A run, publish,
    /// evaluation or upload still out for it is no longer this tile's: its
    /// tags are forgotten, so its answer is dropped, and the verbs' notices
    /// about it leave with it. A question armed over it is withdrawn, never
    /// answered: `y` must not publish another underlying than the one the
    /// question named. The menu's rows were about it too. The fit view
    /// closes and its drafts go when an underlying was loaded and `next`,
    /// the one about to be, is another (or none), and when the drafts are
    /// bound to another underlying (`drafts_underlying`); a restored
    /// session's first load of the underlying it was saved under keeps
    /// both. Either way before anything is asked for the next one.
    fn clear_loaded(&mut self, next: Option<&str>, cx: &mut Context<Self>) {
        self.evaluate_tag = None;
        let flipped = self.loaded_for.is_some() && self.loaded_for.as_deref() != next;
        let bound_elsewhere = self
            .drafts_underlying
            .as_deref()
            .is_some_and(|bound| Some(bound) != next);
        if flipped || bound_elsewhere {
            self.forget_drafts(cx);
        }
        self.touch_fit();
        self.results.clear();
        self.sources.rows.clear();
        self.sources.times.clear();
        self.sources.pending.clear();
        self.sources.asked.clear();
        self.refresh_times(cx);
        self.last_run_tag = None;
        self.last_user_tag = None;
        self.run_notice = None;
        self.run_due = false;
        self.requery_due = false;
        self.fetch = Fetch::Idle;
        self.publishing = None;
        self.seeding = None;
        self.seeded_at = None;
        self.uploads.clear();
        self.uploading = Default::default();
        self.uploaded_at = None;
        self.verb_notice = None;
        self.upload_notices.clear();
        let _ = geode_tile::confirm::withdraw(self, cx);
        self.close_menu(cx);
    }

    /// `:pipeline <name>`: show another pipeline of the document. What was
    /// loaded belonged to the old one, so the results, the documents and
    /// the watches go, the question and the menu close, a cursor the new
    /// pipeline lacks is dropped, and a shown tile asks the new sources.
    pub(super) fn switch_pipeline(
        &mut self,
        name: String,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        let known = {
            let config = self.shared.config.borrow();
            config
                .as_ref()
                .is_some_and(|c| c.pipelines.pipelines.iter().any(|p| p.name == name))
        };
        if !known {
            return Err(format!("unknown pipeline '{name}'"));
        }
        if self.pipeline_name.as_deref() == Some(name.as_str()) {
            return Ok(());
        }
        self.pipeline_name = Some(name);
        // The hold was the old pipeline's; the new one is live, or nothing.
        self.last_pipeline = None;
        self.clear_loaded(None, cx);
        // Whether or not anything was loaded, the drafts named the old
        // pipeline's stages.
        self.forget_drafts(cx);
        self.loaded_for = None;
        self.sources.watches.clear();
        let keep = self
            .pipeline()
            .is_some_and(|p| self.cursor.as_deref().is_some_and(|c| p.stage(c).is_some()));
        if !keep {
            self.cursor = None;
        }
        self.refresh(cx);
        if self.visible {
            self.requery(cx);
        }
        cx.notify();
        Ok(())
    }

    /// The request for `action` over `pipeline` and every source's
    /// documents in hand, under the next tag. Every request of either lane
    /// takes the next value, so no two answers share a tag.
    pub(super) fn request(
        &mut self,
        pipeline: Pipeline,
        underlying: String,
        action: RunAction,
    ) -> CalibrationRequest {
        let inputs: Vec<StageInput> = source_stages(&pipeline)
            .into_iter()
            .map(|(stage, _)| StageInput {
                rows: self.sources.rows.get(&stage).cloned().unwrap_or_default(),
                stage,
            })
            .collect();
        self.run_tag += 1;
        CalibrationRequest {
            key: self.key(),
            tag: self.run_tag,
            submitted: Instant::now(),
            pipeline,
            underlying,
            inputs,
            action,
        }
    }

    /// Ask the sources in `only` (every source when `None`), plus any still
    /// pending from an earlier ask, for the current underlying, in
    /// sequence under one new tag. The others keep their rows. A change of
    /// underlying first clears everything the last one left and watches
    /// the datasets under the new one.
    fn requery_sources(
        &mut self,
        only: Option<BTreeSet<StageName>>,
        arrival: Arrival,
        cx: &mut Context<Self>,
    ) {
        let following = self.frame.read(cx).following();
        let (underlying, pipeline) = (self.underlying(cx), self.pipeline());
        let (Some(u), Some(pipeline)) = (underlying, pipeline) else {
            // Nothing to ask: clear what belonged to the last underlying
            // and answer the barrier. `KeepActed` keeps the versions asked
            // under, so only a change the tile follows asks again rather
            // than every frame notification; the tag moves, so a late
            // answer for the old underlying is stale.
            self.clear_loaded(None, cx);
            self.loaded_for = None;
            self.sources.watches.clear();
            self.read_notices = vec![Notice::status(no_underlying(following))];
            let versions = self.versions(cx);
            self.following.begin(versions, Instant::now());
            self.submitted(false, Unanswered::KeepActed, arrival, cx);
            self.rebuild_model(cx);
            cx.notify();
            return;
        };
        let sources = source_stages(&pipeline);
        let mut only = only;
        if self.loaded_for.as_deref() != Some(u.as_str()) {
            self.clear_loaded(Some(&u), cx);
            self.loaded_for = Some(u.clone());
            only = None;
            // A session's drafts and view saved under this underlying are
            // adopted now (another underlying's are dropped).
            self.adopt_restored(cx);
        }
        // The watches follow the underlying and the pipeline's sources.
        let batch = join_key(std::slice::from_ref(&u));
        let watched = self.sources.watches.len() == sources.len()
            && self
                .sources
                .watches
                .iter()
                .zip(&sources)
                .all(|((ws, w), (s, ds))| ws == s && w.is_for(ds, Some(&batch)));
        if !watched {
            self.sources.watches = self.frame.update(cx, |f, _| {
                sources
                    .iter()
                    .map(|(s, ds)| (s.clone(), f.watch_publications(ds, Some(&batch))))
                    .collect()
            });
            only = None;
        }
        let stages: Vec<(StageName, String)> = sources
            .iter()
            .filter(|(s, _)| {
                only.as_ref()
                    .is_none_or(|set| set.contains(s) || self.sources.pending.contains(s))
            })
            .cloned()
            .collect();
        // `begin` drops whatever was staged for the previous question.
        let submitted = Instant::now();
        let versions = self.versions(cx);
        let tag = self.following.begin(versions, submitted);
        self.read_notices.clear();
        self.run_due = false;
        self.requery_due = false;
        {
            let frame = self.frame.read(cx);
            for (stage, _) in &stages {
                self.sources.pending.insert(stage.clone());
                let revision = self
                    .sources
                    .watches
                    .iter()
                    .find(|(s, _)| s == stage)
                    .map_or(0, |(_, w)| frame.versions_for([w]).data);
                self.sources.asked.insert(stage.clone(), revision);
            }
        }
        let mut queue: VecDeque<(StageName, String)> = stages.into();
        let Some(first) = queue.pop_front() else {
            // Nothing to ask: no source stage, or none owed. The barrier is
            // answered and the set is complete as it stands.
            self.fetch = Fetch::Idle;
            self.submitted(false, Unanswered::KeepActed, arrival, cx);
            self.on_sources_complete(cx);
            self.rebuild_model(cx);
            cx.notify();
            return;
        };
        let queued = self.ask(&u, &first.1, tag, cx);
        match &queued {
            Ok(()) => {
                self.fetch = Fetch::Reading {
                    tag,
                    underlying: u,
                    out: first,
                    queue,
                    notices: Vec::new(),
                }
            }
            // A queue refusal is a status notice, as the run's is: nothing
            // broke, the next change retries.
            Err(refusal) => {
                self.fetch = Fetch::Idle;
                self.read_notices.push(Notice::status(format!(
                    "document request refused: {refusal}"
                )));
            }
        }
        self.submitted(queued.is_ok(), Unanswered::Retry, arrival, cx);
        self.rebuild_model(cx);
        cx.notify();
    }

    /// One document read: `dataset` under the underlying's key prefix.
    fn ask(
        &self,
        underlying: &str,
        dataset: &str,
        tag: u64,
        cx: &App,
    ) -> Result<(), geode_data::Refusal> {
        let as_of = self.frame.read(cx).as_of().clone();
        self.shared.data.document(DocumentParams {
            key: self.key(),
            tag,
            submitted: Instant::now(),
            dataset: dataset.to_string(),
            document_key: vec![underlying.to_string()],
            as_of,
        })
    }

    /// A document read's answer: the read out is decoded and its stage
    /// filled, the next read goes out under the same tag, and the last
    /// answer completes the set, which is the tile's one arrival. A failed
    /// or unreadable answer leaves its stage pending with a notice; the
    /// sequence continues, so the other sources still arrive. So does an
    /// empty answer: a live read of a key no document was ever published
    /// under answers zero rows, not an error, and the query seam cannot
    /// tell that from a document published empty, so both mean "not yet
    /// published" here and the source waits for the dataset's next
    /// publication, which asks it again.
    pub fn deliver_query(&mut self, outcome: QueryOutcome, cx: &mut Context<Self>) {
        let Fetch::Reading { tag, .. } = &self.fetch else {
            return;
        };
        if outcome.tag != *tag {
            return;
        }
        let Fetch::Reading {
            tag,
            underlying,
            out: (stage, dataset),
            mut queue,
            mut notices,
        } = std::mem::replace(&mut self.fetch, Fetch::Idle)
        else {
            return;
        };
        // The answer's source time, read before the rows are decoded.
        let source_time = outcome
            .snapshot
            .as_ref()
            .ok()
            .and_then(|s| source_time_of(s, &dataset));
        let decoded = outcome.snapshot.and_then(|s| {
            let config = self.shared.config.borrow().clone();
            let schema = config
                .as_ref()
                .map(|c| Arc::clone(&c.schema))
                .ok_or_else(|| "no configuration".to_string())?;
            let ds = schema
                .dataset(&dataset)
                .ok_or_else(|| format!("dataset '{dataset}' is not declared"))?;
            documents_from_snapshot(ds, &s)
        });
        match decoded {
            // Nothing published under the key: the source is still owed.
            // Whatever it held before is gone too, so a run can never read
            // a document the store no longer has.
            Ok(docs) if docs.is_empty() => {
                self.sources.rows.remove(&stage);
                self.sources.times.remove(&stage);
                notices.push(Notice::status(format!(
                    "{dataset} has no document for {underlying}"
                )));
            }
            Ok(docs) => {
                self.sources
                    .rows
                    .insert(stage.clone(), docs.into_iter().map(Arc::new).collect());
                match source_time {
                    Some(at) => {
                        self.sources.times.insert(stage.clone(), (dataset, at));
                    }
                    None => {
                        self.sources.times.remove(&stage);
                    }
                }
                self.sources.pending.remove(&stage);
            }
            Err(e) => notices.push(Notice::danger(format!("{stage}: {e}"))),
        }
        self.refresh_times(cx);
        // The fit view's production curve reads the documents in hand.
        self.touch_fit();
        if let Some(next) = queue.pop_front() {
            match self.ask(&underlying, &next.1, tag, cx) {
                Ok(()) => {
                    self.fetch = Fetch::Reading {
                        tag,
                        underlying,
                        out: next,
                        queue,
                        notices,
                    }
                }
                // A queue refusal is a status notice, as the run's is.
                Err(refusal) => {
                    notices.push(Notice::status(format!(
                        "{}: document request refused: {refusal}",
                        next.0
                    )));
                    self.finish(tag, notices, cx);
                }
            }
        } else {
            self.finish(tag, notices, cx);
        }
        self.rebuild_model(cx);
        cx.notify();
    }

    /// The sequence has ended: hand the set to the barrier. Failed and
    /// empty reads are notices, and their stages stay pending, which is
    /// what keeps the run from going out; the set still arrives, so one
    /// broken read never holds every other tile to the deadline.
    fn finish(&mut self, tag: u64, notices: Vec<Notice>, cx: &mut Context<Self>) {
        self.read_notices = notices;
        let now = self.versions(cx);
        let following = self.is_following(cx);
        let key = self.key();
        let delivered = self.following.deliver::<String>(
            tag,
            Ok(()),
            now,
            differs(following),
            &mut FrameDoor::new(&self.frame, cx),
            key,
        );
        match delivered {
            Delivered::Apply(()) => self.on_sources_complete(cx),
            // Held: the flip's promotion runs it. Stale or superseded: an
            // answer to a question nobody is asking.
            Delivered::Held | Delivered::Stale | Delivered::Superseded | Delivered::Failed(_) => {}
        }
    }

    /// The source set is in (or was promoted): run when the pipeline runs
    /// on input and the tile is on screen. Hidden, the run is owed and
    /// goes out on show; manual, it waits for the verb.
    fn on_sources_complete(&mut self, cx: &mut Context<Self>) {
        let Some(pipeline) = self.pipeline() else {
            return;
        };
        if pipeline.run != RunMode::OnInput {
            self.run_due = false;
            return;
        }
        if !self.visible {
            self.run_due = true;
            return;
        }
        self.submit_run(None, cx);
    }

    /// Submit a run from `from` (every stage when `None`) over every
    /// source's documents, tagged by the tile's run counter. `false`, and
    /// nothing sent, while a source is still owed or there is no pipeline
    /// or underlying; `false` with the queue-full notice on a refusal, the
    /// documents kept so the next change retries.
    pub(crate) fn submit_run(&mut self, from: Option<StageName>, cx: &mut Context<Self>) -> bool {
        let (Some(pipeline), Some(underlying)) = (self.pipeline(), self.loaded_for.clone()) else {
            return false;
        };
        // A run with a source missing would fit whatever the engine makes
        // of the gap; the pipeline waits for every source instead.
        if !self.sources.pending.is_empty() {
            return false;
        }
        let request = self.request(pipeline, underlying, RunAction::Run { from });
        let tag = request.tag;
        let sent = match self.shared.data.calibrate(request) {
            Ok(()) => {
                self.last_run_tag = Some(tag);
                self.run_notice = None;
                true
            }
            Err(_) => {
                self.run_notice = Some(Notice::status(QUEUE_FULL));
                false
            }
        };
        self.run_due = false;
        cx.notify();
        sent
    }

    /// A run's, a publish's or an evaluation's answer. Only the latest
    /// request of its lane is listened for: a `Run` outcome must carry the
    /// tag of the last run submitted, an `Evaluate` the tag of the last
    /// evaluation (`fit::deliver_evaluate`, which paints the draft curve
    /// and touches no result), any other action the tag of the last user
    /// action, so a late run can never be mistaken for a publish answer,
    /// nor another tile's for this one's. The synthetic `request` stage is
    /// a refused or failed request: its reason is a header notice, never a
    /// card. Otherwise the stages delivered replace their results and
    /// every other card stands. A publish's answer then sends its rows on;
    /// rows on any other action are not a publish's and go nowhere. A
    /// seed's answer consumes its draft (`seed_answered`). The seed time
    /// is an annotation on the last outcome, not a result: the next
    /// outcome touching its stage takes it off.
    pub fn deliver_calibration(&mut self, outcome: CalibrationOutcome, cx: &mut Context<Self>) {
        if let RunAction::Evaluate { .. } = outcome.action {
            self.deliver_evaluate(outcome);
            cx.notify();
            return;
        }
        let CalibrationOutcome {
            key,
            tag,
            action,
            stages,
            publish_rows,
            ..
        } = outcome;
        let expected = match &action {
            RunAction::Run { .. } => self.last_run_tag,
            _ => self.last_user_tag,
        };
        if key != self.key() || expected != Some(tag) {
            return;
        }
        let request_failed = match stages.as_slice() {
            [only] if only.name == REQUEST_STAGE => Some(match &only.status {
                StageStatus::Failed(reason) => reason.clone(),
                _ => only.summary.clone(),
            }),
            _ => None,
        };
        let failed = request_failed.is_some();
        match request_failed {
            Some(reason) => self.run_notice = Some(Notice::danger(reason)),
            None => {
                self.run_notice = None;
                if self
                    .seeded_at
                    .as_ref()
                    .is_some_and(|(seeded, _)| stages.iter().any(|s| s.name == *seeded))
                {
                    self.seeded_at = None;
                }
                for stage in stages {
                    self.results.insert(stage.name.clone(), stage);
                }
            }
        }
        match &action {
            // A failed publish has nothing to send; the flight is over
            // either way.
            RunAction::Publish { .. } => {
                self.publish_answered(if failed { None } else { publish_rows }, cx);
            }
            RunAction::Seed { stage, params } => self.seed_answered(stage, params, tag, failed),
            RunAction::Run { .. } | RunAction::Evaluate { .. } => {}
        }
        self.rebuild_model(cx);
        // The fit view reads the filter and the points off the results; a
        // draft waiting for its stage's first fit is evaluated now.
        self.touch_fit();
        self.evaluate_if_due(cx);
        cx.notify();
    }

    /// The seed's answer landed under its tag (its stages already merged,
    /// or the request failed with its notice set): the flight is over.
    /// A request that failed replaced nothing, so the draft stands for
    /// the next try. A seeded stage the engine failed stands as its card
    /// says, under a danger notice, the draft kept too. Otherwise the
    /// filter now holds the seeded values (`params`): the draft goes with
    /// its curve while it still holds them, and stays when it moved since
    /// `y` (the edits after are the trader's, not the filter's). The time
    /// trails the card and the pane until the next outcome touches the
    /// stage. Never written into `results`.
    fn seed_answered(&mut self, stage: &str, params: &[f64], tag: u64, failed: bool) {
        if self.seeding.as_ref().is_none_or(|s| s.tag != tag) {
            return;
        }
        self.seeding = None;
        if failed {
            return;
        }
        if let Some(StageStatus::Failed(reason)) = self.results.get(stage).map(|r| &r.status) {
            self.verb_notice = Some(Notice::danger(reason.clone()));
            return;
        }
        self.drop_draft_at(stage, params);
        self.seeded_at = Some((stage.to_string(), Utc::now()));
    }

    /// The sources whose watch moved since they were last asked.
    fn stale_sources(&self, cx: &App) -> BTreeSet<StageName> {
        let frame = self.frame.read(cx);
        self.sources
            .watches
            .iter()
            .filter(|(stage, w)| {
                frame.versions_for([w]).data != self.sources.asked.get(stage).copied().unwrap_or(0)
            })
            .map(|(stage, _)| stage.clone())
            .collect()
    }

    /// The frame observer. The header follows the underlying; the data
    /// flow follows the counters the documents depend on.
    pub(super) fn on_frame_changed(&mut self, cx: &mut Context<Self>) {
        // The shell's answers to the edits this tile queued, posted on the
        // frame and announced by this notification.
        self.take_edit_notices(cx);
        // A proposed new stage was read by the shell's observer, which runs
        // before this one (registration order) and dispatched the request
        // this notification carried; the proposal is served.
        if self.pending_add.take().is_some() {
            cx.notify();
        }
        if self.underlying_str(cx).map(str::to_string) != self.header.underlying {
            self.refresh(cx);
            cx.notify();
        }
        if self.sync_following(cx) {
            if self.visible {
                self.requery(cx);
            }
            return;
        }
        // Promote before the visibility check, so a tile hidden after
        // staging still lands its answer.
        let now = self.versions(cx);
        let following = self.is_following(cx);
        if let Promotion::Apply(()) = self.following.on_flip(now, differs(following)) {
            self.on_sources_complete(cx);
        }
        if !self.visible {
            return;
        }
        if !self.following.follows_changed(now, differs(following)) {
            let key = self.key();
            self.following
                .self_arrive(&mut FrameDoor::new(&self.frame, cx), key, now);
            return;
        }
        // A counter the documents follow moved. The as-of or the underlying:
        // everything is asked again. A publication alone: only its source.
        // A scope change keeping the underlying with nothing out and no
        // publication: nothing to ask, and the flip is answered at once
        // rather than held behind three reads that answer what is on
        // screen. While a read is out, asking again is the safe course: the
        // old answer would be superseded under the new versions and the
        // flip left waiting.
        let as_of_moved = self.following.acted().is_none_or(|a| a.as_of != now.as_of);
        let underlying_changed = self.loaded_for != self.underlying(cx);
        let settled = !self.following.in_flight()
            && !self.following.is_staged()
            && matches!(self.fetch, Fetch::Idle);
        let stale = self.stale_sources(cx);
        if as_of_moved || underlying_changed || !settled {
            self.requery(cx);
        } else if !stale.is_empty() {
            self.requery_sources(Some(stale), Arrival::Now, cx);
        } else {
            let key = self.key();
            self.following
                .self_arrive(&mut FrameDoor::new(&self.frame, cx), key, now);
        }
    }

    /// Notice a change of followed group, which moves no version when
    /// neither scope was ever written. The old question is forgotten; the
    /// requery that follows clears the documents if the underlying
    /// changed. `true` when it changed.
    fn sync_following(&mut self, cx: &mut Context<Self>) -> bool {
        let following = self.frame.read(cx).following();
        if following == self.last_following {
            return false;
        }
        self.last_following = following;
        self.fetch = Fetch::Idle;
        self.following.reset();
        cx.notify();
        true
    }

    /// Showing asks again when a counter the documents follow moved while
    /// hidden, or the underlying changed, or nothing was ever asked, or a
    /// source stage changed while hidden; else it submits the run that
    /// completed while hidden, if one is owed, and the fit view's
    /// evaluation owed for a draft edited while hidden.
    /// Hiding keeps the reads in flight; their answers land when they come,
    /// and no run or evaluation goes out until the tile is shown. An
    /// arrival made here is deferred: the shell calls this while it draws.
    /// The stale wake-ups are dropped while hidden and armed again on
    /// show; a deadline that passed meanwhile is the clock's to say, which
    /// the show's notify reads (`stale_moved`).
    pub fn set_visible(&mut self, visible: bool, cx: &mut Context<Self>) {
        if self.visible == visible {
            return;
        }
        self.visible = visible;
        self.arm_stale(cx);
        if visible {
            let changed = self.sync_following(cx);
            let now = self.versions(cx);
            let following = self.is_following(cx);
            if changed
                || self.requery_due
                || self.following.follows_changed(now, differs(following))
                || self.loaded_for != self.underlying(cx)
            {
                self.requery_with(Arrival::Deferred, cx);
            } else {
                if self.run_due {
                    self.submit_run(None, cx);
                }
                // Nothing to ask, but a flip may be waiting on this tile.
                let key = self.key();
                self.following
                    .self_arrive(&mut DeferredDoor::new(&self.frame, cx), key, now);
            }
            self.evaluate_if_due(cx);
        }
        cx.notify();
    }

    /// The shell is removing this tile: cancel its reads by key, then
    /// answer any barrier still waiting on it. Runs inside the shell's
    /// occupant reconciliation, so its arrival is deferred: a release
    /// notified during the shell's draw would be dropped, holding every
    /// other tile to the barrier's deadline.
    pub fn closed(&mut self, cx: &mut Context<Self>) {
        let key = self.key();
        self.shared.data.cancel(key);
        self.fetch = Fetch::Idle;
        self.stale_timer.disarm();
        self.following
            .close(&mut DeferredDoor::new(&self.frame, cx), key);
    }
}
