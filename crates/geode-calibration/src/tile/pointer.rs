//! The pointer routes, each the twin of a key and going through the key's
//! own function, so neither can disagree with the other. A left press on a
//! card is the cursor (`set_cursor`, as `h j k l` end); a second press in
//! gpui's click count is `enter`: over a `kalman_fit` the fit view opens
//! (`open_fit`, where a bound `enter` ends), over any other stage the
//! shell is asked for `config::calibration` through the frame, the route
//! a bound `enter` takes, and runs it for the focused tile. In the fit
//! view a press on a parameter row is the cursor (`set_param_cursor`), a
//! second press `i` (`open_typing`), and a press on a row's value chip
//! `l`, or `h` with shift (`fit_step`). A right press on a card is the
//! cursor then `.`, the menu hung from the pointer rather than the header;
//! on the empty body, `.` for the cursor as it stands. The wheel moves the
//! tile's own scroll offset, clamped to the content on both axes. A port
//! dragged off a card's right edge and dropped on a card is `c` + `enter`
//! with the pick made by hand: the cards a drag may land on are computed
//! once when it passes gpui's threshold (`core::edits::drop_targets`, the
//! connect picker's `connect_candidates` asked one name at a time through
//! `can_feed`) and each card's `can_drop` reads that set through a handle;
//! the drop asks `can_feed` again and calls the same validated `connect`,
//! so a drop the reader would refuse shows the same danger notice and
//! queues nothing. A press on a
//! header notice dismisses it and, when the notice names a stage of the
//! painted graph (a finding or the reader's refusal at `stages.<name>…`,
//! kept beside the notice when it was made), lands the cursor on the card.
//!
//! A plain left press is left to propagate so the shell's tile-focus
//! press still arrives; a modified press is the shell's (its tile drag
//! and fullscreen) and does nothing here. A right press on a card stops at
//! the card so the body's right press does not open a second menu for the
//! same event.

use geode_core::calibration::{Pipeline, StageName};
use geode_shell::actions::ActionId;
use geode_shell::tiling::TileId;
use geode_tile::notice::Notice;
use gpui::prelude::*;
use gpui::{
    Bounds, Context, MouseButton, MouseDownEvent, Pixels, Point, ScrollWheelEvent, SharedString,
    Window, div,
};
use gpui_component::ActiveTheme as _;

use super::CalibrationTile;
use std::rc::Rc;

use crate::core::edits::{can_feed, drop_targets, stage_of_path};
use crate::core::menu::OPEN_STAGE;

/// What a port drag carries: the tile it left and the stage whose output
/// is being offered. The stage is a shared string so a frame's `on_drag`
/// clones a handle, not a name. Rendered as the drag's ghost.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PortDrag {
    pub tile: TileId,
    pub stage: SharedString,
}

impl Render for PortDrag {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        div()
            .px_1p5()
            .py_0p5()
            .rounded(theme.radius)
            .bg(theme.popover)
            .border_1()
            .border_color(theme.ring)
            .text_xs()
            .text_color(theme.popover_foreground)
            .child(self.stage.clone())
    }
}

impl CalibrationTile {
    /// A left press on `stage`'s card. A modified press is the shell's.
    /// One press is the cursor; a second (`click_count` 2) is `enter`:
    /// over a `kalman_fit` of the live pipeline the fit view opens here,
    /// where the shell's `config::calibration` would end anyway, one hop
    /// fewer; over any other stage the shell is asked for it.
    pub(super) fn card_pressed(
        &mut self,
        stage: &str,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if event.button != MouseButton::Left || event.modifiers.modified() {
            return;
        }
        self.set_cursor(Some(stage.to_string()), cx);
        if event.click_count != 2 {
            return;
        }
        if self.cursor_opens_fit() {
            // The key's own route: the menu, the picker and a question
            // close before the view opens over them.
            self.open_fit_at_cursor(window, cx);
        } else {
            self.frame
                .request_action(ActionId(OPEN_STAGE.to_string()), cx);
        }
    }

    /// A left press on the fit view's parameter row `index`. A modified
    /// press is the shell's. One press is the cursor, as `j`/`k` end; a
    /// second (`click_count` 2) is `i`.
    pub(super) fn param_row_pressed(
        &mut self,
        index: usize,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if event.button != MouseButton::Left || event.modifiers.modified() {
            return;
        }
        self.set_param_cursor(index, cx);
        if event.click_count == 2 {
            self.open_typing(window, cx);
        }
    }

    /// A press on parameter row `index`'s value chip: the cursor lands on
    /// the row and its parameter steps one basis point, up (`l`) or, with
    /// shift, down (`h`), through the key's own step.
    pub(super) fn param_chip_stepped(
        &mut self,
        index: usize,
        forward: bool,
        cx: &mut Context<Self>,
    ) {
        self.set_param_cursor(index, cx);
        self.fit_step(if forward { 1 } else { -1 }, cx);
    }

    /// A right press on `stage`'s card: the cursor, then the menu hung
    /// from the pointer.
    pub(super) fn card_right_pressed(
        &mut self,
        stage: &str,
        event: &MouseDownEvent,
        cx: &mut Context<Self>,
    ) {
        if event.button != MouseButton::Right {
            return;
        }
        self.set_cursor(Some(stage.to_string()), cx);
        self.open_menu(Some(event.position), cx);
    }

    /// A right press on the body off every card: the menu for the cursor
    /// as it stands, hung from the pointer.
    pub(super) fn body_right_pressed(&mut self, event: &MouseDownEvent, cx: &mut Context<Self>) {
        if event.button != MouseButton::Right {
            return;
        }
        self.open_menu(Some(event.position), cx);
    }

    /// The wheel over the body: the offset moves against the delta (the
    /// content follows the fingers) and clamps to `content - viewport` on
    /// each axis, never below zero. A horizontal delta scrolls x; so does
    /// a vertical one with shift held, for a mouse wheel with one axis.
    pub(super) fn wheel(
        &mut self,
        event: &ScrollWheelEvent,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        let delta = event.delta.pixel_delta(window.line_height());
        let (mut dx, mut dy) = (delta.x.as_f32(), delta.y.as_f32());
        if event.modifiers.shift && dx == 0.0 {
            dx = dy;
            dy = 0.0;
        }
        if dx == 0.0 && dy == 0.0 {
            return;
        }
        let Some(model) = self.model.as_ref() else {
            return;
        };
        let layout = &model.layout;
        let max_x = (layout.content_w - self.viewport.width).max(0.0);
        let max_y = (layout.content_h - self.viewport.height).max(0.0);
        let (sx, sy) = self.scroll;
        let next = ((sx - dx).clamp(0.0, max_x), (sy - dy).clamp(0.0, max_y));
        if next != self.scroll {
            self.scroll = next;
            cx.notify();
        }
    }

    /// A port drag passed gpui's threshold: the popups leave, as they do
    /// for any verb but their own, and the cards the drag may land on are
    /// computed once (`drop_targets` over the painted pipeline) for every
    /// card's `can_drop` to read through a handle, so no frame of the
    /// drag asks `can_feed` again.
    pub(super) fn drag_started(
        &mut self,
        drag: &PortDrag,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.close_picker(window, cx);
        self.close_menu(cx);
        self.drop_targets = self
            .model_pipeline
            .as_deref()
            .filter(|_| drag.tile == self.id)
            .map(|p| Rc::new(drop_targets(p, &drag.stage)));
        cx.notify();
    }

    /// `escape` during a live port drag: the drag ends (gpui would end it
    /// only on a release), its preview and targets with it, and the press
    /// is spent. `false` with no drag live.
    pub(super) fn cancel_drag(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if !cx.has_active_drag() {
            return false;
        }
        cx.stop_active_drag(window);
        self.drag_ended(cx);
        true
    }

    /// Every move of a live port drag over the window (`on_drag_move`
    /// fires whether or not the body is under the pointer; `bounds` is
    /// the body's): the preview edge is the dragged stage into the card
    /// under the pointer when that card may take it, else none. The model
    /// is rebuilt on a change only.
    pub(super) fn drag_moved(
        &mut self,
        drag: &PortDrag,
        position: Point<Pixels>,
        bounds: Bounds<Pixels>,
        cx: &mut Context<Self>,
    ) {
        if drag.tile != self.id {
            return;
        }
        let next = self
            .card_at(position, bounds)
            .filter(|stage| self.is_target(stage))
            .map(|stage| (drag.stage.to_string(), stage));
        self.set_preview(next, cx);
    }

    /// The drag ended somewhere other than a card that took it (a drop on
    /// the empty body, a release off the tile, `escape`): the preview and
    /// the targets leave.
    pub(super) fn drag_ended(&mut self, cx: &mut Context<Self>) {
        if self.drop_targets.take().is_some() {
            cx.notify();
        }
        self.set_preview(None, cx);
    }

    /// A buttonless move over the body with no drag live: what a drag
    /// that ended without a drop (a release off the window) left behind
    /// goes.
    pub(super) fn pointer_moved(&mut self, cx: &mut Context<Self>) {
        if (self.drop_targets.is_some() || (self.preview_edge.is_some() && self.picker.is_none()))
            && !cx.has_active_drag()
        {
            self.drag_ended(cx);
        }
    }

    /// Whether `stage`'s card is among the live drag's targets: the set
    /// `drag_started` computed, read without asking `can_feed` again.
    fn is_target(&self, stage: &str) -> bool {
        self.drop_targets
            .as_ref()
            .is_some_and(|t| t.contains(stage))
    }

    /// `drag` released on `stage`'s card: the same connect the picker's
    /// `enter` runs, once the card is eligible — asked of `can_feed`
    /// itself here, the truth the targets were built from. A drop on a
    /// card that is not (one `can_drop` refused, so this does not run; or
    /// a stale pipeline under the drag) is nothing, since it was never
    /// offered. A connect that went out lands the cursor on the consumer,
    /// where `c` + `enter` leaves it, so `x`, `d` and `enter` act on the
    /// stage the edit landed on.
    pub(super) fn port_dropped(&mut self, stage: &str, drag: &PortDrag, cx: &mut Context<Self>) {
        self.drag_ended(cx);
        if !eligible(self.model_pipeline.as_deref(), self.id, drag, stage) {
            return;
        }
        match self.connect(stage, &drag.stage, cx) {
            Ok(()) => self.set_cursor(Some(stage.to_string()), cx),
            Err(reason) => self.refuse(reason, cx),
        }
    }

    /// The stage whose card is under `position`, from the layout less the
    /// scroll at the body's painted origin; `None` off every card.
    fn card_at(&self, position: Point<Pixels>, bounds: Bounds<Pixels>) -> Option<StageName> {
        if !bounds.contains(&position) {
            return None;
        }
        let model = self.model.as_ref()?;
        let layout = &model.layout;
        let x = (position.x - bounds.origin.x).as_f32() + self.scroll.0;
        let y = (position.y - bounds.origin.y).as_f32() + self.scroll.1;
        layout
            .cards
            .iter()
            .find(|c| x >= c.x && x < c.x + layout.card_w && y >= c.y && y < c.y + layout.card_h)
            .map(|c| c.stage.clone())
    }

    /// A press on a header notice: the cursor lands on the stage the
    /// notice names when the painted graph has its card, and the notice is
    /// dismissed as a press always dismissed it. Whether anything changed.
    pub(super) fn notice_pressed(&mut self, notice: &Notice, cx: &mut Context<Self>) -> bool {
        let stage = self
            .notice_stages
            .iter()
            .find(|(n, _)| n == notice)
            .map(|(_, s)| s.clone())
            .filter(|s| {
                self.model
                    .as_ref()
                    .is_some_and(|m| m.layout.cards.iter().any(|c| c.stage == *s))
            });
        let moved = stage.is_some() && self.cursor != stage;
        if moved {
            self.set_cursor(stage, cx);
        }
        self.dismissed.dismiss(notice) || moved
    }

    /// Keep the stage `path` names (`stages.<name>…`) beside `notice`, so
    /// a press on the notice can land the cursor on it. A path naming no
    /// stage keeps nothing.
    pub(super) fn note_stage(&mut self, notice: Notice, path: Option<&str>) {
        let Some(stage) = path.and_then(stage_of_path) else {
            return;
        };
        if !self.notice_stages.iter().any(|(n, _)| *n == notice) {
            self.notice_stages.push((notice, stage.to_string()));
        }
    }

    /// Forget the stages of notices no longer reported.
    pub(super) fn prune_stages(&mut self, reported: &[Notice]) {
        self.notice_stages.retain(|(n, _)| reported.contains(n));
    }
}

/// Whether `stage`'s card may take `drag`: the drag is `tile`'s own (a
/// port from another tile is never eligible) and the dragged stage is a
/// connect candidate of `stage` over `pipeline` (`can_feed`). The drop
/// asks this; the cards' `can_drop` read the set `drop_targets` built
/// from the same `can_feed` when the drag started, so the two cannot
/// disagree. With no pipeline nothing is eligible.
fn eligible(pipeline: Option<&Pipeline>, tile: TileId, drag: &PortDrag, stage: &str) -> bool {
    drag.tile == tile && pipeline.is_some_and(|p| can_feed(p, &drag.stage, stage))
}
