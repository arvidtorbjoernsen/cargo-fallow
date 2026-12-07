//! The mutants with no complete list of killers. A test that ran with such a
//! mutant can hold its only kill, so it is no candidate, and the proposal keeps
//! it. A mutant runs only the tests that the coverage map selects for it, so a test
//! that did not run with it holds none of its kills. When the run knows the tests
//! of each such mutant, only those tests are in doubt. A mutant with each test, or
//! one that comes from the journal, a mutant that did not run, and one excluded by
//! `--exclude`, leave the whole matrix incomplete.

use std::collections::BTreeSet;

use crate::mutation::report::MutantRow;
use crate::mutation::status::Status;

/// The statuses with no complete list of killers, with singular and plural
/// reason text.
pub const UNDECIDED: [(Status, &str, &str); 5] = [
    (Status::Timeout, "timed out", "timed out"),
    (
        Status::RuntimeError,
        "had a runtime error",
        "had a runtime error",
    ),
    (Status::Flaky, "was flaky", "were flaky"),
    (Status::Pending, "did not run", "did not run"),
    (Status::Excluded, "was excluded", "were excluded"),
];

/// The statuses whose doubt the tests of the mutant bound: the mutant ran.
pub const PER_TEST: [Status; 3] = [Status::Timeout, Status::RuntimeError, Status::Flaky];

/// What the undecided mutants of a run leave in doubt.
#[derive(Debug, Default)]
pub struct Doubt {
    /// Why the whole matrix is incomplete.
    pub reasons: Vec<String>,
    /// The undecided mutants whose tests the run knows, in words.
    pub bounded: Vec<String>,
    /// The tests that ran with those mutants.
    pub tests: BTreeSet<String>,
}

/// The doubt of `rows`.
pub fn of(rows: &[MutantRow]) -> Doubt {
    let mut doubt = Doubt::default();
    for (status, singular, plural) in UNDECIDED {
        let (mut bounded, mut whole) = (0, 0);
        for row in rows.iter().filter(|row| row.status == status) {
            match &row.covering {
                Some(tests) if PER_TEST.contains(&status) => {
                    bounded += 1;
                    doubt.tests.extend(tests.iter().cloned());
                }
                _ => whole += 1,
            }
        }
        if whole > 0 {
            doubt.reasons.push(reason(whole, singular, plural));
        }
        if bounded > 0 {
            doubt.bounded.push(reason(bounded, singular, plural));
        }
    }
    doubt
}

/// `count` mutants and their reason, in the singular or the plural.
fn reason(count: usize, singular: &str, plural: &str) -> String {
    let words = if count == 1 { singular } else { plural };
    format!("{count} {} {words}", noun(count))
}

/// The noun of `count` mutants.
pub const fn noun(count: usize) -> &'static str {
    if count == 1 { "mutant" } else { "mutants" }
}

/// The tests that ran with a mutant, as the kill matrix names them: the nextest
/// tests of its filter and `doctests`. `None` when each nextest test ran.
pub fn covering(tests: Option<&[String]>, doctests: &[String]) -> Option<Vec<String>> {
    let nextest = tests?.iter().map(|name| name.replace('$', " "));
    Some(nextest.chain(doctests.iter().cloned()).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_undecided_mutant_covers_its_filter_and_the_doctests() {
        let doctests = ["src/lib.rs - f".to_owned()];
        let filter = ["p::b$one".to_owned()];
        assert_eq!(
            covering(Some(&filter), &doctests),
            Some(vec!["p::b one".to_owned(), "src/lib.rs - f".to_owned()])
        );
        assert_eq!(covering(None, &doctests), None, "each test ran");
    }
}
