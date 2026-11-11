//! Shell integration: [`CalibrationFactory`] builds tiles over the app's
//! data handle and holds the configuration the app pushes, and
//! [`CalibrationContent`] is each tile's door for keys, commands and
//! deliveries.

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use geode_core::calibration::{Pipelines, StageName};
use geode_core::config::{Diagnostic, Layer, LayerDoc, MergedDoc};
use geode_core::context::DimensionContext;
use geode_core::schema::SchemaSpec;
use geode_data::DataHandle;
use geode_shell::actions::{ActionDef, ActionId, ActionRegistry};
use geode_shell::diagnostics::Diagnostics;
use geode_shell::frame::FrameRef;
use geode_shell::keymap::KeyContext;
use geode_shell::module::{
    CloseHandle, ConfigObject, Delivery, FindEvent, ModuleFactory, StackHandle, TileContent,
    TileOccupant,
};
use geode_shell::tiling::TileId;
use gpui::prelude::*;
use gpui::{App, Entity, SharedString, WeakEntity, Window};

use crate::KIND;
use crate::tile::{CalibrationTile, TITLE};

/// Registered actions and their palette titles. Every one but `fit_open`
/// is bound in [`DEFAULT_KEYMAP`] (`enter` on a fit stage reaches the view
/// through the shell's `config::calibration`, offered to the tile first);
/// the palette lists them all.
pub const ACTIONS: &[(&str, &str)] = &[
    ("calibration::cursor_left", "Cursor to an input"),
    ("calibration::cursor_right", "Cursor to a consumer"),
    ("calibration::cursor_up", "Cursor up"),
    ("calibration::cursor_down", "Cursor down"),
    ("calibration::jump_1", "Cursor to stage 1"),
    ("calibration::jump_2", "Cursor to stage 2"),
    ("calibration::jump_3", "Cursor to stage 3"),
    ("calibration::jump_4", "Cursor to stage 4"),
    ("calibration::jump_5", "Cursor to stage 5"),
    ("calibration::jump_6", "Cursor to stage 6"),
    ("calibration::jump_7", "Cursor to stage 7"),
    ("calibration::jump_8", "Cursor to stage 8"),
    ("calibration::jump_9", "Cursor to stage 9"),
    ("calibration::filter", "Filter stages"),
    ("calibration::commit", "Confirm"),
    ("calibration::cancel", "Cancel"),
    ("calibration::relayout", "Relayout graph"),
    ("calibration::run_from", "Run from here"),
    ("calibration::run_all", "Run pipeline"),
    ("calibration::publish", "Publish"),
    ("calibration::menu", "Actions menu"),
    ("calibration::menu_pick", "Pick menu row"),
    // The picker lists' row steps: the arrows in a field, beside the
    // shared `j`/`k` steps a fieldless list takes under `tilelist`.
    ("calibration::list_down", "Next row"),
    ("calibration::list_up", "Previous row"),
    ("calibration::connect", "Connect an input"),
    ("calibration::disconnect", "Disconnect an input"),
    ("calibration::add", "Add a stage"),
    ("calibration::delete", "Delete stage"),
    // The fit view: a `kalman_fit` stage's chart, its parameters and its
    // draft, taking the tile over from the graph.
    ("calibration::fit_open", "Open fit view"),
    ("calibration::fit_close", "Back to graph"),
    ("calibration::fit_next", "Next fit stage"),
    ("calibration::fit_prev", "Previous fit stage"),
    ("calibration::param_down", "Next parameter"),
    ("calibration::param_up", "Previous parameter"),
    ("calibration::param_step_up", "Step parameter up"),
    ("calibration::param_step_down", "Step parameter down"),
    ("calibration::param_step_up_10", "Step parameter up ten"),
    ("calibration::param_step_down_10", "Step parameter down ten"),
    ("calibration::param_type", "Type a value"),
    ("calibration::draft_undo", "Undo draft edit"),
    ("calibration::draft_revert", "Revert draft"),
    ("calibration::seed", "Seed the filter"),
    ("calibration::residuals", "Toggle residual pane"),
    ("calibration::fit_pane", "Switch chart and pane"),
];

/// Bindings scoped to the factory's `calibration` context. Fragment
/// validation requires each predicate to be a conjunction beginning with
/// that context. Within the tile these bindings take precedence over
/// workspace bindings, so `/` filters stages here rather than opening the
/// shell's find. The graph's normal and insert tables say `view ==
/// graph` and the fit view's `view == fit`, so the two views' tables are
/// disjoint: a key bound in one never resolves in the other. The menu
/// tables say neither, since the menu opens in both views.
///
/// The stage jumps are `g 1` … `g 9`, spelled as the vol board spells its
/// tab chords, so the same prefix reaches a numbered thing in every tile;
/// `g` alone is unbound so the chords stay reachable. The tile's key
/// context opts into no counts (`CalibrationTile::key_context`), so a
/// bare digit is nothing here.
pub const DEFAULT_KEYMAP: &str = r#"
[[bindings]]
context = "calibration && view == graph && mode == normal"
[bindings.keys]
# The cursor walks the graph's edges: left to an input, right to a
# consumer, up and down between the stages of one depth.
"h" = "calibration::cursor_left"
"left" = "calibration::cursor_left"
"l" = "calibration::cursor_right"
"right" = "calibration::cursor_right"
"k" = "calibration::cursor_up"
"up" = "calibration::cursor_up"
"j" = "calibration::cursor_down"
"down" = "calibration::cursor_down"
"g 1" = "calibration::jump_1"
"g 2" = "calibration::jump_2"
"g 3" = "calibration::jump_3"
"g 4" = "calibration::jump_4"
"g 5" = "calibration::jump_5"
"g 6" = "calibration::jump_6"
"g 7" = "calibration::jump_7"
"g 8" = "calibration::jump_8"
"g 9" = "calibration::jump_9"
"/" = "calibration::filter"
"shift+l" = "calibration::relayout"
"r" = "calibration::run_from"
"shift+r" = "calibration::run_all"
"p" = "calibration::publish"
"c" = "calibration::connect"
"x" = "calibration::disconnect"
"a" = "calibration::add"
"d" = "calibration::delete"
"." = "calibration::menu"
# The shell's own action, offered to the focused tile first: over a
# `kalman_fit` the tile takes it and opens the fit view; over any other
# stage `config_object` names the cursor's stage, so the dialog opens at
# that stage's Edit screen (the `⋯` menu's `Open stage` asks the same).
"enter" = "config::calibration"
# Last in line: with nothing else to cancel, `escape` dismisses the
# header's warning and danger notices.
"escape" = "calibration::cancel"

# The filter and the add picker's name field: a field, so only these keys
# are claimed and every other bare key types.
[[bindings]]
context = "calibration && view == graph && mode == insert"
[bindings.keys]
"enter" = "calibration::commit"
"escape" = "calibration::cancel"
"down" = "calibration::list_down"
"up" = "calibration::list_up"

# The action menu: a fieldless list. The tile publishes `tilelist` while
# it is up, so the shell's shared `j`/`k` and arrows step its rows. `.`
# is its own toggle, as `⋯` is.
[[bindings]]
context = "calibration && mode == menu && popup == actions"
[bindings.keys]
"enter" = "calibration::menu_pick"
"escape" = "calibration::cancel"
"." = "calibration::menu"

# A fieldless chooser (a stage to connect or disconnect, a kind to add):
# the shared steps move it, `enter` applies and `escape` discards.
[[bindings]]
context = "calibration && mode == menu && popup == list"
[bindings.keys]
"enter" = "calibration::commit"
"escape" = "calibration::cancel"

# The fit view: the tile's context says `view == fit` only while it is
# up, so these never resolve on the graph. `j`/`k` walk the parameters,
# `h`/`l` step the one under the cursor (shift steps ten), `[`/`]` move
# between the pipeline's fit stages, and `escape` is the way back.
[[bindings]]
context = "calibration && view == fit && mode == normal"
[bindings.keys]
"escape" = "calibration::fit_close"
"]" = "calibration::fit_next"
"[" = "calibration::fit_prev"
"j" = "calibration::param_down"
"down" = "calibration::param_down"
"k" = "calibration::param_up"
"up" = "calibration::param_up"
"l" = "calibration::param_step_up"
"right" = "calibration::param_step_up"
"h" = "calibration::param_step_down"
"left" = "calibration::param_step_down"
"shift+l" = "calibration::param_step_up_10"
"shift+h" = "calibration::param_step_down_10"
"i" = "calibration::param_type"
# The row's natural edit, as `enter` is the graph card's: typing on the
# cursor's parameter.
"enter" = "calibration::param_type"
"u" = "calibration::draft_undo"
"shift+r" = "calibration::draft_revert"
"p" = "calibration::publish"
"s" = "calibration::seed"
"v" = "calibration::residuals"
"tab" = "calibration::fit_pane"
"." = "calibration::menu"

# A typed value in the fit view: a field, so only these keys are claimed.
[[bindings]]
context = "calibration && view == fit && mode == insert"
[bindings.keys]
"enter" = "calibration::commit"
"escape" = "calibration::cancel"
"#;

/// The source-card stale threshold a factory holds until the app pushes
/// `[blotter] stale_after` (`set_stale_after`): the blotter's own default,
/// since the threshold is the one shared by every feed-reading tile. This
/// crate does not depend on the blotter's; the app's bridge test
/// (`the_calibration_factory_receives_stale_after`) holds the two equal.
pub const DEFAULT_STALE_AFTER: Duration = Duration::from_secs(15 * 60);

/// What the tile reads out of the configuration, pushed whole by the app on
/// startup and on every reload so a tile never reads a half-updated one.
#[derive(Clone)]
pub struct CalibrationConfig {
    /// The pipelines `from_doc` accepted and `check_against` kept.
    pub pipelines: Arc<Pipelines>,
    /// The schema the service serves: decodes the source documents and
    /// names the datasets a source stage reads.
    pub schema: Arc<SchemaSpec>,
    /// Target name → the documents it accepts, in `egress.toml` order, as
    /// the market-data factories hold it.
    pub egress: Arc<Vec<(String, Vec<String>)>>,
    /// Every `from_doc` and `check_against` finding, for the header
    /// notice: a dropped pipeline is said in the tile, not only in the log.
    pub diagnostics: Arc<Vec<Diagnostic>>,
    /// Every stage's table as the merged document holds it, by name, read
    /// or refused: a graph edit rewrites a stage whole (`ConfigEdit` is
    /// whole-object), so the tile needs the table it starts from without
    /// reading the configuration itself.
    pub sources: Arc<BTreeMap<StageName, toml::Table>>,
    /// The merged document's `pipelines` table, passed through so the tile
    /// can read a proposed document before it writes it
    /// (`core::edits::would_read`).
    pub pipelines_table: Arc<toml::Table>,
    /// For each stage a layer below the user's defines, that layer (the
    /// winning one of them: desk over builtin). A whole-object `None`
    /// removes the user layer's copy and nothing below it, so the tile
    /// refuses to delete such a stage rather than strip its readers and
    /// leave it in force.
    pub inherited: Arc<BTreeMap<StageName, Layer>>,
}

/// The `stages` table of a merged calibration document as stage tables by
/// name: what [`CalibrationConfig::sources`] carries. An entry that is not
/// a table is no stage (the reader reports it) and is left out.
pub fn stage_tables(doc: &MergedDoc) -> BTreeMap<StageName, toml::Table> {
    doc.value
        .get("stages")
        .and_then(toml::Value::as_table)
        .map(|stages| {
            stages
                .iter()
                .filter_map(|(name, v)| v.as_table().map(|t| (name.clone(), t.clone())))
                .collect()
        })
        .unwrap_or_default()
}

/// The merged document's `pipelines` table, empty when absent: what
/// [`CalibrationConfig::pipelines_table`] carries.
pub fn pipelines_table(doc: &MergedDoc) -> toml::Table {
    doc.value
        .get("pipelines")
        .and_then(toml::Value::as_table)
        .cloned()
        .unwrap_or_default()
}

/// The stages the non-user layers of a calibration document define, each
/// with the winning such layer (`layers` in merge order, builtin first):
/// what [`CalibrationConfig::inherited`] carries.
pub fn inherited_stages(layers: &[LayerDoc]) -> BTreeMap<StageName, Layer> {
    let mut out = BTreeMap::new();
    for doc in layers.iter().filter(|d| d.layer != Layer::User) {
        if let Some(stages) = doc.table.get("stages").and_then(toml::Value::as_table) {
            for name in stages.keys() {
                out.insert(name.clone(), doc.layer);
            }
        }
    }
    out
}

/// What every tile of the factory shares: the data handle, the config last
/// pushed, the stale threshold and the live tiles both are pushed to.
pub(crate) struct Shared {
    /// The tile's door to the data tier: document reads, runs and
    /// publishes go through it.
    pub(crate) data: DataHandle,
    pub(crate) config: RefCell<Option<CalibrationConfig>>,
    /// How old a source publication may be before its card's time and the
    /// header's time paint stale: `[blotter] stale_after`, pushed by the
    /// app at startup and on every reload (`set_stale_after`).
    pub(crate) stale_after: Cell<Duration>,
    tiles: RefCell<Vec<WeakEntity<CalibrationTile>>>,
}

pub struct CalibrationContent {
    tile: Entity<CalibrationTile>,
}

impl TileContent for CalibrationContent {
    fn key_context(&self, cx: &App) -> KeyContext {
        self.tile.read(cx).key_context()
    }

    fn dispatch(
        &self,
        action: &ActionId,
        count: Option<u32>,
        window: &mut Window,
        cx: &mut App,
    ) -> bool {
        self.tile
            .update(cx, |t, cx| t.dispatch(action, count, window, cx))
    }

    fn command(&self, line: &str, window: &mut Window, cx: &mut App) -> Result<(), String> {
        self.tile.update(cx, |t, cx| t.command(line, window, cx))
    }

    fn completions(&self, line: &str, cursor: usize, cx: &App) -> Vec<String> {
        self.tile.read(cx).completions(line, cursor)
    }

    /// The tile has no rows to search; `/` is its own stage filter.
    fn find(&self, _event: FindEvent, _window: &mut Window, _cx: &mut App) {}

    fn holds_focus(&self, window: &Window, cx: &App) -> bool {
        self.tile.read(cx).holds_focus(window, cx)
    }

    fn deliver(&self, delivery: Delivery, window: &mut Window, cx: &mut App) {
        let _ = window;
        match delivery {
            // The source documents' snapshots, a run's answer and a
            // publish's echo.
            Delivery::Query(outcome) => self.tile.update(cx, |t, cx| t.deliver_query(outcome, cx)),
            Delivery::Calibration(outcome) => self
                .tile
                .update(cx, |t, cx| t.deliver_calibration(outcome, cx)),
            Delivery::Upload(outcome) => {
                self.tile.update(cx, |t, cx| t.deliver_upload(outcome, cx))
            }
            // This tile prices nothing, asks no series, no vol and no
            // board, so none of these is ever addressed to it; one that
            // were would answer nothing it asked.
            Delivery::Price(_) => {}
            Delivery::VolSlices(_) => {}
            Delivery::Series(_) => {}
            Delivery::SeriesFetched { .. } => {}
            Delivery::VolBoard(_) => {}
            Delivery::HistoryKeys(_) => {}
            // This tile asks for no distinct values and reads no files.
            Delivery::Distinct(_) => {}
            Delivery::TextFile(_) => {}
        }
    }

    fn set_visible(&self, visible: bool, cx: &mut App) {
        self.tile.update(cx, |t, cx| t.set_visible(visible, cx))
    }

    /// The tile is being removed: its reads are cancelled and any flip
    /// waiting on it answered.
    fn closed(&self, cx: &mut App) {
        self.tile.update(cx, |t, cx| t.closed(cx))
    }

    fn set_stack(&self, stack: Option<StackHandle>, cx: &mut App) {
        self.tile.update(cx, |t, cx| t.set_stack(stack, cx))
    }

    fn set_close(&self, close: CloseHandle, cx: &mut App) {
        self.tile.update(cx, |t, cx| t.set_close(close, cx))
    }

    fn title(&self, cx: &App) -> SharedString {
        self.tile.read(cx).title()
    }

    fn serialize(&self, cx: &App) -> toml::Table {
        self.tile.read(cx).serialize()
    }

    /// A calibration tile reads its underlying from the group it follows,
    /// so following changes what it shows. The answer is the kind's
    /// capability, not whether an underlying is set: the shell asks right
    /// after create and drops a restored membership on `false`.
    fn follows(&self) -> bool {
        true
    }

    /// The cursor's stage, when it is a stage of a pipeline the config
    /// holds, so `config::calibration` opens the dialog at its Edit screen.
    fn config_object(&self, cx: &App) -> Option<ConfigObject> {
        self.tile.read(cx).config_object()
    }
}

/// Creates calibration tiles sharing the app's data handle and the config
/// the app pushes.
pub struct CalibrationFactory {
    shared: Rc<Shared>,
}

impl CalibrationFactory {
    pub fn new(data: DataHandle) -> CalibrationFactory {
        CalibrationFactory {
            shared: Rc::new(Shared {
                data,
                config: RefCell::new(None),
                stale_after: Cell::new(DEFAULT_STALE_AFTER),
                tiles: RefCell::new(Vec::new()),
            }),
        }
    }

    /// The config last pushed; `None` before the first push.
    pub fn config(&self) -> Option<CalibrationConfig> {
        self.shared.config.borrow().clone()
    }

    /// Store `config` and tell every live tile. A tile closed since its
    /// last push is pruned here. No borrow is held across a tile's update:
    /// the tile reads the config just stored.
    pub fn set_config(&self, config: CalibrationConfig, cx: &mut App) {
        *self.shared.config.borrow_mut() = Some(config);
        for tile in self.live_tiles() {
            tile.update(cx, |t, cx| t.config_changed(cx));
        }
    }

    /// The stale threshold every tile of this factory reads.
    pub fn stale_after(&self) -> Duration {
        self.shared.stale_after.get()
    }

    /// Store the stale threshold (`[blotter] stale_after`) and, when it
    /// changed, tell every live tile, which re-arms its wake-ups at the new
    /// deadlines and re-reads its source times against it; nothing is
    /// pushed for an unchanged value.
    pub fn set_stale_after(&self, after: Duration, cx: &mut App) {
        if self.shared.stale_after.replace(after) == after {
            return;
        }
        for tile in self.live_tiles() {
            tile.update(cx, |t, cx| t.stale_after_changed(cx));
        }
    }

    /// The tiles still open, with the closed ones pruned; the borrow ends
    /// before any tile is updated.
    fn live_tiles(&self) -> Vec<Entity<CalibrationTile>> {
        let mut tiles = self.shared.tiles.borrow_mut();
        tiles.retain(|t| t.upgrade().is_some());
        tiles.iter().filter_map(WeakEntity::upgrade).collect()
    }
}

impl ModuleFactory for CalibrationFactory {
    fn kind(&self) -> &'static str {
        KIND
    }

    fn title(&self) -> String {
        TITLE.to_string()
    }

    fn register_actions(&self, registry: &mut ActionRegistry) {
        for (id, title) in ACTIONS {
            let _ = registry.register(ActionDef {
                id: ActionId((*id).to_string()),
                title: (*title).to_string(),
                category: TITLE.to_string(),
            });
        }
    }

    fn default_keymap(&self) -> Option<&'static str> {
        Some(DEFAULT_KEYMAP)
    }

    /// A pipeline runs over one underlying's documents, so the tile opens
    /// on one.
    fn accepts(&self) -> &'static [&'static str] {
        &[geode_core::link::UNDERLYING]
    }

    /// `{ underlying = "<u>" }`: the key the tile restores its underlying
    /// from, so a launched tile starts exactly as a restored one would.
    fn launch_state(&self, ctx: &DimensionContext) -> Option<toml::Table> {
        let u = ctx.get(geode_core::link::UNDERLYING)?.to_string();
        let mut t = toml::Table::new();
        t.insert("underlying".into(), toml::Value::String(u));
        Some(t)
    }

    fn create(
        &self,
        tile: TileId,
        restored: Option<&toml::Table>,
        frame: FrameRef,
        diagnostics: Entity<Diagnostics>,
        window: &mut Window,
        cx: &mut App,
    ) -> TileOccupant {
        let shared = self.shared.clone();
        let entity = cx
            .new(|cx| CalibrationTile::new(tile, restored, frame, shared, diagnostics, window, cx));
        self.shared.tiles.borrow_mut().push(entity.downgrade());
        TileOccupant {
            kind: KIND,
            view: entity.clone().into(),
            content: Box::new(CalibrationContent { tile: entity }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The fragment passes the shell's validator as the roster runs it, and
    /// every binding names an action this module registers: `build_keymap`
    /// drops a binding to an unregistered id.
    #[test]
    fn the_keymap_fragment_parses_and_names_only_registered_actions() {
        use geode_shell::keymap::fragments::{check_fragment, fragment_doc};
        let doc = fragment_doc(crate::KIND, DEFAULT_KEYMAP).expect("the fragment parses");
        let (doc, diags) = check_fragment(doc, &[crate::KIND]);
        assert!(diags.is_empty(), "{diags:?}");
        let ids: Vec<&str> = ACTIONS.iter().map(|(id, _)| *id).collect();
        let bindings = doc.table["bindings"].as_array().unwrap();
        assert_eq!(
            bindings.len(),
            6,
            "graph: normal, insert, action menu and chooser; fit view: normal and insert"
        );
        let contexts: Vec<&str> = bindings
            .iter()
            .map(|b| b["context"].as_str().unwrap())
            .collect();
        assert!(
            contexts.contains(&"calibration && view == fit && mode == normal"),
            "{contexts:?}"
        );
        assert!(
            contexts.contains(&"calibration && view == fit && mode == insert"),
            "{contexts:?}"
        );
        // The graph's and the fit view's tables are disjoint by view: a
        // normal- or insert-mode table names one view or the other, so a
        // key bound for the graph (`l` to a consumer) never resolves in
        // the fit view, where it steps a parameter.
        for context in &contexts {
            if context.contains("mode == normal") || context.contains("mode == insert") {
                assert!(
                    context.contains("view == graph") ^ context.contains("view == fit"),
                    "{context} names neither view or both"
                );
            }
        }
        assert_eq!(
            contexts
                .iter()
                .filter(|c| c.contains("view == graph"))
                .count(),
            2,
            "the graph's normal and insert tables: {contexts:?}"
        );
        let mut bound = 0;
        for b in bindings {
            for (key, action) in b["keys"].as_table().unwrap() {
                let action = action.as_str().unwrap();
                // `config::calibration` is the shell's own, bound here so
                // `enter` opens the editor on the cursor's stage; the
                // registry check below is what proves it is registered.
                assert!(
                    ids.contains(&action) || action == crate::core::menu::OPEN_STAGE,
                    "{key} = {action} is not registered"
                );
                bound += 1;
            }
        }
        assert_eq!(bound, 62, "38 graph bindings, 24 fit view bindings");
        // In the fit view `enter` is the cursor row's edit, not the
        // shell's `config::calibration` the graph binds it to.
        let fit_normal = bindings
            .iter()
            .find(|b| b["context"].as_str() == Some("calibration && view == fit && mode == normal"))
            .expect("the fit view's normal table");
        assert_eq!(
            fit_normal["keys"]["enter"].as_str(),
            Some("calibration::param_type")
        );
        // The fit view's actions are all registered.
        for verb in [
            "fit_open",
            "fit_close",
            "fit_next",
            "fit_prev",
            "param_down",
            "param_up",
            "param_step_up",
            "param_step_down",
            "param_step_up_10",
            "param_step_down_10",
            "param_type",
            "draft_undo",
            "draft_revert",
            "seed",
            "residuals",
            "fit_pane",
        ] {
            let id = format!("calibration::{verb}");
            assert!(ids.contains(&id.as_str()), "{id} is not registered");
        }
        // Every registered action has a key somewhere in the fragment, but
        // `fit_open`: `enter` on a fit stage reaches the view through the
        // shell's `config::calibration`, which the tile is offered first,
        // the palette names the action itself, and the `⋯` menu's `Open
        // stage` row names `config::calibration`.
        for id in ids.iter().filter(|id| **id != "calibration::fit_open") {
            assert!(
                DEFAULT_KEYMAP.contains(&format!("\"{id}\"")),
                "{id} has no default key"
            );
        }
        // And the registry the app builds accepts every binding.
        let (data, _rx) = DataHandle::for_tests();
        let mut registry = ActionRegistry::default();
        geode_shell::defaults::register_builtin_actions(&mut registry);
        CalibrationFactory::new(data).register_actions(&mut registry);
        let (_, diags) = geode_shell::keymap::build_keymap(
            &[doc],
            geode_shell::defaults::default_mod(),
            &registry,
        );
        assert!(diags.is_empty(), "{diags:?}");
    }

    /// The launch table a row's underlying opens the tile with is the
    /// session key the tile restores from; a context without one launches
    /// nothing.
    #[test]
    fn the_launch_state_is_the_underlying_session_key() {
        let (data, _rx) = DataHandle::for_tests();
        let factory = CalibrationFactory::new(data);
        assert_eq!(factory.accepts(), &[geode_core::link::UNDERLYING]);
        let table = factory
            .launch_state(&DimensionContext::of(&[(
                geode_core::link::UNDERLYING,
                "SPX",
            )]))
            .expect("an underlying launches");
        assert_eq!(table["underlying"].as_str(), Some("SPX"));
        assert_eq!(factory.launch_state(&DimensionContext::default()), None);
    }
}
