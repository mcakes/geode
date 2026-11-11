//! Paint: the fit view's body. A row with the stage's chart (an
//! `XyElement` over the cached model, the legend in its top-right corner,
//! clear of the left axis's labels) and, beside it, the parameter pane at
//! a fixed width: a row per parameter (the knot's tenor, the filter's
//! value muted beside a draft that moved it, and the value as a chip a
//! press steps), a hairline, then the read-only stats. The cursor's row
//! takes `list_active`.
//!
//! The body's width decides what shows: at `FIT_MIN_W_REM` or more both
//! sides, the focused one ringed; below it only the focused side, `tab`
//! swapping them. The width is measured in a canvas's prepaint, as the
//! graph's is, and applied after the draw, so a frame never paints to a
//! size it is measuring.
//!
//! Nothing is built per frame: the model and the legend come from the
//! version-gated cache (`fit::fit_prepared`), the rows and their element
//! names from [`PaneRows`], rebuilt when the fit version moves, and the
//! series color from a palette rebuilt only when the theme's chart colors
//! change ([`FitPalette`]).
//!
//! The pointer routes are attached here and handled in `pointer`: a row
//! takes a left press (the cursor; a second press `i`), a chip its own
//! press (`l`, or `h` with shift), and the body a right press (`.` at the
//! pointer). The chart takes no gesture of its own beyond the element's
//! hover tooltip.

use std::rc::Rc;
use std::sync::Arc;

use geode_chart::View;
use geode_chart::core::palette::HuePalette;
use geode_chart::xy::{XyElement, XyModel};
use geode_shell::fonts;
use geode_shell::shell::control::{self, StepHandler, value_chip};
use gpui::prelude::*;
use gpui::{
    App, Div, ElementId, Entity, Hsla, MouseButton, MouseDownEvent, Pixels, SharedString,
    WeakEntity, Window, canvas, div, rems, transparent_black,
};
use gpui_component::theme::Theme;
use gpui_component::{h_flex, v_flex};

use super::CalibrationTile;
use super::fit::{FitColors, FitFocus, FitView};
use super::keys::Viewport;
use crate::core::fitmodel::{ParamRow, RowKind};

/// The body width, in rems, at which the chart and the pane show side by
/// side: the pane's width plus enough chart for its curves to read.
pub const FIT_MIN_W_REM: f32 = 44.0;

/// The pane's width in rems: a tenor, a muted filter value and a value
/// chip on one row at the pane's type size.
pub const PANE_W_REM: f32 = 18.0;

/// The element names of one parameter row, prepared with the rows so
/// paint formats nothing per frame.
pub(super) struct RowIds {
    id: ElementId,
    /// The knot's tenor, as the row shows it.
    name: SharedString,
    /// `calibration-param-{tile}-{name}`: the row.
    selector: SharedString,
    /// `calibration-param-chip-{tile}-{name}`: its value chip.
    chip: SharedString,
}

/// One pane row as paint reads it: a parameter with its names and its
/// index among the parameters, the hairline, or a read-only stat.
pub(super) enum PaneRow {
    Param {
        row: ParamRow,
        index: usize,
        ids: RowIds,
    },
    Separator,
    Stat {
        name: SharedString,
        value: SharedString,
    },
}

/// The pane's rows as last prepared, with the fit version they came from:
/// rebuilt when the version moves (a draft edit, a result, a reload), not
/// per frame. `steppable` says whether the chips step: only once the
/// stage has a filter to draft from.
#[derive(Default)]
pub(super) struct PaneRows {
    version: Option<u64>,
    rows: Vec<PaneRow>,
    steppable: bool,
}

impl PaneRows {
    fn prepare(tile: u64, rows: Vec<ParamRow>, steppable: bool, version: u64) -> PaneRows {
        let rows = rows
            .into_iter()
            .map(|row| match row.kind {
                RowKind::Param { index } => {
                    let ids = RowIds {
                        id: ElementId::Name(
                            format!("calibration-param-{tile}-{}", row.name).into(),
                        ),
                        name: SharedString::from(row.name.clone()),
                        selector: format!("calibration-param-{tile}-{}", row.name).into(),
                        chip: format!("calibration-param-chip-{tile}-{}", row.name).into(),
                    };
                    PaneRow::Param { row, index, ids }
                }
                RowKind::Separator => PaneRow::Separator,
                RowKind::Stat => PaneRow::Stat {
                    name: SharedString::from(row.name),
                    value: row.value,
                },
            })
            .collect();
        PaneRows {
            version: Some(version),
            rows,
            steppable,
        }
    }
}

/// The hue palette the series color is read from, with the theme colors
/// it was built from: rebuilt only when they change, since building one
/// converts and bisects.
pub(super) struct FitPalette {
    key: [Hsla; 7],
    palette: HuePalette,
}

/// The theme colors a [`HuePalette`] is built from.
fn palette_key(theme: &Theme) -> [Hsla; 7] {
    [
        theme.chart_1,
        theme.chart_2,
        theme.chart_3,
        theme.chart_4,
        theme.chart_5,
        theme.background,
        theme.foreground,
    ]
}

impl CalibrationTile {
    /// The chart's colors on `theme`: the series in the hue palette's
    /// color for the stage's position among the pipeline's fit stages
    /// (the first fit the theme's first chart hue, the next a golden angle
    /// on, as the vol slice colors its expiries), the draft in the ring,
    /// the production curve and the residuals muted.
    fn fit_colors(&mut self, theme: &Theme) -> FitColors {
        let key = palette_key(theme);
        let hue = self.fit_view().map(|v| v.hue).unwrap_or(0);
        if self.fit_palette.as_ref().is_some_and(|p| p.key != key) {
            self.fit_palette = None;
        }
        let palette = &self
            .fit_palette
            .get_or_insert_with(|| FitPalette {
                key,
                palette: HuePalette::from_theme(
                    [key[0], key[1], key[2], key[3], key[4]],
                    key[5],
                    key[6],
                ),
            })
            .palette;
        FitColors {
            color: palette.color(hue),
            ring: theme.ring,
            muted: theme.muted_foreground,
        }
    }

    /// The pane's rows brought up to the fit version, if they are behind.
    fn prepare_pane_rows(&mut self, cx: &App) {
        let version = self.fit_version;
        let Some(v) = self.fit_view() else {
            return;
        };
        if v.rows.version == Some(version) {
            return;
        }
        let steppable = self.filter_of(&v.stage).is_some();
        let rows = self.fit_rows(cx);
        let id = self.id.0;
        if let Some(v) = self.fit_view_mut() {
            v.rows = PaneRows::prepare(id, rows, steppable, version);
        }
    }

    /// Whether the body last measured holds the chart and the pane side
    /// by side.
    fn fit_wide(&self) -> bool {
        self.viewport.width >= FIT_MIN_W_REM * self.viewport.rem
    }

    /// The view's body: the chart and the pane, or the focused one alone
    /// in a narrow tile, over a canvas that measures the body for the
    /// next frame; a menu a right press opened hangs from the pointer.
    pub(super) fn render_fit(
        &mut self,
        tile: &Entity<Self>,
        theme: &Theme,
        window: &Window,
        cx: &App,
    ) -> Div {
        let id = self.id.0;
        let colors = self.fit_colors(theme);
        let (model, legend) = self.fit_prepared(colors);
        self.prepare_pane_rows(cx);
        let wide = self.fit_wide();
        let rem = window.rem_size();
        let measure = self.measuring_canvas(tile);
        let mut body = h_flex()
            .relative()
            .flex_1()
            .min_h_0()
            .w_full()
            .items_stretch()
            .overflow_hidden()
            .debug_selector(move || format!("calibration-fit-{id}"))
            .on_mouse_down(MouseButton::Right, {
                let tile = tile.clone();
                move |event: &MouseDownEvent, _, cx| {
                    tile.update(cx, |t, cx| t.body_right_pressed(event, cx));
                }
            })
            .child(measure);
        if let Some(v) = self.fit_view() {
            let pane_focused = v.focus == FitFocus::Pane;
            if wide || !pane_focused {
                body = body.child(self.render_fit_chart(
                    v,
                    model,
                    legend,
                    wide && !pane_focused,
                    rem,
                    theme,
                ));
            }
            if wide || pane_focused {
                body = body.child(self.render_fit_pane(tile, v, wide && pane_focused, theme));
            }
        }
        if let Some((at, menu)) = self.render_pointer_menu(tile, cx)
            && let Some(origin) = self.body_origin.get()
        {
            body = body.child(
                div()
                    .absolute()
                    .left(at.x - origin.x)
                    .top(at.y - origin.y)
                    .child(menu),
            );
        }
        body
    }

    /// The canvas that records where the body is (for the pointer menu)
    /// and measures it: a changed size is handed to the tile after this
    /// draw, as the graph's canvas does, so the next frame paints to it.
    fn measuring_canvas(&self, tile: &Entity<Self>) -> impl IntoElement {
        let known = self.viewport;
        let weak: WeakEntity<Self> = tile.downgrade();
        let origin_cell = Rc::clone(&self.body_origin);
        canvas(
            move |bounds, window, cx| {
                origin_cell.set(Some(bounds.origin));
                let measured = Viewport {
                    width: bounds.size.width.as_f32(),
                    height: bounds.size.height.as_f32(),
                    rem: window.rem_size().as_f32(),
                };
                // A notify made during a draw is dropped: applied after.
                if measured != known {
                    let weak = weak.clone();
                    cx.defer(move |cx| {
                        let _ = weak.update(cx, |t, cx| t.viewport_measured(measured, cx));
                    });
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .inset_0()
    }

    /// The chart over its whole x range (no zoom, no drag: the element's
    /// hover tooltip is the one gesture), the legend in its top-right
    /// corner, and a ring when it is the focused side of a wide body. The
    /// element's id is the tile's, one chart per tile, so its path caches
    /// live across stages; the selector names the stage.
    fn render_fit_chart(
        &self,
        v: &FitView,
        model: Arc<XyModel>,
        legend: Rc<Vec<(SharedString, Hsla)>>,
        focused: bool,
        rem: Pixels,
        theme: &Theme,
    ) -> Div {
        let id = self.id.0;
        let selector = v.chart_selector.clone();
        let view = View::full(model.full());
        div()
            .relative()
            .flex_1()
            .min_w_0()
            .h_full()
            .border_1()
            .border_color(if focused {
                theme.ring
            } else {
                transparent_black()
            })
            .debug_selector(move || selector.to_string())
            .child(XyElement::new(
                model,
                view,
                rem.as_f32(),
                ElementId::NamedInteger(SharedString::new_static("calibration-fit"), id),
            ))
            .child(
                h_flex()
                    .absolute()
                    .top_1()
                    .right_2()
                    .gap_2()
                    .items_center()
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .debug_selector(move || format!("calibration-fit-legend-{id}"))
                    .children(legend.iter().map(|(label, color)| {
                        h_flex()
                            .gap_1()
                            .items_center()
                            .child(div().size_2().rounded_full().bg(*color))
                            .child(label.clone())
                    })),
            )
    }

    /// The pane: a parameter row per knot, the hairline, the stats. Its
    /// left edge is a hairline, the ring when it is the focused side of a
    /// wide body. It scrolls when the tile is too short for its rows, on
    /// the view's handle, which a cursor move points at the cursor's row
    /// (`FitView::pane_scroll`). The chips' pointer states are derived
    /// once per paint, not per row.
    fn render_fit_pane(
        &self,
        tile: &Entity<Self>,
        v: &FitView,
        focused: bool,
        theme: &Theme,
    ) -> gpui::Stateful<Div> {
        let id = self.id.0;
        let chip_states = control::paint(
            theme,
            control::Rest::Filled(theme.muted),
            theme.background,
            theme.muted_foreground,
        );
        let cursor = v.cursor;
        let steppable = v.rows.steppable;
        v_flex()
            .id(ElementId::NamedInteger(
                SharedString::new_static("calibration-fit-pane"),
                id,
            ))
            .flex_none()
            .w(rems(PANE_W_REM))
            .h_full()
            .min_h_0()
            .overflow_x_hidden()
            .overflow_y_scroll()
            .track_scroll(&v.pane_scroll)
            .py_1()
            .border_l_1()
            .border_color(if focused { theme.ring } else { theme.border })
            .debug_selector(move || format!("calibration-fit-pane-{id}"))
            .children(v.rows.rows.iter().map(|r| {
                match r {
                    PaneRow::Param { row, index, ids } => render_param_row(
                        row,
                        ids,
                        *index,
                        ParamHooks {
                            tile,
                            tile_id: id,
                            cursor: *index == cursor,
                            steppable,
                            chip_states,
                        },
                        theme,
                    )
                    .into_any_element(),
                    PaneRow::Separator => div()
                        .mx_2()
                        .my_1()
                        .border_t_1()
                        .border_color(theme.border)
                        .into_any_element(),
                    PaneRow::Stat { name, value } => h_flex()
                        .items_center()
                        .gap_2()
                        .px_2()
                        .py_0p5()
                        .text_xs()
                        .text_color(theme.muted_foreground)
                        .child(div().flex_1().min_w_0().truncate().child(name.clone()))
                        .child(
                            div()
                                .flex_none()
                                .font_family(fonts::MONO)
                                .child(value.clone()),
                        )
                        .into_any_element(),
                }
            }))
    }
}

/// What a parameter row's paint needs beyond the row: the tile its routes
/// update, whether it is the cursor's, whether its chip steps, and the
/// chips' shared pointer states.
struct ParamHooks<'a> {
    tile: &'a Entity<CalibrationTile>,
    tile_id: u64,
    cursor: bool,
    steppable: bool,
    chip_states: control::ControlPaint,
}

/// One parameter row: the tenor in mono, the filter's value muted when the
/// draft moved it, the value as a chip. The cursor's row takes
/// `list_active` and carries the cursor marker on its name. A left press
/// is the cursor (a second, `i`); it propagates, so the shell's tile-focus
/// press still arrives. The chip's press is `l` (`h` with shift) for this
/// row and stops at the chip; without a filter the chip is inert and the
/// press falls to the row.
fn render_param_row(
    row: &ParamRow,
    ids: &RowIds,
    index: usize,
    hooks: ParamHooks<'_>,
    theme: &Theme,
) -> gpui::Stateful<Div> {
    let ParamHooks {
        tile,
        tile_id,
        cursor,
        steppable,
        chip_states,
    } = hooks;
    let selector = ids.selector.clone();
    let on_step: Option<StepHandler> = steppable.then(|| {
        let tile = tile.clone();
        Rc::new(move |forward: bool, _: &mut Window, cx: &mut App| {
            tile.update(cx, |t, cx| t.param_chip_stepped(index, forward, cx));
        }) as StepHandler
    });
    h_flex()
        .id(ids.id.clone())
        .items_center()
        .gap_2()
        .px_2()
        .py_0p5()
        .when(cursor, |el| el.bg(theme.list_active))
        .debug_selector(move || selector.to_string())
        .on_mouse_down(MouseButton::Left, {
            let tile = tile.clone();
            move |event: &MouseDownEvent, window, cx| {
                tile.update(cx, |t, cx| t.param_row_pressed(index, event, window, cx));
            }
        })
        .child(
            div()
                .flex_1()
                .min_w_0()
                .font_family(fonts::MONO)
                .text_sm()
                .text_color(theme.foreground)
                .truncate()
                .when(cursor, |el| {
                    el.debug_selector(move || format!("calibration-param-cursor-{tile_id}"))
                })
                .child(ids.name.clone()),
        )
        .when_some(row.filter_value.clone(), |el, filter| {
            el.child(
                div()
                    .flex_none()
                    .font_family(fonts::MONO)
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .child(filter),
            )
        })
        .child(value_chip(
            row.value.to_string(),
            ids.chip.to_string(),
            theme.muted_foreground,
            theme.muted,
            theme.radius,
            chip_states,
            on_step,
        ))
}
