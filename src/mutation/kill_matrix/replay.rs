//! The removal proposal of a saved report, worked out again with other pins:
//! `cargo fallow mutants --from-report <json> --keep <test>`. It builds nothing and
//! runs no test, so a new pin needs no new run.
//!
//! The proposal reads only the tests of the matrix and their kills, and the
//! report holds each of them. So the saved report with
//! the pins of its run gives the proposal of its run. The candidates, the unique
//! kills and the status do not depend on a pin, and they stay as the run gave them.
//! The weight is the saved proposal's unless `--weight` gives another. `--weight
//! time` reads each test's baseline time; a report of a run before the times has
//! none, and it is refused rather than weighed by a guess.

use serde_json::Value;

use super::KillMatrix;
use super::proposal::Weight;

/// A saved report and its kill matrix with the proposal of the pins.
#[derive(Debug)]
pub struct Replay {
    /// The saved report, with the new matrix in `kill_matrix`.
    pub report: Value,
    /// The kill matrix with the new proposal. An incomplete matrix has none.
    pub matrix: KillMatrix,
}

/// The report in `text` with the proposal that keeps the tests `pins` names, by
/// `weight`, else by the weight of the saved proposal (`count` when it has none).
///
/// # Errors
///
/// The words of the problem when `text` is no JSON object or has no kill matrix,
/// or when `weight` is `time` and a weighed test has no time.
pub fn replay(text: &str, pins: &[String], weight: Option<Weight>) -> Result<Replay, String> {
    let mut report: Value =
        serde_json::from_str(text).map_err(|err| format!("the report is no JSON: {err}"))?;
    let saved = report
        .get_mut("kill_matrix")
        .filter(|matrix| !matrix.is_null())
        .ok_or("the report has no kill matrix: its run had no `--kill-matrix`")?;
    let matrix = serde_json::from_value::<KillMatrix>(saved.take())
        .map_err(|err| format!("cannot read the kill matrix of the report: {err}"))?;
    let weight = weight
        .or_else(|| matrix.proposal.as_ref().map(|proposal| proposal.weight))
        .unwrap_or_default();
    let matrix = matrix.with_proposal(pins, weight)?;
    *saved = serde_json::to_value(&matrix).map_err(|err| err.to_string())?;
    Ok(Replay { report, matrix })
}

#[cfg(test)]
#[expect(
    clippy::expect_used,
    reason = "a test fails loudly when its setup does not work"
)]
mod tests {
    use std::collections::BTreeMap;

    use serde_json::json;

    use super::*;
    use crate::mutation::kill_matrix::MatrixStatus;
    use crate::mutation::kill_matrix::proposal::tests::{names, test};

    fn matrix() -> KillMatrix {
        KillMatrix {
            status: MatrixStatus::Complete,
            reasons: Vec::new(),
            tests: vec![
                test("p a", &["m1", "m2"]),
                test("p b", &["m1", "m2"]),
                test("p c", &["m3"]),
            ],
            coverage_without_kills: vec!["p d".to_owned()],
            candidates: vec!["p a".to_owned(), "p b".to_owned()],
            own_lines: BTreeMap::from([("p a".to_owned(), 0)]),
            proposal: None,
        }
    }

    fn saved(matrix: &KillMatrix) -> Value {
        json!({ "kind": "mutants", "package": "p", "kill_matrix": matrix })
    }

    #[test]
    fn the_saved_report_gives_the_proposal_of_its_run() {
        for run_pins in [&[][..], &["p c"][..]] {
            let run = matrix()
                .with_proposal(&names(run_pins), Weight::Count)
                .expect("the matrix gets a proposal");
            let report = saved(&run);
            let replay =
                replay(&report.to_string(), &names(run_pins), None).expect("the report replays");
            assert_eq!(replay.matrix, run);
            assert_eq!(replay.report, report);
        }
    }

    #[test]
    fn a_pin_gives_another_proposal_and_a_pinned_run_replays_without_it() {
        let run = matrix()
            .with_proposal(&[], Weight::Count)
            .expect("the matrix gets a proposal");
        assert_eq!(
            run.proposal
                .as_ref()
                .expect("the matrix has a proposal")
                .keep,
            names(&["p a", "p c"])
        );
        let pinned =
            replay(&saved(&run).to_string(), &names(&["p b"]), None).expect("the report replays");
        let proposal = pinned
            .matrix
            .proposal
            .clone()
            .expect("the matrix has a proposal");
        assert_eq!(proposal.keep, names(&["p b", "p c"]));
        assert_eq!(
            pinned.report["kill_matrix"]["proposal"]["keep"],
            json!(["p b", "p c"])
        );
        assert_eq!(pinned.matrix.candidates, run.candidates);
        let unpinned = replay(&pinned.report.to_string(), &[], None).expect("the report replays");
        assert_eq!(unpinned.matrix, run);
    }

    #[test]
    fn a_report_with_times_replays_by_time_and_one_without_is_refused() {
        let old = saved(
            &matrix()
                .with_proposal(&[], Weight::Count)
                .expect("the matrix gets a proposal"),
        )
        .to_string();
        let err = replay(&old, &[], Some(Weight::Time)).expect_err("the report is refused");
        assert!(
            err.contains("`--weight time` needs the baseline time"),
            "{err}"
        );
        let mut timed = matrix();
        for (test, ms) in timed.tests.iter_mut().zip([40, 10, 5]) {
            test.time_ms = Some(ms);
        }
        let run = timed
            .with_proposal(&[], Weight::Count)
            .expect("the matrix gets a proposal");
        let by_time =
            replay(&saved(&run).to_string(), &[], Some(Weight::Time)).expect("the report replays");
        // With no `--weight` the report by time replays by time; a weight given wins.
        let again = replay(&by_time.report.to_string(), &[], None).expect("the report replays");
        assert_eq!(again.matrix, by_time.matrix);
        let proposal = by_time.matrix.proposal.expect("the matrix has a proposal");
        assert_eq!(proposal.keep, names(&["p b", "p c"]));
        assert_eq!((proposal.keep_ms, proposal.remove_ms), (Some(15), Some(40)));
        assert_eq!(
            by_time.report["kill_matrix"]["proposal"]["weight"],
            json!("time")
        );
        assert_eq!(
            by_time.report["kill_matrix"]["tests"][0]["time_ms"],
            json!(40)
        );
        let back = replay(&by_time.report.to_string(), &[], Some(Weight::Count))
            .expect("the report replays");
        assert_eq!(back.matrix, run);
    }

    #[test]
    fn an_incomplete_matrix_gets_no_proposal() {
        let incomplete = KillMatrix {
            status: MatrixStatus::Incomplete,
            reasons: vec!["1 mutant did not run".to_owned()],
            candidates: Vec::new(),
            ..matrix()
        };
        let replay = replay(
            &saved(&incomplete).to_string(),
            &names(&["p a"]),
            Some(Weight::Time),
        )
        .expect("the report replays");
        assert_eq!(replay.matrix.proposal, None);
        assert!(replay.report["kill_matrix"].get("proposal").is_none());
    }

    #[test]
    fn a_report_with_no_kill_matrix_is_refused() {
        let no_matrix = json!({ "kind": "mutants", "kill_matrix": null }).to_string();
        for (text, words) in [
            ("{}", "its run had no `--kill-matrix`"),
            (no_matrix.as_str(), "its run had no `--kill-matrix`"),
            ("not json", "the report is no JSON"),
            (
                r#"{"kill_matrix": {"status": "complete"}}"#,
                "cannot read the kill matrix",
            ),
        ] {
            let err = replay(text, &[], None).expect_err("the report is refused");
            assert!(err.contains(words), "{text}: {err}");
        }
    }
}
