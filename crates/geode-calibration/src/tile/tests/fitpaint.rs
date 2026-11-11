//! The fit view as painted: the chart and the parameter pane side by
//! side, the cursor row marked, one side at a time in a narrow tile with
//! `tab` swapping them, and the pointer routes over the painted elements
//! (a row press is the cursor, a double press `i`, a value chip's press
//! `l` and its shift press `h`, a double press on a fit card the view
//! itself). Every event is a real mouse event on a painted selector.

use geode_shell::actions::ActionId;
use geode_shell::keymap::KeyContext;
use geode_shell::tiling::TileId;
use gpui::{
    Modifiers, MouseButton, MouseDownEvent, MouseUpEvent, Pixels, Point, VisualTestContext, px,
    size,
};

use super::fit::{evaluates, fit, fit_insert, open_spx};
use super::harness::{Harness, builtin_config, open_with, restored};
use crate::core::menu::OPEN_STAGE;
use crate::tile::fitpaint::{FIT_MIN_W_REM, PANE_W_REM};

const BP: f64 = 1.0e-4;

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-12
}

fn bounds_of(vcx: &mut VisualTestContext, selector: &str) -> Option<gpui::Bounds<Pixels>> {
    let selector: &'static str = Box::leak(selector.to_string().into_boxed_str());
    vcx.debug_bounds(selector)
}

fn centre_of(vcx: &mut VisualTestContext, selector: &str) -> Point<Pixels> {
    bounds_of(vcx, selector)
        .unwrap_or_else(|| panic!("{selector} is painted"))
        .center()
}

fn press(vcx: &mut VisualTestContext, at: Point<Pixels>, click_count: usize, shift: bool) {
    let modifiers = Modifiers {
        shift,
        ..Modifiers::default()
    };
    vcx.simulate_event(MouseDownEvent {
        position: at,
        modifiers,
        button: MouseButton::Left,
        click_count,
        first_mouse: false,
    });
    vcx.simulate_event(MouseUpEvent {
        position: at,
        modifiers,
        button: MouseButton::Left,
        click_count: 1,
    });
    vcx.update(|window, cx| {
        let _ = window.draw(cx);
    });
}

fn click(vcx: &mut VisualTestContext, at: Point<Pixels>, click_count: usize) {
    press(vcx, at, click_count, false);
}

fn right_click(vcx: &mut VisualTestContext, at: Point<Pixels>) {
    vcx.simulate_event(MouseDownEvent {
        position: at,
        modifiers: Modifiers::default(),
        button: MouseButton::Right,
        click_count: 1,
        first_mouse: false,
    });
    vcx.simulate_event(MouseUpEvent {
        position: at,
        modifiers: Modifiers::default(),
        button: MouseButton::Right,
        click_count: 1,
    });
    vcx.update(|window, cx| {
        let _ = window.draw(cx);
    });
}

/// The view open on `repo_fit` over loaded fits, painted.
fn open_fit_view(cx: &mut gpui::TestAppContext) -> (Harness, VisualTestContext) {
    let (h, mut vcx) = open_spx(cx, Some("repo_fit"));
    h.load_fits(&mut vcx, "SPX");
    h.press(&mut vcx, "enter");
    assert_eq!(h.fit_stage(&vcx).as_deref(), Some("repo_fit"));
    h.draw(&mut vcx);
    (h, vcx)
}

impl Harness {
    fn fit_focus_pane(&self, vcx: &VisualTestContext) -> Option<bool> {
        self.tile.read_with(vcx, |t, _| t.fit_focus_pane())
    }

    /// The window's rem, as the pane is sized by it.
    fn rem(&self, vcx: &mut VisualTestContext) -> f32 {
        vcx.update(|window, _| window.rem_size().as_f32())
    }
}

/// The view paints the chart under the stage's selector and the pane
/// beside it at its fixed width, with a row per knot named by its tenor,
/// the legend over the chart and the cursor marker on the cursor's row;
/// `j` moves the marker, a press on a row puts the cursor there, a right
/// press anywhere opens the `.` menu at the pointer.
#[gpui::test]
fn the_fit_view_paints_the_chart_and_the_pane_with_the_cursor_row(cx: &mut gpui::TestAppContext) {
    let (h, mut vcx) = open_fit_view(cx);
    let body = bounds_of(&mut vcx, "calibration-fit-7").expect("the view's body");
    let chart = bounds_of(&mut vcx, "calibration-fit-7-repo_fit").expect("the chart");
    let pane = bounds_of(&mut vcx, "calibration-fit-pane-7").expect("the pane");
    let rem = h.rem(&mut vcx);
    assert!(
        body.size.width.as_f32() >= FIT_MIN_W_REM * rem,
        "wide enough for both: {body:?}"
    );
    assert!(
        (pane.size.width.as_f32() - PANE_W_REM * rem).abs() <= 1.0,
        "the pane is {PANE_W_REM} rem: {pane:?}"
    );
    assert!(
        chart.right() <= pane.left() + px(1.),
        "chart left of the pane"
    );
    assert!(
        chart.size.width > pane.size.width,
        "the chart takes the surplus: {chart:?} vs {pane:?}"
    );
    assert!(
        bounds_of(&mut vcx, "calibration-fit-legend-7").is_some(),
        "the legend paints over the chart"
    );
    for name in ["0.25", "0.50", "1.00", "2.00", "3.00", "5.00"] {
        let row = bounds_of(&mut vcx, &format!("calibration-param-7-{name}"))
            .unwrap_or_else(|| panic!("row {name} is painted"));
        assert!(
            row.left() >= pane.left() && row.right() <= pane.right() + px(1.),
            "row {name} sits in the pane: {row:?} in {pane:?}"
        );
        assert!(
            bounds_of(&mut vcx, &format!("calibration-param-chip-7-{name}")).is_some(),
            "row {name} has its value chip"
        );
    }
    // The cursor marker lies within the cursor's row, and follows `j`.
    let marker = bounds_of(&mut vcx, "calibration-param-cursor-7").expect("the cursor marker");
    let first = bounds_of(&mut vcx, "calibration-param-7-0.25").unwrap();
    assert!(
        first.contains(&marker.center()),
        "the marker is on the first row: {marker:?} in {first:?}"
    );
    h.press(&mut vcx, "j");
    let marker = bounds_of(&mut vcx, "calibration-param-cursor-7").unwrap();
    let second = bounds_of(&mut vcx, "calibration-param-7-0.50").unwrap();
    assert!(
        second.contains(&marker.center()),
        "{marker:?} in {second:?}"
    );

    // A press on a row is the cursor, as `j`/`k` are; the footer names
    // the view and its hints.
    let at = centre_of(&mut vcx, "calibration-param-7-2.00");
    click(&mut vcx, at, 1);
    assert_eq!(h.fit_cursor(&vcx), Some(3));
    assert!(h.requests().is_empty(), "a press steps nothing");
    assert_eq!(
        h.dispatched().last().map(String::as_str),
        Some("calibration::param_down"),
        "no key since `j`"
    );
    assert!(bounds_of(&mut vcx, "calibration-footer-text-7").is_some());

    // A right press over the chart is `.` at the pointer.
    let at = chart.center();
    right_click(&mut vcx, at);
    assert!(h.menu_is_up(&vcx));
    let menu = bounds_of(&mut vcx, "calibration-menu-7").expect("the menu paints");
    assert!(
        (menu.left() - at.x).abs() <= px(2.) && (menu.top() - at.y).abs() <= px(2.),
        "hung from the pointer: {menu:?} at {at:?}"
    );
    h.press(&mut vcx, "escape");
    assert!(!h.menu_is_up(&vcx));
    assert_eq!(h.fit_stage(&vcx).as_deref(), Some("repo_fit"), "view open");
}

/// At 300 px the tile is narrower than `FIT_MIN_W_REM`: only the focused
/// side shows, the chart by default; `tab` swaps to the pane alone and
/// back. Widened again, both show whatever the focus.
#[gpui::test]
fn a_narrow_tile_shows_one_side_and_tab_swaps(cx: &mut gpui::TestAppContext) {
    let (h, mut vcx) = open_fit_view(cx);
    vcx.simulate_resize(size(px(300.0), px(300.0)));
    // One frame measures the body, the next paints to the measurement.
    h.draw(&mut vcx);
    vcx.run_until_parked();
    h.draw(&mut vcx);
    assert!(
        bounds_of(&mut vcx, "calibration-fit-7-repo_fit").is_some(),
        "the chart shows"
    );
    assert!(
        bounds_of(&mut vcx, "calibration-fit-pane-7").is_none(),
        "the pane gives way"
    );
    assert_eq!(h.fit_focus_pane(&vcx), Some(false));

    h.press(&mut vcx, "tab");
    assert_eq!(
        h.dispatched().last().map(String::as_str),
        Some("calibration::fit_pane")
    );
    assert_eq!(h.fit_focus_pane(&vcx), Some(true));
    assert!(
        bounds_of(&mut vcx, "calibration-fit-pane-7").is_some(),
        "the pane shows"
    );
    assert!(
        bounds_of(&mut vcx, "calibration-fit-7-repo_fit").is_none(),
        "the chart gives way"
    );
    assert!(
        bounds_of(&mut vcx, "calibration-param-7-0.25").is_some(),
        "the rows paint in the pane alone"
    );
    // The keys are the same either side: `j` still walks the parameters.
    h.press(&mut vcx, "j");
    assert_eq!(h.fit_cursor(&vcx), Some(1));

    h.press(&mut vcx, "tab");
    assert_eq!(h.fit_focus_pane(&vcx), Some(false));
    assert!(bounds_of(&mut vcx, "calibration-fit-7-repo_fit").is_some());
    assert!(bounds_of(&mut vcx, "calibration-fit-pane-7").is_none());

    // Wide again: both, and `tab` hides neither.
    vcx.simulate_resize(size(px(1200.0), px(600.0)));
    h.draw(&mut vcx);
    vcx.run_until_parked();
    h.draw(&mut vcx);
    assert!(bounds_of(&mut vcx, "calibration-fit-7-repo_fit").is_some());
    assert!(bounds_of(&mut vcx, "calibration-fit-pane-7").is_some());
    h.press(&mut vcx, "tab");
    assert_eq!(h.fit_focus_pane(&vcx), Some(true));
    assert!(bounds_of(&mut vcx, "calibration-fit-7-repo_fit").is_some());
    assert!(bounds_of(&mut vcx, "calibration-fit-pane-7").is_some());
}

/// A press on a row's value chip is `l` for that row: the cursor lands on
/// it and its parameter steps one basis point up, evaluated; a shift
/// press on another row's chip is `h` there. A double press on a row is
/// `i`: the typed value's field opens.
#[gpui::test]
fn clicking_a_value_chip_steps_and_shift_click_steps_back(cx: &mut gpui::TestAppContext) {
    let (h, mut vcx) = open_fit_view(cx);
    assert_eq!(h.fit_cursor(&vcx), Some(0));
    let chip = centre_of(&mut vcx, "calibration-param-chip-7-1.00");
    click(&mut vcx, chip, 1);
    assert_eq!(
        h.fit_cursor(&vcx),
        Some(2),
        "the chip's row takes the cursor"
    );
    let reqs = h.requests();
    let evals = evaluates(&reqs);
    assert_eq!(evals.len(), 1, "{reqs:?}");
    assert!(close(evals[0].2[2], 0.01 + BP), "{:?}", evals[0].2);
    assert_eq!(h.fit_row_values(&vcx)[2], "1.01%");

    let chip = centre_of(&mut vcx, "calibration-param-chip-7-0.50");
    press(&mut vcx, chip, 1, true);
    assert_eq!(h.fit_cursor(&vcx), Some(1));
    let reqs = h.requests();
    let evals = evaluates(&reqs);
    assert_eq!(evals.len(), 1, "{reqs:?}");
    let params = &evals[0].2;
    assert!(close(params[1], 0.01 - BP), "{params:?}");
    assert!(
        close(params[2], 0.01 + BP),
        "the earlier step stands: {params:?}"
    );
    assert_eq!(h.fit_row_values(&vcx)[1], "0.99%");
    assert_eq!(
        h.dispatched(),
        ["config::calibration"],
        "no key was involved"
    );

    // A double press on a row opens the typed value's field.
    let row = centre_of(&mut vcx, "calibration-param-7-5.00");
    click(&mut vcx, row, 2);
    assert_eq!(h.fit_cursor(&vcx), Some(5));
    assert_eq!(h.key_context(&vcx), fit_insert());
    assert!(
        bounds_of(&mut vcx, "calibration-fit-typing-7").is_some(),
        "the field paints in the footer"
    );
    h.press(&mut vcx, "escape");
    assert_eq!(h.key_context(&vcx), fit());
}

/// A fit stage that never ran paints its chips inert: a press on one
/// steps nothing and evaluates nothing, the row beneath still taking the
/// cursor, and no refusal is raised since nothing was offered.
#[gpui::test]
fn an_unrun_stage_paints_inert_chips(cx: &mut gpui::TestAppContext) {
    let (h, mut vcx) = open_spx(cx, Some("repo_fit"));
    h.load(&mut vcx, "SPX");
    h.press(&mut vcx, "enter");
    h.draw(&mut vcx);
    let chip = centre_of(&mut vcx, "calibration-param-chip-7-1.00");
    click(&mut vcx, chip, 1);
    assert_eq!(
        h.fit_cursor(&vcx),
        Some(2),
        "the row beneath takes the cursor"
    );
    assert!(h.requests().is_empty());
    assert!(h.notices(&vcx).is_empty());
    assert_eq!(h.draft_params(&vcx, "repo_fit"), None);
}

/// A double press on a `kalman_fit` card opens the fit view on it
/// directly, the route `enter` ends on, asking the shell for nothing; a
/// double press on any other card still asks the shell for
/// `config::calibration`.
#[gpui::test]
fn double_clicking_a_fit_card_opens_the_view(cx: &mut gpui::TestAppContext) {
    let (h, mut vcx) = open_with(
        cx,
        Some(builtin_config()),
        Some(restored(Some("SPX"), None, Some("parity"))),
    );
    h.draw(&mut vcx);
    let card = centre_of(&mut vcx, "calibration-card-7-repo_fit");
    click(&mut vcx, card, 2);
    assert_eq!(h.fit_stage(&vcx).as_deref(), Some("repo_fit"));
    assert_eq!(h.key_context(&vcx), fit());
    assert!(
        h.requested_actions(&mut vcx).is_empty(),
        "the view opened here, one hop fewer"
    );
    assert_eq!(h.dispatched(), Vec::<String>::new());
    assert!(
        bounds_of(&mut vcx, "calibration-fit-7-repo_fit").is_some(),
        "the chart paints"
    );

    h.press(&mut vcx, "escape");
    assert_eq!(h.fit_stage(&vcx), None);
    let card = centre_of(&mut vcx, "calibration-card-7-parity");
    click(&mut vcx, card, 2);
    assert_eq!(h.fit_stage(&vcx), None);
    assert_eq!(
        h.requested_actions(&mut vcx),
        vec![(TileId(Harness::TILE), ActionId(OPEN_STAGE.to_string()))],
        "the shell's route for any other stage"
    );
    assert_eq!(
        h.key_context(&vcx),
        KeyContext::new(crate::KIND)
            .pair("mode", "normal")
            .pair("view", "graph")
    );
}

/// A tile too short for the pane's rows scrolls the pane: `j` to the last
/// parameter brings its row inside the pane's painted bounds, and `k`
/// back to the first brings that one back.
#[gpui::test]
fn the_pane_scrolls_the_cursor_row_into_view_in_a_short_tile(cx: &mut gpui::TestAppContext) {
    let (h, mut vcx) = open_fit_view(cx);
    vcx.simulate_resize(size(px(1200.0), px(160.0)));
    h.draw(&mut vcx);
    vcx.run_until_parked();
    h.draw(&mut vcx);
    let pane = bounds_of(&mut vcx, "calibration-fit-pane-7").expect("the pane");
    let last = bounds_of(&mut vcx, "calibration-param-7-5.00").expect("the last row");
    assert!(
        last.bottom() > pane.bottom(),
        "fixture: the last row starts out below the pane: {last:?} in {pane:?}"
    );
    for _ in 0..5 {
        h.press(&mut vcx, "j");
    }
    assert_eq!(h.fit_cursor(&vcx), Some(5));
    h.draw(&mut vcx);
    let pane = bounds_of(&mut vcx, "calibration-fit-pane-7").expect("the pane");
    let last = bounds_of(&mut vcx, "calibration-param-7-5.00").expect("the last row");
    assert!(
        last.top() >= pane.top() && last.bottom() <= pane.bottom(),
        "the cursor's row is in view: {last:?} in {pane:?}"
    );
    for _ in 0..5 {
        h.press(&mut vcx, "k");
    }
    h.draw(&mut vcx);
    let pane = bounds_of(&mut vcx, "calibration-fit-pane-7").expect("the pane");
    let first = bounds_of(&mut vcx, "calibration-param-7-0.25").expect("the first row");
    assert!(
        first.top() >= pane.top() && first.bottom() <= pane.bottom(),
        "back at the top: {first:?} in {pane:?}"
    );
}

/// A double press on a fit card takes the key's route: a picker up over
/// the graph closes before the view opens, so the view is not left under
/// a list it does not paint.
#[gpui::test]
fn double_clicking_a_fit_card_closes_an_open_picker(cx: &mut gpui::TestAppContext) {
    let (h, mut vcx) = open_spx(cx, Some("publish"));
    h.load_fits(&mut vcx, "SPX");
    h.press(&mut vcx, "x");
    assert_eq!(
        h.key_context(&vcx).get("mode"),
        Some("menu"),
        "fixture: the disconnect picker is up"
    );
    let card = centre_of(&mut vcx, "calibration-card-7-repo_fit");
    click(&mut vcx, card, 2);
    assert_eq!(h.fit_stage(&vcx).as_deref(), Some("repo_fit"));
    assert_eq!(h.key_context(&vcx), fit(), "the picker closed");
}
