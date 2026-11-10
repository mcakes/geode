//! The `.` action menu's rows, prepared from the tile's state as
//! `geode_tile::menu` rows over action ids. Each row names the action its
//! key dispatches, hints that key (resolved against the live keymap by the
//! menu door), and carries the reason it cannot be picked now. A pick
//! re-enters the tile's dispatch on the row's id, so a row, its key and the
//! palette take one path.

use geode_shell::actions::ActionId;
use geode_tile::menu::{ActionRow, Hint, Row};
use gpui::SharedString;

/// The shell action that opens the cursor's stage in the object dialog's
/// Edit screen: `enter`'s binding and the `Open stage` row's pick, which
/// the tile hands to the shell through the frame since the action is the
/// shell's, not the tile's.
pub const OPEN_STAGE: &str = "config::calibration";

/// `Run from here`, `Open stage`, `Connect…`, `Disconnect…` and `Delete
/// stage` with no cursor: there is no stage to act on.
pub const NO_CURSOR: &str = "no stage under the cursor";

/// Any run or publish with no pipeline shown.
pub const NO_PIPELINE: &str = "no pipeline";

/// What the rows are built from, read from the tile when the menu opens
/// and whenever the tile changes under an open menu.
pub struct MenuInputs<'a> {
    pub cursor: Option<&'a str>,
    /// Whether a pipeline is shown.
    pub pipeline: bool,
    /// Whether `p` would ask now, else the refusal it would give: the row
    /// and the key say the same words.
    pub publish: Result<(), String>,
    /// Whether `s` could seed now (the fit view open on a draft, the user
    /// lane free), else why not.
    pub seed: Result<(), String>,
}

fn row(id: &'static str, title: &'static str) -> ActionRow<ActionId> {
    ActionRow::new(ActionId(id.to_string()), SharedString::new_static(title)).hint(Hint::chord(id))
}

/// The rows, in fixed order: the runs, the publish and the seed, then the
/// editors.
pub fn rows(i: &MenuInputs) -> Vec<Row<ActionId>> {
    let pipeline = if i.pipeline {
        Ok(())
    } else {
        Err(SharedString::new_static(NO_PIPELINE))
    };
    let from_here = match (i.pipeline, i.cursor) {
        (false, _) => Err(SharedString::new_static(NO_PIPELINE)),
        (true, None) => Err(SharedString::new_static(NO_CURSOR)),
        (true, Some(_)) => Ok(()),
    };
    vec![
        Row::Action(row("calibration::run_from", "Run from here").enabled(from_here.clone())),
        Row::Action(row("calibration::run_all", "Run all").enabled(pipeline.clone())),
        Row::Separator,
        Row::Action(
            row("calibration::publish", "Publish")
                .enabled(i.publish.clone().map_err(SharedString::from)),
        ),
        // The fit view's verb: live only there, over a draft.
        Row::Action(
            row("calibration::seed", "Seed\u{2026}")
                .enabled(i.seed.clone().map_err(SharedString::from)),
        ),
        Row::Separator,
        // The same condition as `Run from here`: a stage under the cursor.
        // The picker a row opens says, as a notice, when that stage has
        // nothing to connect or disconnect.
        Row::Action(row(OPEN_STAGE, "Open stage").enabled(from_here.clone())),
        Row::Action(row("calibration::connect", "Connect\u{2026}").enabled(from_here.clone())),
        Row::Action(
            row("calibration::disconnect", "Disconnect\u{2026}").enabled(from_here.clone()),
        ),
        // A new stage needs only a pipeline to belong to.
        Row::Action(row("calibration::add", "Add stage\u{2026}").enabled(pipeline)),
        Row::Action(row("calibration::delete", "Delete stage").enabled(from_here)),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(rows: &[Row<ActionId>]) -> Vec<&str> {
        rows.iter()
            .filter_map(Row::action)
            .map(|a| a.pick().0.as_str())
            .collect()
    }

    fn find<'a>(rows: &'a [Row<ActionId>], id: &str) -> &'a ActionRow<ActionId> {
        rows.iter()
            .filter_map(Row::action)
            .find(|a| a.pick().0 == id)
            .unwrap_or_else(|| panic!("{id} has a row"))
    }

    #[test]
    fn the_rows_name_every_verb_in_order_with_its_state() {
        let rows = rows(&MenuInputs {
            cursor: Some("parity"),
            pipeline: true,
            publish: Ok(()),
            seed: Ok(()),
        });
        assert_eq!(
            ids(&rows),
            [
                "calibration::run_from",
                "calibration::run_all",
                "calibration::publish",
                "calibration::seed",
                OPEN_STAGE,
                "calibration::connect",
                "calibration::disconnect",
                "calibration::add",
                "calibration::delete",
            ]
        );
        // Two separators part the runs, the publish and seed, and the
        // editors.
        assert_eq!(
            rows.iter().filter(|r| !r.is_action()).count(),
            2,
            "{rows:?}"
        );
        assert_eq!(rows.len(), 11);
        for id in [
            "calibration::run_from",
            "calibration::run_all",
            "calibration::publish",
            "calibration::seed",
            OPEN_STAGE,
            "calibration::connect",
            "calibration::disconnect",
            "calibration::add",
            "calibration::delete",
        ] {
            assert!(find(&rows, id).is_enabled(), "{id}");
        }
        assert_eq!(
            find(&rows, "calibration::connect").title().as_ref(),
            "Connect\u{2026}"
        );
        assert_eq!(
            find(&rows, "calibration::delete").title().as_ref(),
            "Delete stage"
        );
        assert_eq!(
            find(&rows, "calibration::seed").title().as_ref(),
            "Seed\u{2026}"
        );
    }

    #[test]
    fn rows_that_cannot_act_now_say_why() {
        let rows = rows(&MenuInputs {
            cursor: None,
            pipeline: true,
            publish: Err("publish is held: df_monotone: 1 violation".into()),
            seed: Err("open a fit stage and edit a parameter".into()),
        });
        assert_eq!(
            find(&rows, "calibration::seed")
                .reason()
                .map(|r| r.as_ref()),
            Some("open a fit stage and edit a parameter")
        );
        assert_eq!(
            find(&rows, "calibration::run_from")
                .reason()
                .map(|r| r.as_ref()),
            Some(NO_CURSOR)
        );
        // The editors acting on the cursor's stage need one; a new stage
        // needs only the pipeline.
        for id in [
            OPEN_STAGE,
            "calibration::connect",
            "calibration::disconnect",
            "calibration::delete",
        ] {
            assert_eq!(
                find(&rows, id).reason().map(|r| r.as_ref()),
                Some(NO_CURSOR),
                "{id}"
            );
        }
        assert!(find(&rows, "calibration::add").is_enabled());
        assert!(find(&rows, "calibration::run_all").is_enabled());
        assert_eq!(
            find(&rows, "calibration::publish")
                .reason()
                .map(|r| r.as_ref()),
            Some("publish is held: df_monotone: 1 violation")
        );
        let none = super::rows(&MenuInputs {
            cursor: Some("parity"),
            pipeline: false,
            publish: Err(NO_PIPELINE.into()),
            seed: Err(NO_PIPELINE.into()),
        });
        for id in [
            "calibration::run_from",
            "calibration::run_all",
            "calibration::publish",
            OPEN_STAGE,
            "calibration::connect",
            "calibration::disconnect",
            "calibration::add",
            "calibration::delete",
        ] {
            assert_eq!(
                find(&none, id).reason().map(|r| r.as_ref()),
                Some(NO_PIPELINE),
                "{id}"
            );
        }
    }
}
