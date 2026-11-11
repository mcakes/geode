//! The shell-hosted calibration tile. It holds the tile's frame handle,
//! the factory's shared config and data handle, answers the shell's door
//! (`crate::content::CalibrationContent`) and paints the tile: the header
//! (the underlying and the pipeline's size, the shared cluster) over a
//! body and a footer the graph, its data flow and its verbs fill in.
//!
//! What paint reads is prepared in `Header` when the tile is built, when
//! the config is pushed and when the followed group changes its
//! underlying, and in the graph model (`core::model`) when the pipeline,
//! the results, the waiting sources or the cursor change, never in render.
//! The data flow (the source reads, the runs and their answers) is `data`,
//! the cursor keys and the filter `keys`, the body and footer `paint`,
//! the run, publish and delete verbs with the y/n bar and the edit queue
//! `verbs`, the edit pickers `picker`, the `.` action menu `menu`, the
//! pointer routes (each a key's twin) `pointer`, the fit view's state
//! machine and draft keys `fit`, and the `:` line's vocabulary
//! `crate::commands`.

use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use geode_core::calibration::{Pipeline, StageKind, StageName, StageResult};
use geode_core::config::{Diagnostic, Severity};
use geode_core::link::Group;
use geode_shell::actions::ActionId;
use geode_shell::diagnostics::Diagnostics;
use geode_shell::frame::FrameRef;
use geode_shell::keymap::KeyContext;
use geode_shell::module::{CloseHandle, StackHandle};
use geode_shell::shell::scale;
use geode_shell::tiling::TileId;
use geode_tile::confirm::{self, Confirm};
use geode_tile::following::FollowingQuery;
use geode_tile::header::{Cluster, HEADER_HEIGHT, HealthWatch, MenuTrigger, Mode, link_chips};
use geode_tile::menu::MenuIds;
use geode_tile::motion;
use geode_tile::notice::{self, Dismissals, Notice};
use geode_tile::stale::StaleTimer;
use gpui::prelude::*;
use gpui::{App, Context, ElementId, Pixels, Point, SharedString, Window, div};
use gpui_component::{ActiveTheme as _, h_flex, v_flex};

use crate::commands::{self, Command};
use crate::content::{ACTIONS, CalibrationConfig, Shared};
use crate::core::fit::Draft;
use crate::core::layout::Move;
use crate::core::menu::OPEN_STAGE;
use crate::core::model::GraphModel;
use data::{Fetch, Sources};
use fit::{FitCache, Restored, View};
use keys::{FilterField, Viewport};
use menu::MenuState;
use paint::{Chrome, Hints};
use picker::PickerState;
use verbs::{Pending, Publishing, Seeding, Uploading, Uploads};

mod data;
mod fit;
mod fitpaint;
mod keys;
mod menu;
mod paint;
mod picker;
mod pointer;
mod verbs;

/// The key context of the add picker's name field, where `tab` is
/// reserved so `Root`'s focus cycling cannot take the keyboard out of it.
pub const PICKER_CONTEXT: &str = "calibration_picker";

/// The kind's spelling in the header, the palette and the picker.
pub const TITLE: &str = "Calibration";

/// The body's text while the config holds no pipeline of the tile's name.
pub const NO_PIPELINE: &str = "no pipeline";

/// The session keys.
/// A graph editor verb reaching the open fit view (the palette).
pub const BACK_TO_GRAPH: &str = "back to the graph first";

/// The graph's editor verbs, by their id's tail: the cursor's walks and
/// jumps, the filter, the layout, a run from the cursor and the edits.
/// The fit view refuses them (`BACK_TO_GRAPH`); a whole-pipeline run, a
/// publish, the menu and the seed are the view's too.
fn is_graph_verb(verb: &str) -> bool {
    matches!(
        verb,
        "connect" | "disconnect" | "add" | "delete" | "relayout" | "filter" | "run_from"
    ) || verb.starts_with("cursor_")
        || verb.starts_with("jump_")
}

const UNDERLYING_KEY: &str = "underlying";
const PIPELINE_KEY: &str = "pipeline";
const CURSOR_KEY: &str = "cursor";

pub struct CalibrationTile {
    id: TileId,
    frame: FrameRef,
    /// The factory's data handle and the config last pushed.
    shared: Rc<Shared>,
    /// The tile's own underlying, read when it follows no group.
    underlying: Option<String>,
    /// The pipeline shown; `None` means the config's first.
    pipeline_name: Option<String>,
    /// The shown pipeline as the config last held it valid, kept so the
    /// graph stays painted while a reload that dropped it (a stage the
    /// reader refused) is being fixed; `graph_pipeline` has the rule.
    last_pipeline: Option<Pipeline>,
    /// Each stage's merged table beside `last_pipeline`: the definition
    /// the results in hand were computed over, which the next config push
    /// is compared with, stage by stage, to find what went stale
    /// (`config_changed`).
    definition: BTreeMap<StageName, toml::Table>,
    cursor: Option<StageName>,
    /// Whether the shell last showed the tile; a hidden tile asks nothing
    /// until it is next shown.
    visible: bool,
    stack: Option<StackHandle>,
    /// The shell's close handle; the header paints its × last.
    close: Option<CloseHandle>,
    /// The header's health half: the source stages' datasets.
    health: HealthWatch,
    /// The config's findings, as header notices.
    notices: Vec<Notice>,
    /// The data flow's notices: a failed or refused read, or the
    /// underlying missing. Replaced on each ask.
    read_notices: Vec<Notice>,
    /// The last run's refusal or request failure, or a seed or publish
    /// forgotten under a config push; cleared by the next run that goes
    /// out or answers.
    run_notice: Option<Notice>,
    /// The last verb's refusal (`verbs::refuse`), replaced by the next
    /// and cleared when a verb goes out.
    verb_notice: Option<Notice>,
    /// The uploads' answers since the last publish went out.
    upload_notices: Vec<Notice>,
    /// The shell's answers to the edits this tile queued (a fork, a
    /// refusal), read off the frame; `escape` dismisses them.
    edit_notices: Vec<Notice>,
    /// The stage each notice that names one is about (a finding or the
    /// reader's refusal at `stages.<name>…`), kept beside the notice so a
    /// press on it lands the cursor there without reading the painted
    /// text; pruned to the notices reported.
    notice_stages: Vec<(Notice, StageName)>,
    /// The armed y/n question: a publish, a seed or a delete.
    confirm: Option<Confirm<Pending>>,
    /// The publish out now, with where its rows go; `None` between.
    publishing: Option<Publishing>,
    /// The seed out now, with its stage and tag; `None` between. A
    /// publish and a seed never share the lane.
    seeding: Option<Seeding>,
    /// The stage whose filter the last seed replaced, and when its answer
    /// landed: the model and the pane trail it. Forgotten by the next
    /// outcome touching the stage, by a flip and by a pipeline switch.
    /// Never written into `results`.
    seeded_at: Option<(StageName, chrono::DateTime<chrono::Utc>)>,
    /// The tag of the last upload sent; every upload takes the next value.
    upload_tag: u64,
    /// The uploads out, by tag.
    uploads: Uploads,
    /// How the last publish's uploads have answered.
    uploading: Uploading,
    /// When the last publish's every document landed: the model trails it
    /// on the publish card. Never written into `results`.
    uploaded_at: Option<chrono::DateTime<chrono::Utc>>,
    /// The `.` action menu while it is up.
    menu: Option<MenuState>,
    /// The menu's element names, formatted once.
    menu_ids: MenuIds,
    /// The edit picker (a list or the name field) while it is up.
    picker: Option<PickerState>,
    /// The connect picker's proposal, `(from, to)`, painted as a dashed
    /// edge; the model is rebuilt when it changes.
    preview_edge: Option<(StageName, StageName)>,
    /// A new stage the add picker named, with its seeded table, held for
    /// the shell to read through `config_object` when it runs the
    /// `config::calibration` the tile requested; cleared on the next frame
    /// change, which is the one that carried the request.
    pending_add: Option<(StageName, toml::Table)>,
    /// The source reads under the flip barrier: one tag per sequence.
    following: FollowingQuery<()>,
    fetch: Fetch,
    /// The followed group as of the last frame notification, so a change
    /// that moves no counter is still noticed.
    last_following: Option<Group>,
    sources: Sources,
    /// The wake-ups at which each source's publication in hand turns
    /// stale (`data::arm_stale`): armed from `Sources::times` and the
    /// shared threshold whenever either changes, dropped while hidden. Its
    /// fire notifies the tile; `stale_moved` then rebuilds the model.
    stale_timer: StaleTimer,
    /// The source stages the model was last built with as stale: what a
    /// notify compares the live verdict against (`stale_moved`), so a
    /// wake-up rebuilds the model once and a notify that moved nothing
    /// rebuilds nothing.
    model_stale: BTreeSet<StageName>,
    /// The underlying the documents and results in hand belong to.
    loaded_for: Option<String>,
    /// Each stage's last result, by name; stages an outcome did not touch
    /// keep theirs.
    results: BTreeMap<StageName, StageResult>,
    /// The tag of the last calibration request of any lane; every request
    /// takes the next value.
    run_tag: u64,
    /// The tag of the last `Run` submitted and of the last user action,
    /// kept apart so a late run is never read as a publish answer.
    last_run_tag: Option<u64>,
    last_user_tag: Option<u64>,
    /// The sources completed while hidden: the run goes out on show.
    run_due: bool,
    /// A source stage changed while hidden: the documents are asked again
    /// on show, as a counter that moved while hidden is.
    requery_due: bool,
    /// The prepared render model; `None` with no pipeline. Shared with
    /// the edge canvas's paint closure, which clones the handle.
    model: Option<Rc<GraphModel>>,
    /// The pipeline the model was built from (live or held), shared with
    /// each card's drop test so a frame clones a handle, not a pipeline.
    model_pipeline: Option<Rc<Pipeline>>,
    /// The cards a live port drag may land on (`core::edits::drop_targets`
    /// over the painted pipeline), computed once when the drag starts and
    /// shared with each card's `can_drop` as a handle, so a frame of the
    /// drag allocates nothing; `None` with no drag live.
    drop_targets: Option<Rc<std::collections::BTreeSet<StageName>>>,
    model_version: u64,
    /// The element names and caption texts paint reads, rebuilt with the
    /// model.
    chrome: Chrome,
    /// The viewport the layout was last placed in: paint's measurement.
    viewport: Viewport,
    /// Where the body was last painted, in window pixels, recorded by the
    /// edge canvas's prepaint without a notify: the pointer routes read it
    /// to place a right-press menu and to find the card under a drag.
    body_origin: Rc<Cell<Option<Point<Pixels>>>>,
    /// The graph's scroll offset, in window pixels; the tile owns it so a
    /// cursor move can bring its card into view.
    scroll: (f32, f32),
    /// The stage filter in force; `None` lights every card.
    filter: Option<String>,
    /// The filter field while `/` has it up: the keys are its.
    filter_field: Option<FilterField>,
    /// The footer's hint rows, resolved against the live keymap.
    hints: Hints,
    /// The `⋯` button's debug selector, formatted once.
    menu_selector: SharedString,
    /// The notices the trader dismissed, each hidden while the config
    /// keeps reporting it; pruned in `refresh`.
    dismissed: Dismissals,
    header: Header,
    /// Which view holds the tile below the header: the graph, or the fit
    /// view over one `kalman_fit` stage (`fit`).
    view: View,
    /// The drafts parked by stage: a draft the fit view left when it moved
    /// to another stage or closed, back when it returns. The open view's
    /// own draft is not here. Dropped with the underlying and the pipeline.
    drafts: BTreeMap<StageName, Draft>,
    /// The underlying every draft, open or parked, was edited or restored
    /// under: a load of another underlying drops them, and the session
    /// saves it beside each so a restore binds them the same way.
    drafts_underlying: Option<String>,
    /// The tag of the last `Evaluate` sent, apart from `last_user_tag`: a
    /// held key sends many and only the newest answer paints, and an
    /// evaluation is never a publish answer.
    evaluate_tag: Option<u64>,
    /// Moves when anything the fit view's chart or pane reads changes;
    /// the cached chart model is rebuilt on the next render after it did.
    fit_version: u64,
    fit_cache: Option<FitCache>,
    /// The series hue palette, rebuilt when the theme's chart colors change.
    fit_palette: Option<fitpaint::FitPalette>,
    /// The session's drafts and open view, each bound to the underlying it
    /// was saved under, parked until the tile's underlying and the live
    /// pipeline are known: a draft is kept only on a tile showing that
    /// underlying, for a fit stage with its knot count.
    restored_drafts: BTreeMap<StageName, Restored<Draft>>,
    restored_fit: Option<Restored<(StageName, bool)>>,
    /// Every action id the dispatch door received, so a test proves a key
    /// reached the tile through the real keymap rather than calling a verb.
    #[cfg(test)]
    pub(crate) dispatch_log: Vec<ActionId>,
}

/// Prepared paint input, with the inputs it was built from.
#[derive(Default)]
struct Header {
    /// The underlying the header names, as of the last build.
    underlying: Option<String>,
    title: SharedString,
    /// `{n} stages · {k} fits`; `None` with no pipeline.
    counts: Option<SharedString>,
    /// The source stages' datasets, sorted and distinct: the health chip's
    /// question.
    datasets: Vec<String>,
    /// The newest source publication time among the documents in hand,
    /// `{dataset} HH:MM` (`data::refresh_times`); `None` with no document.
    /// Its `stale` flag is that source's verdict, set with the model.
    time: Option<geode_tile::header::TimeRun>,
}

/// A config finding as a header notice: an Error is danger, a Warning
/// (a dropped pipeline) warning. The message alone: the layer and file
/// the Display adds belong to the log.
fn notice_of(d: &Diagnostic) -> Notice {
    match d.severity {
        Severity::Error => Notice::danger(d.message.clone()),
        Severity::Warning => Notice::warning(d.message.clone()),
    }
}

impl CalibrationTile {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn new(
        id: TileId,
        restored: Option<&toml::Table>,
        frame: FrameRef,
        shared: Rc<Shared>,
        diagnostics: gpui::Entity<Diagnostics>,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> CalibrationTile {
        let key = |k: &str| {
            restored
                .and_then(|t| t.get(k))
                .and_then(toml::Value::as_str)
                .map(str::to_string)
        };
        // The followed group's underlying is the frame's, and the frame's
        // counters say when the documents must be asked again.
        cx.observe(frame.entity(), |this, _, cx| this.on_frame_changed(cx))
            .detach();
        cx.observe(&diagnostics, |this, _, cx| {
            let datasets: Vec<&str> = this.header.datasets.iter().map(String::as_str).collect();
            if this
                .health
                .refresh(cx, |d| d.health_for_datasets(&datasets))
            {
                cx.notify();
            }
        })
        .detach();
        // The footer and the menu name live chords: re-resolved on a
        // keymap reload, never per frame.
        cx.observe_global::<geode_shell::tips::Chords>(|this, cx| {
            this.hints = Hints::resolve(cx);
            this.rehint_menu(cx);
            cx.notify();
        })
        .detach();
        // A stale wake-up only notifies the tile; the card and header it
        // turned stale are re-prepared here, outside render, once: the
        // rebuild records the set it painted, so its own notify moves
        // nothing.
        cx.observe_self(|this, cx| {
            if this.stale_moved() {
                this.rebuild_model(cx);
                cx.notify();
            }
        })
        .detach();
        let mut tile = CalibrationTile {
            id,
            frame,
            health: HealthWatch::new(diagnostics, id),
            shared,
            underlying: key(UNDERLYING_KEY),
            pipeline_name: key(PIPELINE_KEY),
            last_pipeline: None,
            definition: BTreeMap::new(),
            cursor: key(CURSOR_KEY),
            visible: false,
            stack: None,
            close: None,
            notices: Vec::new(),
            read_notices: Vec::new(),
            run_notice: None,
            verb_notice: None,
            upload_notices: Vec::new(),
            edit_notices: Vec::new(),
            notice_stages: Vec::new(),
            confirm: None,
            publishing: None,
            seeding: None,
            seeded_at: None,
            upload_tag: 0,
            uploads: Uploads::new(),
            uploading: Uploading::default(),
            uploaded_at: None,
            menu: None,
            menu_ids: menu::menu_ids(id.0),
            picker: None,
            preview_edge: None,
            pending_add: None,
            following: FollowingQuery::new(),
            fetch: Fetch::Idle,
            last_following: None,
            sources: Sources::default(),
            stale_timer: StaleTimer::new(),
            model_stale: BTreeSet::new(),
            loaded_for: None,
            results: BTreeMap::new(),
            run_tag: 0,
            last_run_tag: None,
            last_user_tag: None,
            run_due: false,
            requery_due: false,
            model: None,
            model_pipeline: None,
            drop_targets: None,
            model_version: 0,
            chrome: Chrome::default(),
            viewport: Viewport::default(),
            body_origin: Rc::new(Cell::new(None)),
            scroll: (0.0, 0.0),
            filter: None,
            filter_field: None,
            hints: Hints::resolve(cx),
            menu_selector: format!("calibration-menu-button-{}", id.0).into(),
            dismissed: Dismissals::default(),
            header: Header::default(),
            view: View::Graph,
            drafts: BTreeMap::new(),
            drafts_underlying: None,
            evaluate_tag: None,
            fit_version: 0,
            fit_cache: None,
            fit_palette: None,
            restored_drafts: restored.map(fit::read_session_drafts).unwrap_or_default(),
            restored_fit: restored.and_then(fit::read_session_fit),
            #[cfg(test)]
            dispatch_log: Vec::new(),
        };
        tile.last_following = tile.frame.read(cx).following();
        tile.refresh(cx);
        // The config and the underlying may already be there: the
        // session's drafts and view are adopted now, else when they are.
        tile.adopt_restored(cx);
        tile
    }

    /// The pipeline the tile shows in `config`: the named one, else the
    /// first. `None` when the config has neither.
    fn pipeline_in<'a>(&self, config: &'a CalibrationConfig) -> Option<&'a Pipeline> {
        match &self.pipeline_name {
            Some(name) => config.pipelines.pipelines.iter().find(|p| p.name == *name),
            None => config.pipelines.pipelines.first(),
        }
    }

    /// The underlying the tile reads, borrowed: the followed group's
    /// single value, else the tile's own.
    fn underlying_str<'a>(&'a self, cx: &'a App) -> Option<&'a str> {
        let frame = self.frame.read(cx);
        match frame.following() {
            Some(_) => geode_core::link::underlying_of(frame.scope()),
            None => self.underlying.as_deref(),
        }
    }

    /// The pipeline the graph is drawn from: the config's, or when the
    /// config dropped it — the name is absent from `pipelines` and a
    /// finding names one of its stages (`stages.<stage>…`) or the pipeline
    /// itself (`pipelines.<name>…`) — the last valid one, held so the
    /// graph stays on screen under the finding's notice while the document
    /// is fixed. A pipeline absent for any other reason (renamed, never
    /// declared) is no graph. The verbs read the live pipeline alone
    /// (`pipeline`): a dropped pipeline runs, publishes and edits nothing.
    pub(super) fn graph_pipeline(&self) -> Option<Pipeline> {
        if let Some(live) = self.pipeline() {
            return Some(live);
        }
        let held = self.last_pipeline.as_ref()?;
        let config = self.shared.config.borrow();
        let config = config.as_ref()?;
        let names_held = |path: &str| {
            let pipeline = format!("pipelines.{}", held.name);
            path == pipeline
                || path.starts_with(&format!("{pipeline}."))
                || held.stages.iter().any(|s| {
                    let stage = format!("stages.{}", s.name);
                    path == stage || path.starts_with(&format!("{stage}."))
                })
        };
        let dropped = config
            .diagnostics
            .iter()
            .any(|d| d.path.as_deref().is_some_and(names_held));
        dropped.then(|| held.clone())
    }

    /// The configuration object the tile shows: a new stage the add picker
    /// just named, with its seed, while the shell is being asked to open
    /// it; else the cursor's stage, when it is a stage of the live
    /// pipeline, so `config::calibration` opens the dialog at its Edit
    /// screen. A held, dropped pipeline offers none — its stages are not
    /// in the configuration the dialog edits.
    pub(super) fn config_object(&self) -> Option<geode_shell::module::ConfigObject> {
        if let Some((name, seed)) = &self.pending_add {
            return Some(geode_shell::module::ConfigObject {
                doc: geode_core::calibration::CALIBRATION_DOC,
                name: name.clone(),
                seed: Some(seed.clone()),
            });
        }
        let cursor = self.cursor.as_deref()?;
        let pipeline = self.pipeline()?;
        pipeline.stage(cursor)?;
        Some(geode_shell::module::ConfigObject {
            doc: geode_core::calibration::CALIBRATION_DOC,
            name: cursor.to_string(),
            seed: None,
        })
    }

    /// Rebuild what paint reads from the config and the underlying: the
    /// title, the counts, the health question, the notices and the graph
    /// model. Runs when the tile is built, when a config is pushed and
    /// when the followed group's underlying changes, never in render.
    fn refresh(&mut self, cx: &App) {
        self.refresh_chrome(cx);
        self.rebuild_model(cx);
    }

    /// `refresh` short of the model: the header and the notices, and the
    /// held pipeline and its definition when the config holds the shown
    /// pipeline valid. `config_changed` rebuilds the model itself, once,
    /// after it has decided whether to ask the sources again.
    fn refresh_chrome(&mut self, cx: &App) {
        let config = self.shared.config.borrow().clone();
        let underlying = self.underlying_str(cx).map(str::to_string);
        if let Some(live) = config.as_ref().and_then(|c| self.pipeline_in(c)) {
            self.definition = live
                .stages
                .iter()
                .filter_map(|s| {
                    config
                        .as_ref()?
                        .sources
                        .get(&s.name)
                        .map(|t| (s.name.clone(), t.clone()))
                })
                .collect();
            self.last_pipeline = Some(live.clone());
        }
        let graph = self.graph_pipeline();
        let pipeline = graph.as_ref();
        self.header.underlying = underlying;
        self.refresh_title();
        self.header.counts = pipeline.map(|p| {
            let fits = p
                .stages
                .iter()
                .filter(|s| matches!(s.kind, StageKind::KalmanFit { .. }))
                .count();
            format!("{} stages \u{b7} {fits} fits", p.stages.len()).into()
        });
        let mut datasets: Vec<String> = pipeline
            .map(|p| {
                p.stages
                    .iter()
                    .filter_map(|s| match &s.kind {
                        StageKind::Source { dataset, .. } => Some(dataset.clone()),
                        _ => None,
                    })
                    .collect()
            })
            .unwrap_or_default();
        datasets.sort();
        datasets.dedup();
        if datasets != self.header.datasets {
            self.header.datasets = datasets;
            let names: Vec<&str> = self.header.datasets.iter().map(String::as_str).collect();
            self.health.reask(cx, |d| d.health_for_datasets(&names));
        }
        self.notices = config
            .as_ref()
            .map(|c| c.diagnostics.iter().map(notice_of).collect())
            .unwrap_or_default();
        // A finding at `stages.<name>…` is about that stage: a press on
        // its notice lands the cursor there.
        if let Some(config) = config.as_ref() {
            for d in config.diagnostics.iter() {
                self.note_stage(notice_of(d), d.path.as_deref());
            }
        }
        // A dismissal lasts while the finding is reported: one the config
        // stopped reporting shows again when it returns.
        let all = self.all_notices();
        self.dismissed.prune(&all);
        self.prune_stages(&all);
    }

    /// Every notice the header reports, the config's first, then the
    /// reads', the runs', the verbs', the uploads' and the edits': what
    /// paint filters through the dismissals and what `escape` dismisses.
    fn all_notices(&self) -> Vec<Notice> {
        self.notices
            .iter()
            .chain(&self.read_notices)
            .chain(&self.run_notice)
            .chain(&self.verb_notice)
            .chain(&self.upload_notices)
            .chain(&self.edit_notices)
            .cloned()
            .collect()
    }

    /// `insert` while the filter field, the picker's name field, the fit
    /// view's typed value or an armed question holds the keys (the shell
    /// then routes bare keys to the focused element), `menu` while the
    /// action menu or a picker list is up, else `normal`.
    fn mode(&self) -> &'static str {
        if self.filter_field.is_some()
            || self.confirm.is_some()
            || self.picker_field_up()
            || self.fit_typing_up()
        {
            "insert"
        } else if self.menu.is_some() || self.picker_list_up() {
            "menu"
        } else {
            "normal"
        }
    }

    /// No `.counts()`: the tile has no counted motion, and the stage
    /// jumps are `g N` chords, so a bare digit is nothing here. `view`
    /// says which view holds the tile (`graph`, or `fit` while the fit
    /// view has it), so each view's tables resolve only there. With the
    /// menu up, `popup == actions` names it; with a picker list up,
    /// `popup == list`; either way `tilelist` lets the shell's shared
    /// `j`/`k` and arrows step it.
    pub fn key_context(&self) -> KeyContext {
        let view = match self.view {
            View::Graph => "graph",
            View::Fit(_) => "fit",
        };
        let ctx = KeyContext::new(crate::KIND)
            .pair("mode", self.mode())
            .pair("view", view);
        if self.menu.is_some() {
            ctx.pair("popup", "actions").tilelist()
        } else if self.picker_list_up() {
            ctx.pair("popup", "list").tilelist()
        } else {
            ctx
        }
    }

    /// `true` for this module's own registered actions: a bound key is
    /// never the shell's; and, while the menu or a picker list is up, for
    /// the shell's shared list steps. The shell's shared `motion::*` steps
    /// are taken as the cursor keys (the parameter keys in the fit view),
    /// so the palette's motions move the cursor too. The shell's
    /// `config::calibration`, offered to the focused tile before the
    /// dialog opens, is taken when the graph's cursor is on a `kalman_fit`
    /// of the live pipeline: the fit view opens instead of the dialog;
    /// over any other stage, or in the fit view, it is the shell's and
    /// opens the dialog as before. Anything else falls through to the
    /// shell. A verb other than the menu's own closes the menu first, one
    /// other than the picker's own closes the picker, and any verb but
    /// `cancel` reaching the tile past an armed question (the palette)
    /// answers it no.
    pub fn dispatch(
        &mut self,
        action: &ActionId,
        count: Option<u32>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if action.0 == OPEN_STAGE {
            if !self.cursor_opens_fit() {
                return false;
            }
            #[cfg(test)]
            self.dispatch_log.push(action.clone());
            return self.open_fit_at_cursor(window, cx);
        }
        let list_up = self.menu.is_some() || self.picker_list_up();
        let verb = match action.0.as_str() {
            motion::MENU_DOWN if list_up => "list_down",
            motion::MENU_UP if list_up => "list_up",
            id if ACTIONS.iter().any(|(a, _)| *a == id) => &id["calibration::".len()..],
            _ => {
                let Some(m) = motion::parse(action, count) else {
                    return false;
                };
                let step = match m {
                    motion::Motion::Cols(n) if n < 0 => Move::Left,
                    motion::Motion::Cols(_) => Move::Right,
                    motion::Motion::Rows { by, .. } if by < 0 => Move::Up,
                    motion::Motion::Rows { .. } => Move::Down,
                    _ => return false,
                };
                confirm::cancel(self, window, cx);
                self.close_menu(cx);
                self.close_picker(window, cx);
                if !self.fit_motion(step, cx) {
                    self.move_cursor(step, cx);
                }
                return true;
            }
        };
        #[cfg(test)]
        self.dispatch_log.push(action.clone());
        // The graph's editor verbs reach the fit view only by the palette
        // (the view's keys are its own): each acts on the graph, whose
        // picker and cursor the view does not paint, so it is refused
        // rather than left working out of sight.
        if self.fit_view().is_some() && is_graph_verb(verb) {
            self.verb_notice = Some(Notice::status(BACK_TO_GRAPH));
            cx.notify();
            return true;
        }
        if !matches!(
            verb,
            "menu" | "menu_pick" | "cancel" | "list_down" | "list_up"
        ) {
            self.close_menu(cx);
        }
        if !matches!(
            verb,
            "commit" | "menu_pick" | "cancel" | "list_down" | "list_up"
        ) {
            self.close_picker(window, cx);
        }
        if verb != "cancel" {
            confirm::cancel(self, window, cx);
        }
        if self.fit_verb(verb, window, cx) {
            return true;
        }
        match verb {
            "cursor_left" => self.move_cursor(Move::Left, cx),
            "cursor_right" => self.move_cursor(Move::Right, cx),
            "cursor_up" => self.move_cursor(Move::Up, cx),
            "cursor_down" => self.move_cursor(Move::Down, cx),
            "filter" => self.open_filter(window, cx),
            // `enter`: the picker's pick while one is up, the fit view's
            // typed value while that is, else the filter's keep.
            "commit" | "menu_pick" if self.picker.is_some() => self.commit_picker(window, cx),
            "commit" if self.fit_typing_up() => {
                self.commit_typing(window, cx);
            }
            "commit" => self.commit_filter(window, cx),
            "relayout" => self.relayout(cx),
            "run_from" => self.run_from_cursor(cx),
            "run_all" => {
                if let Err(reason) = self.run_verb(None, cx) {
                    self.refuse(reason, cx);
                }
            }
            "publish" => {
                if let Err(reason) = self.publish_verb(window, cx) {
                    self.refuse(reason, cx);
                }
            }
            "connect" => {
                if let Err(reason) = self.open_connect(window, cx) {
                    self.refuse(reason, cx);
                }
            }
            "disconnect" => {
                if let Err(reason) = self.open_disconnect(window, cx) {
                    self.refuse(reason, cx);
                }
            }
            "add" => {
                if let Err(reason) = self.open_add(window, cx) {
                    self.refuse(reason, cx);
                }
            }
            "delete" => {
                if let Err(reason) = self.delete_verb(window, cx) {
                    self.refuse(reason, cx);
                }
            }
            "menu" => self.toggle_menu(window, cx),
            "menu_pick" => self.pick_highlighted(window, cx),
            "list_down" => {
                if !self.step_picker(1, cx) {
                    self.step_menu(1, cx);
                }
            }
            "list_up" => {
                if !self.step_picker(-1, cx) {
                    self.step_menu(-1, cx);
                }
            }
            // `escape` peels: an armed question, the picker, the fit
            // view's typed value, the filter field, the menu; last in
            // line, with nothing else to cancel, it dismisses the header's
            // notices, and is handled only when it did.
            "cancel" => {
                // A live port drag is the topmost thing to dismiss: it
                // ends, its preview with it, and the press stops there.
                if self.cancel_drag(window, cx) {
                    return true;
                }
                if confirm::cancel(self, window, cx) {
                    return true;
                }
                if self.close_picker(window, cx) {
                    return true;
                }
                if self.cancel_typing(window, cx) {
                    return true;
                }
                if self.cancel_filter(window, cx) {
                    return true;
                }
                if self.close_menu(cx) {
                    return true;
                }
                if !self.dismissed.dismiss_all(&self.all_notices()) {
                    return false;
                }
                cx.notify();
            }
            jump if jump.starts_with("jump_") => {
                if let Ok(n) = jump["jump_".len()..].parse::<usize>() {
                    self.jump(n, cx);
                }
            }
            _ => {}
        }
        true
    }

    /// The `:` line (`crate::commands`): `run [stage]`, `publish`,
    /// `pipeline <name>`, `layout`, `fit <stage>` and `graph`. A refusal
    /// is the line's answer.
    pub fn command(
        &mut self,
        line: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        match commands::parse(line)? {
            Command::Layout => {
                self.relayout(cx);
                Ok(())
            }
            Command::Run(from) => self.run_verb(from, cx),
            Command::Publish => self.publish_verb(window, cx),
            Command::Pipeline(name) => self.switch_pipeline(name, cx),
            Command::Fit(stage) => self.open_fit(&stage, window, cx),
            Command::Graph => {
                self.leave_fit(window, cx);
                Ok(())
            }
        }
    }

    /// The verbs, then the shown pipeline's stages after `run`, the
    /// document's pipelines after `pipeline` and the pipeline's fit stages
    /// after `fit`.
    pub fn completions(&self, line: &str, cursor: usize) -> Vec<String> {
        let config = self.shared.config.borrow();
        let pipelines: Vec<String> = config
            .as_ref()
            .map(|c| {
                c.pipelines
                    .pipelines
                    .iter()
                    .map(|p| p.name.clone())
                    .collect()
            })
            .unwrap_or_default();
        let pipeline = config.as_ref().and_then(|c| self.pipeline_in(c));
        let stages: Vec<String> = pipeline
            .map(|p| p.stages.iter().map(|s| s.name.clone()).collect())
            .unwrap_or_default();
        let fits = pipeline
            .map(crate::core::fit::fit_stages)
            .unwrap_or_default();
        commands::completions(line, cursor, &stages, &pipelines, &fits)
    }

    pub fn set_stack(&mut self, stack: Option<StackHandle>, cx: &mut Context<Self>) {
        self.stack = stack;
        cx.notify();
    }

    pub fn set_close(&mut self, close: CloseHandle, cx: &mut Context<Self>) {
        self.close = Some(close);
        cx.notify();
    }

    /// `Calibration · {underlying}` (`› {stage}` while the fit view is
    /// open), or `Calibration` with none.
    pub fn title(&self) -> SharedString {
        self.header.title.clone()
    }

    /// `{ underlying, pipeline, cursor }`, each while set, then every
    /// draft under `drafts.<stage>` as `{ params, underlying }` and, while
    /// the fit view is open, `fit = { stage, residuals, underlying }`, the
    /// underlying being the one the draft was made under. The pipeline is the one
    /// shown: a record saved without one restores to the first pipeline
    /// of the config as it is then, so once the tile knows which that is
    /// it saves the name.
    pub fn serialize(&self) -> toml::Table {
        let mut t = toml::Table::new();
        let pipeline = self.pipeline_name.clone().or_else(|| {
            let config = self.shared.config.borrow();
            config
                .as_ref()
                .and_then(|c| self.pipeline_in(c))
                .map(|p| p.name.clone())
        });
        for (key, value) in [
            (UNDERLYING_KEY, &self.underlying),
            (PIPELINE_KEY, &pipeline),
            (CURSOR_KEY, &self.cursor),
        ] {
            if let Some(v) = value {
                t.insert(key.into(), toml::Value::String(v.clone()));
            }
        }
        if let Some(drafts) = self.session_drafts() {
            t.insert(fit::DRAFTS_KEY.into(), toml::Value::Table(drafts));
        }
        if let Some(fit) = self.session_fit() {
            t.insert(fit::FIT_KEY.into(), toml::Value::Table(fit));
        }
        t
    }

    /// The header's `{n} stages · {k} fits`, `None` with no pipeline.
    #[cfg(test)]
    pub(crate) fn header_counts(&self) -> Option<SharedString> {
        self.header.counts.clone()
    }

    /// The header's source time run, as painted: `{dataset} HH:MM`.
    #[cfg(test)]
    pub(crate) fn header_time(&self) -> Option<String> {
        self.header.time.as_ref().map(|t| t.text().to_string())
    }

    /// Whether the header's source time run reads stale.
    #[cfg(test)]
    pub(crate) fn header_time_stale(&self) -> Option<bool> {
        self.header.time.as_ref().map(|t| t.stale)
    }

    /// The body placeholder's text, `None` while a pipeline is shown.
    #[cfg(test)]
    pub(crate) fn body_text(&self) -> Option<&'static str> {
        self.header.counts.is_none().then_some(NO_PIPELINE)
    }

    /// The header notices that show, in order.
    #[cfg(test)]
    pub(crate) fn notice_texts(&self) -> Vec<String> {
        self.dismissed
            .visible(self.all_notices())
            .iter()
            .map(|n| n.text().to_string())
            .collect()
    }

    /// The prepared render model, `None` with no pipeline.
    #[cfg(test)]
    pub(crate) fn model(&self) -> Option<&GraphModel> {
        self.model.as_deref()
    }

    #[cfg(test)]
    pub(crate) fn cursor(&self) -> Option<&str> {
        self.cursor.as_deref()
    }

    /// The stage filter in force.
    #[cfg(test)]
    pub(crate) fn filter(&self) -> Option<&str> {
        self.filter.as_deref()
    }

    #[cfg(test)]
    pub(crate) fn scroll(&self) -> (f32, f32) {
        self.scroll
    }

    /// `(width, height, rem)` the layout was last placed in.
    #[cfg(test)]
    pub(crate) fn viewport(&self) -> (f32, f32, f32) {
        (self.viewport.width, self.viewport.height, self.viewport.rem)
    }

    /// The stages holding a result, by name.
    #[cfg(test)]
    pub(crate) fn result_names(&self) -> Vec<String> {
        self.results.keys().cloned().collect()
    }
}

impl Render for CalibrationTile {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let id = self.id.0;
        let tile = cx.entity();
        let links = link_chips(&self.frame, cx);
        let theme = cx.theme();
        let muted = theme.muted_foreground;
        let left = h_flex()
            .items_center()
            .gap_2()
            .min_w_0()
            .overflow_hidden()
            .child(
                div()
                    .flex_none()
                    .text_color(theme.foreground)
                    .debug_selector(move || format!("calibration-title-{id}"))
                    .child(self.header.title.clone()),
            )
            .when_some(self.header.counts.clone(), |el, counts| {
                el.child(
                    div()
                        .flex_none()
                        .text_color(muted)
                        .debug_selector(move || format!("calibration-counts-{id}"))
                        .child(counts),
                )
            });
        let mut cluster = Cluster::new(self.id);
        cluster.mode = Mode::from_key_mode(self.mode());
        cluster.notices = self.dismissed.visible(self.all_notices());
        // A press on a notice dismisses it and, when it names a stage of
        // the painted graph, lands the cursor there (`pointer`).
        cluster.on_dismiss = Some(notice::on_dismiss_with(
            &tile,
            |t: &mut CalibrationTile, notice, cx| t.notice_pressed(notice, cx),
        ));
        cluster.links = links;
        cluster.times = self.header.time.iter().cloned().collect();
        cluster.health = self.health.chip();
        cluster.close = self.close.clone();
        cluster.menu = Some(MenuTrigger {
            id: ElementId::NamedInteger(SharedString::new_static("calibration-menu-button"), id),
            selector: self.menu_selector.clone(),
            tip_selector: SharedString::new_static("tip-calibration-menu"),
            action: "calibration::menu",
            open: self.menu.is_some(),
            on_press: {
                let tile = tile.clone();
                Rc::new(move |window, cx| {
                    tile.update(cx, |t, cx| t.toggle_menu(window, cx));
                })
            },
        });
        let header = geode_tile::header::frame(
            self.stack.as_ref().and_then(|s| s.marker(theme, self.id)),
            left,
            cluster,
            theme,
        )
        .debug_selector(move || format!("calibration-header-{id}"));
        // The menu hangs from the header's right edge (one a right press
        // opened hangs from the pointer, painted in the body instead); the
        // question asks on its own bar under the header, whole at any tile
        // width.
        let menu = self.render_menu(&tile, cx);
        let question = self
            .confirm
            .as_ref()
            .map(|c| confirm::bar(c, &tile, move || format!("calibration-confirm-{id}"), theme));
        let body = match (&self.view, &self.model) {
            (View::Fit(_), _) => self.render_fit(&tile, theme, window, cx),
            (View::Graph, Some(model)) => self.render_graph(&tile, model, theme, window, cx),
            (View::Graph, None) => v_flex()
                .flex_1()
                .min_h_0()
                .items_center()
                .justify_center()
                .text_color(muted)
                .child(
                    div()
                        .debug_selector(move || format!("calibration-empty-{id}"))
                        .child(NO_PIPELINE),
                ),
        };
        let footer = self.render_footer(self.model.as_deref(), theme);
        let root = v_flex()
            .size_full()
            .bg(theme.background)
            .text_color(theme.foreground)
            .debug_selector(move || format!("calibration-{id}"))
            .child(
                div()
                    .relative()
                    .w_full()
                    .flex_none()
                    .child(header)
                    .when_some(menu, |el, m| {
                        el.child(
                            div()
                                .absolute()
                                .right_0()
                                .top(scale::design(HEADER_HEIGHT))
                                .child(m),
                        )
                    }),
            )
            .children(question)
            .child(body)
            .child(footer);
        // A pointer press anywhere on the tile answers an armed question no.
        confirm::cancel_on_press(root, self.confirm.is_some(), &tile)
    }
}

#[cfg(test)]
mod tests;
