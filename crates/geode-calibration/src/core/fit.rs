//! The fit view's editable draft: a `kalman_fit` stage's parameters as the
//! trader has moved them off the filter's, with the steps a key takes,
//! the undo stack behind them, and the table the session saves them as.
//! The draft is the source of truth for what the view evaluates and
//! publishes; the evaluated curve a draft paints is the engine's answer to
//! it, never kept here. Pure: the tile owns the draft and asks the engine.

use geode_core::calibration::{Pipeline, StageKind, StageName};
use toml::{Table, Value};

/// One basis point: what `h`/`l` move a rate parameter by. The knots
/// basis's parameters are rates, so one step is the smallest change a
/// desk quotes in.
pub const STEP_BP: f64 = 1.0e-4;

/// Edits `u` can walk back. A held `l` key repeats some thirty times a
/// second; this keeps about two seconds of a hold, enough that an
/// overshoot comes back without the undo stack growing with the session.
pub const UNDO_DEPTH: usize = 64;

/// Two parameters closer than this are the same parameter: a step down
/// after a step up lands exactly where it started only up to floating
/// rounding, and a draft that only moved and came back does not differ.
/// The pane's rows use the same tolerance to decide which parameter shows
/// the filter's value beside the draft's.
pub(crate) const SAME: f64 = 1e-12;

/// A stage's parameters as edited, with the states before each edit.
#[derive(Debug, Clone, PartialEq)]
pub struct Draft {
    pub stage: StageName,
    pub params: Vec<f64>,
    /// The parameters before each edit, oldest first, at most
    /// `UNDO_DEPTH` deep. Not saved: a restored draft starts clean.
    undo: Vec<Vec<f64>>,
}

impl Draft {
    /// A draft at the filter's own parameters, with nothing to undo.
    pub fn from_filter(stage: &str, filter: &[f64]) -> Draft {
        Draft {
            stage: stage.to_string(),
            params: filter.to_vec(),
            undo: Vec::new(),
        }
    }

    /// Move parameter `i` by `steps` basis points. `false`, and no edit,
    /// when `i` names no parameter.
    pub fn step(&mut self, i: usize, steps: i64) -> bool {
        if i >= self.params.len() {
            return false;
        }
        self.remember();
        self.params[i] += steps as f64 * STEP_BP;
        true
    }

    /// Set parameter `i` to a typed value. `false`, and no edit, when `i`
    /// names no parameter.
    pub fn set(&mut self, i: usize, value: f64) -> bool {
        if i >= self.params.len() {
            return false;
        }
        self.remember();
        self.params[i] = value;
        true
    }

    /// Walk back the latest edit. `false` when there is none.
    pub fn undo(&mut self) -> bool {
        match self.undo.pop() {
            Some(params) => {
                self.params = params;
                true
            }
            None => false,
        }
    }

    /// Whether any parameter sits away from the filter's. A different
    /// count differs: the filter has moved under the draft.
    pub fn differs_from(&self, filter: &[f64]) -> bool {
        self.params.len() != filter.len()
            || self
                .params
                .iter()
                .zip(filter)
                .any(|(d, f)| (d - f).abs() > SAME)
    }

    /// `{ stage = "...", params = [..] }`, what the session saves.
    pub fn to_table(&self) -> Table {
        let mut table = Table::new();
        table.insert("stage".into(), Value::String(self.stage.clone()));
        table.insert(
            "params".into(),
            Value::Array(self.params.iter().map(|p| Value::Float(*p)).collect()),
        );
        table
    }

    /// The draft a session table saved, with nothing to undo. `None`
    /// unless `stage` is a string and `params` an array of floats: a
    /// table of another shape is not read halfway.
    pub fn from_table(t: &Table) -> Option<Draft> {
        let stage = t.get("stage")?.as_str()?;
        let params = t
            .get("params")?
            .as_array()?
            .iter()
            .map(Value::as_float)
            .collect::<Option<Vec<f64>>>()?;
        Some(Draft::from_filter(stage, &params))
    }

    fn remember(&mut self) {
        if self.undo.len() == UNDO_DEPTH {
            self.undo.remove(0);
        }
        self.undo.push(self.params.clone());
    }
}

/// A typed rate: `1.25%` and `125bp` are both `0.0125`, as is the plain
/// ratio `0.0125`. Anything else, a non-finite number included, is
/// refused with the text named.
pub fn parse_value(text: &str) -> Result<f64, String> {
    let refuse = || format!("{text:?} is not a rate");
    let trimmed = text.trim();
    let (number, scale) = if let Some(number) = trimmed.strip_suffix('%') {
        (number, 100.0)
    } else if let Some(number) = trimmed.strip_suffix("bp") {
        (number, 10_000.0)
    } else {
        (trimmed, 1.0)
    };
    let number = number.trim();
    // `f64::from_str` reads `nan`, `inf` and `infinity`; a rate is a
    // finite number written as one, so only digits, a sign and a point
    // reach the parser.
    if number.is_empty()
        || !number
            .chars()
            .all(|c| c.is_ascii_digit() || matches!(c, '.' | '-' | '+'))
    {
        return Err(refuse());
    }
    let value: f64 = number.parse().map_err(|_| refuse())?;
    if !value.is_finite() {
        return Err(refuse());
    }
    Ok(value / scale)
}

/// A rate as the pane shows it: a percent to two decimals, `1.25%`.
pub fn format_rate(v: f64) -> String {
    format!("{:.2}%", v * 100.0)
}

/// The pipeline's `kalman_fit` stages in document order: what `]` and `[`
/// cycle through.
pub fn fit_stages(pipeline: &Pipeline) -> Vec<StageName> {
    pipeline
        .stages
        .iter()
        .filter(|s| matches!(s.kind, StageKind::KalmanFit { .. }))
        .map(|s| s.name.clone())
        .collect()
}

/// The fit stage after (`forward`) or before `from`, wrapping at either
/// end. A `from` that is not a fit stage lands on the first; `None` only
/// when the pipeline has no fit stage.
pub fn next_fit(pipeline: &Pipeline, from: &str, forward: bool) -> Option<StageName> {
    let stages = fit_stages(pipeline);
    let n = stages.len();
    let here = stages.iter().position(|s| s == from);
    let next = match (here, forward) {
        (None, _) => 0,
        (Some(i), true) => (i + 1) % n,
        (Some(i), false) => (i + n - 1) % n,
    };
    stages.into_iter().nth(next)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::testing::builtin_pipeline;

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-12
    }

    #[test]
    fn a_draft_steps_by_one_bp_and_ten_and_undoes_in_order() {
        let mut d = Draft::from_filter("repo_fit", &[0.01, 0.02]);
        assert_eq!(d.stage, "repo_fit");
        assert!(!d.undo(), "a fresh draft has nothing to undo");
        assert!(d.step(0, 1));
        assert!(close(d.params[0], 0.0101), "{}", d.params[0]);
        assert!(d.step(1, 10));
        assert!(close(d.params[1], 0.021), "{}", d.params[1]);
        assert!(d.step(1, -10));
        assert!(close(d.params[1], 0.02), "{}", d.params[1]);
        assert!(!d.step(2, 1), "out of range steps nothing");
        assert!(d.set(1, 0.03));
        assert!(close(d.params[1], 0.03));
        assert!(!d.set(7, 0.03));
        // Undo walks back in order: the set, the step down, the ten up,
        // the one up, then nothing.
        assert!(d.undo());
        assert!(close(d.params[1], 0.02));
        assert!(d.undo());
        assert!(close(d.params[1], 0.021));
        assert!(d.undo());
        assert!(close(d.params[1], 0.02));
        assert!(d.undo());
        assert!(close(d.params[0], 0.01));
        assert!(!d.undo());
        assert!(close(d.params[0], 0.01) && close(d.params[1], 0.02));
        // The undo stack is bounded: the oldest edits fall off.
        let mut d = Draft::from_filter("repo_fit", &[0.0]);
        for _ in 0..(UNDO_DEPTH + 10) {
            assert!(d.step(0, 1));
        }
        let mut undone = 0;
        while d.undo() {
            undone += 1;
        }
        assert_eq!(undone, UNDO_DEPTH);
        assert!(close(d.params[0], 10.0 * STEP_BP), "{}", d.params[0]);
    }

    #[test]
    fn a_draft_differs_only_when_a_parameter_moved() {
        let filter = [0.01, 0.02, 0.03];
        let mut d = Draft::from_filter("repo_fit", &filter);
        assert!(!d.differs_from(&filter));
        assert!(d.step(1, 1));
        assert!(d.differs_from(&filter));
        assert!(d.step(1, -1));
        assert!(!d.differs_from(&filter), "back where it started");
        assert!(d.set(2, 0.03 + 1e-13));
        assert!(!d.differs_from(&filter), "within the tolerance");
        assert!(d.set(2, 0.03 + 1e-11));
        assert!(d.differs_from(&filter));
        assert!(
            d.differs_from(&filter[..2]),
            "a different knot count differs"
        );
    }

    #[test]
    fn a_draft_round_trips_through_its_session_table_and_refuses_bad_shapes() {
        let mut d = Draft::from_filter("repo_fit", &[0.01, 0.02]);
        assert!(d.step(0, 3));
        let t = d.to_table();
        assert_eq!(t.get("stage").and_then(|v| v.as_str()), Some("repo_fit"));
        let params = t
            .get("params")
            .and_then(|v| v.as_array())
            .expect("an array");
        assert_eq!(params.len(), 2);
        assert!(params.iter().all(|v| v.is_float()));
        let back = Draft::from_table(&t).expect("round trip");
        assert_eq!(back.stage, "repo_fit");
        assert_eq!(back.params, d.params);
        assert!(!back.clone().undo(), "the undo stack is not saved");

        let table = |s: &str| -> toml::Table { toml::from_str(s).unwrap() };
        assert!(
            Draft::from_table(&table("params = [0.01]")).is_none(),
            "no stage"
        );
        assert!(
            Draft::from_table(&table("stage = 3\nparams = [0.01]")).is_none(),
            "stage is not a string"
        );
        assert!(
            Draft::from_table(&table("stage = \"repo_fit\"\nparams = 0.01")).is_none(),
            "params is not an array"
        );
        assert!(
            Draft::from_table(&table("stage = \"repo_fit\"\nparams = [0.01, \"x\"]")).is_none(),
            "a non-float element"
        );
        assert!(
            Draft::from_table(&table("stage = \"repo_fit\"\nparams = [1, 2]")).is_none(),
            "integers are not floats"
        );
        assert!(
            Draft::from_table(&table("stage = \"repo_fit\"")).is_none(),
            "no params"
        );
    }

    #[test]
    fn parse_value_reads_percent_bp_and_plain_and_refuses_text() {
        assert!(close(parse_value("1.25%").unwrap(), 0.0125));
        assert!(close(parse_value(" 1.25 % ").unwrap(), 0.0125));
        assert!(close(parse_value("125bp").unwrap(), 0.0125));
        assert!(close(parse_value("125 bp").unwrap(), 0.0125));
        assert!(close(parse_value("0.0125").unwrap(), 0.0125));
        assert!(close(parse_value("-2bp").unwrap(), -0.0002));
        assert_eq!(parse_value("abc"), Err("\"abc\" is not a rate".to_string()));
        assert_eq!(parse_value(""), Err("\"\" is not a rate".to_string()));
        assert_eq!(
            parse_value("1.2.3%"),
            Err("\"1.2.3%\" is not a rate".to_string())
        );
        assert_eq!(parse_value("nan"), Err("\"nan\" is not a rate".to_string()));
        assert_eq!(
            parse_value("inf%"),
            Err("\"inf%\" is not a rate".to_string())
        );
        assert_eq!(format_rate(0.0125), "1.25%");
        assert_eq!(format_rate(0.012_549), "1.25%");
        assert_eq!(format_rate(-0.0002), "-0.02%");
        assert_eq!(format_rate(0.0), "0.00%");
    }

    #[test]
    fn fit_stages_and_next_fit_walk_the_pipeline_and_wrap() {
        let pipeline = builtin_pipeline();
        assert_eq!(fit_stages(&pipeline), vec!["repo_fit", "box_fit"]);
        assert_eq!(
            next_fit(&pipeline, "repo_fit", true).as_deref(),
            Some("box_fit")
        );
        assert_eq!(
            next_fit(&pipeline, "box_fit", true).as_deref(),
            Some("repo_fit")
        );
        assert_eq!(
            next_fit(&pipeline, "repo_fit", false).as_deref(),
            Some("box_fit")
        );
        assert_eq!(
            next_fit(&pipeline, "box_fit", false).as_deref(),
            Some("repo_fit")
        );
        // A stage that is not a fit stage (or no longer exists) lands on
        // the first fit stage.
        assert_eq!(
            next_fit(&pipeline, "implied_rates", true).as_deref(),
            Some("repo_fit")
        );
        assert_eq!(
            next_fit(&pipeline, "gone", false).as_deref(),
            Some("repo_fit")
        );
        let mut none = pipeline.clone();
        none.stages
            .retain(|s| !matches!(s.kind, StageKind::KalmanFit { .. }));
        assert!(fit_stages(&none).is_empty());
        assert_eq!(next_fit(&none, "repo_fit", true), None);
    }
}
