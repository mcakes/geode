//! The fit view's prepared models: the xy chart a `kalman_fit` stage
//! paints (its input points, the filter's curve, the draft's, the
//! production curve and the residuals under them) and the parameter and
//! statistic rows beside it. Built once per change to the results, the
//! draft, the production document or the residual toggle, never per
//! frame; paint reads them and formats nothing. Theme-free: the tile
//! passes the three colors the slots take.

use std::sync::Arc;

use chrono::{DateTime, Utc};
use geode_chart::Axis;
use geode_chart::xy::{SlotKind, Style, XAxis, XFormat, XyModel, XySlot, YFormat};
use geode_core::calibration::{Fit, Stage, StageKind, TermPoints};
use geode_core::clock::Clock;
use geode_core::document::{Column, DocumentRows};
use geode_tile::rows::GridRow;
use gpui::{Hsla, SharedString};

use super::fit::{Draft, SAME, format_rate};

/// The upper pane's share of the chart while the residuals show: enough
/// below for the residuals to read as a strip with their own zero, while
/// the curves keep most of the height.
pub const SPLIT: f32 = 0.72;

/// The value a row shows when it has none: no fit has run yet.
const DASH: &str = "—";

/// The fit stage's name for a row no key stops on, between the parameters
/// and the stats. A `GridRow` name must be unique among its rows; no knot
/// tenor formats to this.
const SEPARATOR: &str = "separator";

/// A knots basis's parameters are the curve's values at its knots, so
/// the engine names each after its tenor to two decimals; a stage that
/// has not run yet names its rows the same way from its own knots, and
/// the rows keep their names when the filter arrives.
fn knot_name(tenor: f64) -> String {
    format!("{tenor:.2}")
}

/// Everything the chart and the legend are built from.
#[derive(Debug, Clone, Copy)]
pub struct FitInput<'a> {
    pub stage: &'a Stage,
    /// The stage's last run: the filter's curve.
    pub filter: Option<&'a Fit>,
    /// The engine's evaluation of the draft's parameters.
    pub draft: Option<&'a Fit>,
    /// The stage's input: the term points it fits.
    pub points: Option<&'a TermPoints>,
    /// The production curve: a `rate_curve` document keyed
    /// `[underlying, series]`, axis `tenor`, value `value`.
    pub prod: Option<&'a DocumentRows>,
    /// Whether the residual pane shows.
    pub residuals: bool,
    /// The series color: the points and the filter's curve.
    pub color: Hsla,
    /// The draft's curve.
    pub ring: Hsla,
    /// The production curve, the residuals and the legend's `no prod
    /// curve`.
    pub muted: Hsla,
    pub version: u64,
}

/// The series a fit stage fits; empty for a stage of another kind.
fn series_of(stage: &Stage) -> &str {
    match &stage.kind {
        StageKind::KalmanFit { series, .. } => series,
        _ => "",
    }
}

/// The production curve's tenors and values, when the document carries a
/// `tenor` axis and a `value` column of numbers. A document missing
/// either is no curve, not an error: the chart paints without it and the
/// legend says so.
fn prod_curve(doc: &DocumentRows) -> Option<(Vec<f64>, Vec<f64>)> {
    let column = |columns: &[(String, Column)], name: &str| -> Option<Vec<f64>> {
        columns.iter().find_map(|(n, c)| match c {
            Column::F64(v) if n == name => Some(v.clone()),
            _ => None,
        })
    };
    Some((column(&doc.axes, "tenor")?, column(&doc.values, "value")?))
}

/// `ys` read at `x` between the two knots of `xs` (ascending) around it.
/// `NaN` outside `[first, last]` or for an empty curve: the chart paints
/// a `NaN` as a gap, so a point past the curve's end shows no residual
/// rather than one against an extrapolation nobody fitted.
fn interpolate(xs: &[f64], ys: &[f64], x: f64) -> f64 {
    let n = xs.len().min(ys.len());
    if n == 0 || !(xs[0]..=xs[n - 1]).contains(&x) {
        return f64::NAN;
    }
    let i = xs[..n].partition_point(|k| *k < x);
    if xs[i] == x {
        return ys[i];
    }
    let (x0, x1) = (xs[i - 1], xs[i]);
    ys[i - 1] + (ys[i] - ys[i - 1]) * (x - x0) / (x1 - x0)
}

/// The residuals of the `series` points against the filter's curve: each
/// point's tenor and its mid less the curve read linearly at that tenor,
/// `NaN` where the tenor lies outside the curve. Empty when the points
/// carry no such series.
pub fn residuals(points: &TermPoints, series: &str, filter: &Fit) -> (Vec<f64>, Vec<f64>) {
    let Some(s) = points.series.iter().find(|s| s.name == series) else {
        return (Vec::new(), Vec::new());
    };
    let n = points.tenors.len().min(s.mid.len());
    let tenors = points.tenors[..n].to_vec();
    let values = tenors
        .iter()
        .zip(&s.mid[..n])
        .map(|(t, mid)| mid - interpolate(&filter.tenors, &filter.values, *t))
        .collect();
    (tenors, values)
}

/// The slots in the chart's order, each with the number that names its
/// role: 1 the points, 2 the filter, 3 the draft, 4 the production curve,
/// 5 the residuals. A slot whose data is absent is left out rather than
/// painted empty, so the numbers can skip.
fn slots(input: &FitInput<'_>) -> Vec<XySlot> {
    let series = series_of(input.stage);
    let mut slots = Vec::with_capacity(5);
    let line = |number, label: &str, color, style, xs: &[f64], ys: &[f64]| XySlot {
        number,
        label: SharedString::from(label.to_string()),
        color,
        axis: Axis::Left,
        visible: true,
        style,
        kind: SlotKind::Line {
            xs: xs.to_vec(),
            ys: ys.to_vec(),
            fill: false,
        },
    };
    // The points of the stage's series: both the points slot and the
    // residuals read them, so points that lack the series give neither
    // (residuals over no points would be an empty strip under a label).
    let series_points = input
        .points
        .and_then(|p| p.series.iter().find(|s| s.name == series).map(|s| (p, s)));
    if let Some((points, s)) = series_points {
        slots.push(XySlot {
            number: 1,
            label: SharedString::from(series.to_string()),
            color: input.color,
            axis: Axis::Left,
            visible: true,
            style: Style::Solid,
            kind: SlotKind::Points {
                xs: points.tenors.clone(),
                mid: s.mid.clone(),
                lo: s.lo.clone(),
                hi: s.hi.clone(),
            },
        });
    }
    if let Some(filter) = input.filter {
        slots.push(line(
            2,
            "filter",
            input.color,
            Style::Solid,
            &filter.tenors,
            &filter.values,
        ));
    }
    if let Some(draft) = input.draft {
        slots.push(line(
            3,
            "draft",
            input.ring,
            Style::Dashed,
            &draft.tenors,
            &draft.values,
        ));
    }
    if let Some((tenors, values)) = input.prod.and_then(prod_curve) {
        slots.push(line(4, "prod", input.muted, Style::Solid, &tenors, &values));
    }
    if let (Some((points, _)), Some(filter)) = (series_points, input.filter) {
        let (xs, mid) = residuals(points, series, filter);
        slots.push(XySlot {
            number: 5,
            label: SharedString::from("residual"),
            color: input.muted,
            axis: Axis::BottomLeft,
            visible: input.residuals,
            style: Style::Solid,
            kind: SlotKind::Points {
                xs,
                lo: mid.clone(),
                hi: mid.clone(),
                mid,
            },
        });
    }
    slots
}

/// The chart: tenors to two decimals along x, rates as percents on the
/// left axes, the residual pane open to `SPLIT` while the residuals show
/// and closed (`split = 1.0`) while they are hidden.
pub fn chart(input: &FitInput<'_>) -> Arc<XyModel> {
    XyModel::new(
        input.version,
        XAxis {
            format: XFormat::Fixed(2),
            reversed: false,
        },
        [
            YFormat::Percent,
            YFormat::Plain,
            YFormat::Percent,
            YFormat::Plain,
        ],
        if input.residuals { SPLIT } else { 1.0 },
        slots(input),
    )
}

/// The legend: each visible slot's label in its color, in slot order,
/// then `no prod curve` in `muted` when there is no production curve to
/// compare against, so its absence is named rather than guessed from a
/// missing line.
pub fn legend(input: &FitInput<'_>) -> Vec<(SharedString, Hsla)> {
    let mut entries: Vec<(SharedString, Hsla)> = slots(input)
        .into_iter()
        .filter(|s| s.visible)
        .map(|s| (s.label, s.color))
        .collect();
    if input.prod.and_then(prod_curve).is_none() {
        entries.push((SharedString::from("no prod curve"), input.muted));
    }
    entries
}

/// What a pane row is: a parameter the cursor stops on, the line between
/// the parameters and the stats, or a read-only stat.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowKind {
    Param { index: usize },
    Separator,
    Stat,
}

/// One row of the pane.
#[derive(Debug, Clone, PartialEq)]
pub struct ParamRow {
    /// The knot tenor (`0.25`), the stat's name, or `separator`.
    pub name: String,
    /// The draft's value when there is a draft, else the filter's; a dash
    /// without either. A stat's formatted value.
    pub value: SharedString,
    /// The filter's value, shown muted beside the draft's, only on a
    /// parameter row whose draft value differs from the filter's.
    pub filter_value: Option<SharedString>,
    pub kind: RowKind,
}

impl GridRow for ParamRow {
    fn name(&self) -> &str {
        &self.name
    }

    /// `/` searches the name and the shown value.
    fn narrow_fields(&self) -> Vec<&str> {
        vec![&self.name, &self.value]
    }
}

/// Basis points to one decimal, as the stats read.
fn bp(v: f64) -> String {
    format!("{:.1}bp", v * 10_000.0)
}

/// The pane's rows: one parameter per knot, named by the filter's
/// parameter names when it has run and by the stage's knots before, then
/// the separator, then `rmse`, `max residual` (with its tenor),
/// `innovation` and `last run` (`HH:MM:SS` through `clock`, from the
/// stage's `ran_at`, trailing `· seeded HH:MM:SS` while the filter is a
/// seed's). Every value is a dash without a filter, except a parameter
/// the draft holds a value for.
pub fn rows(
    stage: &Stage,
    filter: Option<&Fit>,
    draft: Option<&Draft>,
    ran_at: Option<DateTime<Utc>>,
    seeded_at: Option<DateTime<Utc>>,
    clock: &Clock,
) -> Vec<ParamRow> {
    let names: Vec<String> = match (filter, &stage.kind) {
        (Some(fit), _) => fit.params.iter().map(|(name, _)| name.clone()).collect(),
        (None, StageKind::KalmanFit { knots, .. }) => {
            knots.iter().copied().map(knot_name).collect()
        }
        (None, _) => Vec::new(),
    };
    let mut rows = Vec::with_capacity(names.len() + 5);
    for (index, name) in names.into_iter().enumerate() {
        let filter_value = filter.and_then(|f| f.params.get(index)).map(|(_, v)| *v);
        let draft_value = draft.and_then(|d| d.params.get(index)).copied();
        let shown = draft_value.or(filter_value);
        // The filter's value stands beside the draft's only where the
        // draft moved it, by the draft's own notion of moved.
        let moved_from = match (draft_value, filter_value) {
            (Some(d), Some(f)) if (d - f).abs() > SAME => Some(format_rate(f).into()),
            _ => None,
        };
        rows.push(ParamRow {
            name,
            value: shown.map_or(SharedString::from(DASH), |v| format_rate(v).into()),
            filter_value: moved_from,
            kind: RowKind::Param { index },
        });
    }
    rows.push(ParamRow {
        name: SEPARATOR.to_string(),
        value: SharedString::default(),
        filter_value: None,
        kind: RowKind::Separator,
    });
    let stats = filter.map(|f| &f.stats);
    let stat = |name: &str, value: Option<String>| ParamRow {
        name: name.to_string(),
        value: value.map_or(SharedString::from(DASH), SharedString::from),
        filter_value: None,
        kind: RowKind::Stat,
    };
    rows.push(stat("rmse", stats.map(|s| bp(s.rmse))));
    rows.push(stat(
        "max residual",
        stats.map(|s| format!("{} @ {:.2}y", bp(s.max_residual), s.max_residual_tenor)),
    ));
    rows.push(stat("innovation", stats.map(|s| bp(s.innovation))));
    let last_run = stats.and(ran_at).map(|t| match seeded_at {
        Some(seeded) => format!("{} \u{b7} seeded {}", clock.hms(t), clock.hms(seeded)),
        None => clock.hms(t),
    });
    rows.push(stat("last run", last_run));
    rows
}

/// The indices of the rows the cursor stops on: the parameters.
pub fn cursor_targets(rows: &[ParamRow]) -> Vec<usize> {
    rows.iter()
        .enumerate()
        .filter(|(_, r)| matches!(r.kind, RowKind::Param { .. }))
        .map(|(i, _)| i)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::fit::Draft;
    use crate::core::testing::builtin_pipeline;
    use chrono::{TimeZone, Utc};
    use geode_chart::core::linear::XFormat;
    use geode_core::calibration::{FitStats, Pipeline, Series, Stage};
    use geode_core::clock::Clock;
    use geode_core::document::Column;
    use gpui::hsla;

    const KNOTS: [f64; 6] = [0.25, 0.5, 1.0, 2.0, 3.0, 5.0];

    fn fit_stage(pipeline: &Pipeline) -> &Stage {
        pipeline.stage("repo_fit").expect("the builtin repo fit")
    }

    /// A flat curve at `level` on the knot grid, named as the engine names
    /// a knots basis.
    fn flat_fit(level: f64) -> Fit {
        Fit {
            series: "repo".into(),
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

    fn points(tenors: &[f64], level: f64) -> TermPoints {
        TermPoints {
            tenors: tenors.to_vec(),
            series: vec![
                Series {
                    name: "box".into(),
                    mid: vec![0.0; tenors.len()],
                    lo: vec![0.0; tenors.len()],
                    hi: vec![0.0; tenors.len()],
                },
                Series {
                    name: "repo".into(),
                    mid: vec![level; tenors.len()],
                    lo: vec![level - 0.0005; tenors.len()],
                    hi: vec![level + 0.0005; tenors.len()],
                },
            ],
        }
    }

    fn prod_rows() -> DocumentRows {
        DocumentRows {
            key: vec!["SPX".into(), "repo".into()],
            attributes: Vec::new(),
            axes: vec![("tenor".into(), Column::F64(vec![0.5, 1.0, 2.0]))],
            values: vec![("value".into(), Column::F64(vec![0.0105, 0.0106, 0.0107]))],
        }
    }

    fn colors() -> (Hsla, Hsla, Hsla) {
        (
            hsla(0.6, 0.7, 0.5, 1.0),
            hsla(0.1, 0.8, 0.5, 1.0),
            hsla(0.0, 0.0, 0.5, 1.0),
        )
    }

    #[test]
    fn the_chart_has_the_five_slots_in_order_with_their_styles_and_axes() {
        let pipeline = builtin_pipeline();
        let filter = flat_fit(0.01);
        let draft = flat_fit(0.0102);
        let pts = points(&[0.5, 1.0, 2.0], 0.011);
        let prod = prod_rows();
        let (color, ring, muted) = colors();
        let input = FitInput {
            stage: fit_stage(&pipeline),
            filter: Some(&filter),
            draft: Some(&draft),
            points: Some(&pts),
            prod: Some(&prod),
            residuals: true,
            color,
            ring,
            muted,
            version: 7,
        };
        let model = chart(&input);
        assert_eq!(model.version, 7);
        assert_eq!(model.x.format, XFormat::Fixed(2));
        assert!(!model.x.reversed);
        assert_eq!(
            model.y_format,
            [
                YFormat::Percent,
                YFormat::Plain,
                YFormat::Percent,
                YFormat::Plain
            ]
        );
        assert_eq!(model.split, SPLIT);
        assert_eq!(SPLIT, 0.72);
        let slots = &model.slots;
        assert_eq!(slots.len(), 5);
        let numbers: Vec<u16> = slots.iter().map(|s| s.number).collect();
        assert_eq!(numbers, [1, 2, 3, 4, 5]);
        let labels: Vec<&str> = slots.iter().map(|s| s.label.as_ref()).collect();
        assert_eq!(labels, ["repo", "filter", "draft", "prod", "residual"]);
        // Points: the series' mid, lo and hi on the upper pane.
        assert_eq!(slots[0].axis, Axis::Left);
        assert_eq!(slots[0].color, color);
        assert!(slots[0].visible);
        match &slots[0].kind {
            SlotKind::Points { xs, mid, lo, hi } => {
                assert_eq!(xs, &[0.5, 1.0, 2.0]);
                assert_eq!(mid, &[0.011, 0.011, 0.011]);
                assert_eq!(lo, &[0.011 - 0.0005; 3], "the series lows, untouched");
                assert_eq!(hi, &[0.011 + 0.0005; 3], "the series highs, untouched");
            }
            other => panic!("points slot is {other:?}"),
        }
        // Filter: a solid line in the series color.
        assert_eq!(slots[1].axis, Axis::Left);
        assert_eq!(slots[1].style, Style::Solid);
        assert_eq!(slots[1].color, color);
        assert!(slots[1].visible);
        match &slots[1].kind {
            SlotKind::Line { xs, ys, fill } => {
                assert_eq!(xs, &KNOTS.to_vec());
                assert_eq!(ys, &vec![0.01; 6]);
                assert!(!fill);
            }
            other => panic!("filter slot is {other:?}"),
        }
        // Draft: dashed in the ring color.
        assert_eq!(slots[2].axis, Axis::Left);
        assert_eq!(slots[2].style, Style::Dashed);
        assert_eq!(slots[2].color, ring);
        assert!(slots[2].visible);
        match &slots[2].kind {
            SlotKind::Line { ys, .. } => assert_eq!(ys, &vec![0.0102; 6]),
            other => panic!("draft slot is {other:?}"),
        }
        // Prod: solid, muted, read off the document's tenor axis and
        // value column.
        assert_eq!(slots[3].axis, Axis::Left);
        assert_eq!(slots[3].style, Style::Solid);
        assert_eq!(slots[3].color, muted);
        assert!(slots[3].visible);
        match &slots[3].kind {
            SlotKind::Line { xs, ys, .. } => {
                assert_eq!(xs, &[0.5, 1.0, 2.0]);
                assert_eq!(ys, &[0.0105, 0.0106, 0.0107]);
            }
            other => panic!("prod slot is {other:?}"),
        }
        // Residuals: points on the lower pane, muted, shown.
        assert_eq!(slots[4].axis, Axis::BottomLeft);
        assert_eq!(slots[4].color, muted);
        assert!(slots[4].visible);
        match &slots[4].kind {
            SlotKind::Points { xs, mid, .. } => {
                assert_eq!(xs, &[0.5, 1.0, 2.0]);
                assert_eq!(mid.len(), 3);
                assert!(mid.iter().all(|r| (r - 0.001).abs() < 1e-12), "{mid:?}");
            }
            other => panic!("residual slot is {other:?}"),
        }
        let shown = legend(&input);
        let entries: Vec<(&str, Hsla)> = shown.iter().map(|(l, c)| (l.as_ref(), *c)).collect();
        assert_eq!(
            entries,
            [
                ("repo", color),
                ("filter", color),
                ("draft", ring),
                ("prod", muted),
                ("residual", muted),
            ]
        );
    }

    #[test]
    fn a_missing_prod_curve_drops_its_slot_and_the_legend_says_so() {
        let pipeline = builtin_pipeline();
        let filter = flat_fit(0.01);
        let pts = points(&[0.5, 1.0], 0.011);
        let (color, ring, muted) = colors();
        let input = FitInput {
            stage: fit_stage(&pipeline),
            filter: Some(&filter),
            draft: None,
            points: Some(&pts),
            prod: None,
            residuals: false,
            color,
            ring,
            muted,
            version: 1,
        };
        let model = chart(&input);
        let labels: Vec<&str> = model.slots.iter().map(|s| s.label.as_ref()).collect();
        assert_eq!(labels, ["repo", "filter", "residual"]);
        let numbers: Vec<u16> = model.slots.iter().map(|s| s.number).collect();
        assert_eq!(numbers, [1, 2, 5], "slot numbers name their roles");
        let shown = legend(&input);
        let entries: Vec<(&str, Hsla)> = shown.iter().map(|(l, c)| (l.as_ref(), *c)).collect();
        assert_eq!(
            entries,
            [("repo", color), ("filter", color), ("no prod curve", muted)],
            "a hidden residual slot is not listed; the missing prod curve is named"
        );
        // A document without the value column is no curve either.
        let mut prod = prod_rows();
        prod.values.clear();
        let input = FitInput {
            prod: Some(&prod),
            ..input
        };
        let model = chart(&input);
        assert!(model.slots.iter().all(|s| s.label.as_ref() != "prod"));
        assert_eq!(legend(&input).last().unwrap().0.as_ref(), "no prod curve");
        // Points that lack the stage's series give neither the points
        // slot nor the residuals over them.
        let mut other = pts.clone();
        other.series.retain(|s| s.name != "repo");
        let model = chart(&FitInput {
            points: Some(&other),
            ..input
        });
        let labels: Vec<&str> = model.slots.iter().map(|s| s.label.as_ref()).collect();
        assert_eq!(labels, ["filter"], "no points, no residual slot");
        // Without a filter there is neither a filter nor a residual slot.
        let prod = prod_rows();
        let input = FitInput {
            filter: None,
            prod: Some(&prod),
            ..input
        };
        let model = chart(&input);
        let labels: Vec<&str> = model.slots.iter().map(|s| s.label.as_ref()).collect();
        assert_eq!(labels, ["repo", "prod"]);
        assert_eq!(model.split, 1.0);
        assert!(
            legend(&input)
                .iter()
                .all(|(l, _)| l.as_ref() != "no prod curve")
        );
    }

    #[test]
    fn residuals_are_point_minus_filter_at_each_tenor() {
        let filter = flat_fit(0.01);
        let pts = points(&[0.5, 1.0, 2.5, 7.0], 0.011);
        let (tenors, values) = residuals(&pts, "repo", &filter);
        assert_eq!(tenors, [0.5, 1.0, 2.5, 7.0]);
        assert_eq!(values.len(), 4);
        for r in &values[..3] {
            assert!((r - 0.001).abs() < 1e-12, "{values:?}");
        }
        assert!(values[3].is_nan(), "past the curve's last knot: {values:?}");
        // Interpolation reads between knots: a sloped curve.
        let mut sloped = flat_fit(0.0);
        sloped.values = KNOTS.iter().map(|k| k * 0.01).collect();
        let pts = points(&[0.1, 1.5, 4.0], 0.02);
        let (_, values) = residuals(&pts, "repo", &sloped);
        assert!(values[0].is_nan(), "before the first knot: {values:?}");
        assert!((values[1] - (0.02 - 0.015)).abs() < 1e-12, "{values:?}");
        assert!((values[2] - (0.02 - 0.04)).abs() < 1e-12, "{values:?}");
        // A series the points do not carry has no residuals.
        let (tenors, values) = residuals(&pts, "div", &sloped);
        assert!(tenors.is_empty() && values.is_empty());
    }

    #[test]
    fn rows_name_knots_show_filter_values_muted_when_the_draft_differs_and_dashes_without_a_fit() {
        let pipeline = builtin_pipeline();
        let stage = fit_stage(&pipeline);
        let clock = Clock::utc();
        let ran_at = Utc.with_ymd_and_hms(2026, 11, 9, 9, 30, 15).unwrap();
        let filter = flat_fit(0.01);

        // Filter alone: the filter's values, nothing muted.
        let pane = rows(stage, Some(&filter), None, Some(ran_at), None, &clock);
        assert_eq!(pane.len(), 6 + 1 + 4);
        let names: Vec<&str> = pane.iter().map(|r| r.name()).collect();
        assert_eq!(
            names,
            [
                "0.25",
                "0.50",
                "1.00",
                "2.00",
                "3.00",
                "5.00",
                "separator",
                "rmse",
                "max residual",
                "innovation",
                "last run"
            ]
        );
        for (i, row) in pane[..6].iter().enumerate() {
            assert_eq!(row.kind, RowKind::Param { index: i });
            assert_eq!(row.value.as_ref(), "1.00%");
            assert_eq!(row.filter_value, None);
        }
        assert_eq!(pane[6].kind, RowKind::Separator);
        let stats: Vec<(&str, &str)> = pane[7..]
            .iter()
            .map(|r| (r.name(), r.value.as_ref()))
            .collect();
        assert_eq!(
            stats,
            [
                ("rmse", "2.3bp"),
                ("max residual", "5.1bp @ 2.00y"),
                ("innovation", "0.7bp"),
                ("last run", "09:30:15"),
            ]
        );
        assert!(pane[7..].iter().all(|r| r.kind == RowKind::Stat));
        assert_eq!(cursor_targets(&pane), [0, 1, 2, 3, 4, 5]);
        // `/` searches the name and the value.
        assert_eq!(pane[8].narrow_fields(), ["max residual", "5.1bp @ 2.00y"]);

        // A draft that moved one knot: that row shows the draft's value
        // and the filter's beside it; the others show nothing muted.
        let mut draft = Draft::from_filter("repo_fit", &[0.01; 6]);
        assert!(draft.step(2, 5));
        let pane = rows(
            stage,
            Some(&filter),
            Some(&draft),
            Some(ran_at),
            None,
            &clock,
        );
        assert_eq!(pane[2].value.as_ref(), "1.05%");
        assert_eq!(pane[2].filter_value.as_deref(), Some("1.00%"));
        assert_eq!(pane[1].value.as_ref(), "1.00%");
        assert_eq!(pane[1].filter_value, None);
        assert_eq!(pane[3].filter_value, None);

        // No filter yet: the knots name the rows from the stage, every
        // value is a dash, and the stats are dashes too.
        let pane = rows(stage, None, None, None, None, &clock);
        let names: Vec<&str> = pane.iter().map(|r| r.name()).collect();
        assert_eq!(names[..6], ["0.25", "0.50", "1.00", "2.00", "3.00", "5.00"]);
        assert!(
            pane[..6]
                .iter()
                .all(|r| r.value.as_ref() == "—" && r.filter_value.is_none())
        );
        assert!(pane[7..].iter().all(|r| r.value.as_ref() == "—"));
        assert_eq!(cursor_targets(&pane), [0, 1, 2, 3, 4, 5]);
        // A draft without a filter still shows its own values.
        let pane = rows(stage, None, Some(&draft), None, None, &clock);
        assert_eq!(pane[2].value.as_ref(), "1.05%");
        assert_eq!(pane[2].filter_value, None);
        // A filter that ran but has no time shows a dash for the run.
        let pane = rows(stage, Some(&filter), None, None, None, &clock);
        assert_eq!(pane[10].value.as_ref(), "—");
        // A seed's time trails the run's on the last-run row and nowhere
        // else; without a run time there is nothing to trail.
        let seeded = Utc.with_ymd_and_hms(2026, 11, 9, 9, 31, 40).unwrap();
        let pane = rows(
            stage,
            Some(&filter),
            None,
            Some(ran_at),
            Some(seeded),
            &clock,
        );
        assert_eq!(pane[10].value.as_ref(), "09:30:15 · seeded 09:31:40");
        assert_eq!(pane[7].value.as_ref(), "2.3bp");
        assert_eq!(pane[0].value.as_ref(), "1.00%");
        let pane = rows(stage, Some(&filter), None, None, Some(seeded), &clock);
        assert_eq!(pane[10].value.as_ref(), "—");
    }

    #[test]
    fn the_residual_toggle_changes_only_visibility_and_split() {
        let pipeline = builtin_pipeline();
        let filter = flat_fit(0.01);
        let draft = flat_fit(0.0102);
        let pts = points(&[0.5, 1.0, 2.0], 0.011);
        let prod = prod_rows();
        let (color, ring, muted) = colors();
        let shown = FitInput {
            stage: fit_stage(&pipeline),
            filter: Some(&filter),
            draft: Some(&draft),
            points: Some(&pts),
            prod: Some(&prod),
            residuals: true,
            color,
            ring,
            muted,
            version: 3,
        };
        let hidden = FitInput {
            residuals: false,
            ..shown
        };
        let on = chart(&shown);
        let off = chart(&hidden);
        assert_eq!(on.split, SPLIT);
        assert_eq!(off.split, 1.0);
        assert_eq!(on.slots.len(), 5);
        assert_eq!(off.slots.len(), 5);
        for (a, b) in on.slots[..4].iter().zip(&off.slots[..4]) {
            assert_eq!(a, b);
        }
        assert!(on.slots[4].visible);
        assert!(!off.slots[4].visible);
        let mut shown_residual = on.slots[4].clone();
        shown_residual.visible = false;
        assert_eq!(shown_residual, off.slots[4], "only visibility changed");
        // The legend follows the visibility.
        assert_eq!(legend(&shown).len(), 5);
        assert_eq!(legend(&hidden).len(), 4);
        assert!(
            legend(&hidden)
                .iter()
                .all(|(l, _)| l.as_ref() != "residual")
        );
    }
}
