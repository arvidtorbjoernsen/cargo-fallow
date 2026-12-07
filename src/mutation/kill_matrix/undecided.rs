//! The mutants with no complete list of killers. A test that ran with such a
//! mutant can hold its only kill, so it is no candidate.
//! A mutant runs only the tests that the coverage map selects for it, so a test
//! that did not run with it holds none of its kills. When the run knows the tests
//! of each such mutant, only those tests are in doubt. A mutant with each test, or
//! one that comes from the journal, and a mutant that did not run, leave the whole
//! matrix incomplete.

use std::collections::BTreeSet;

use crate::mutation::report::MutantRow;
use crate::mutation::status::Status;

/// The statuses with no complete list of killers, and the words of their reason.
pub const UNDECIDED: [(Status, &str); 4] = [
    (Status::Timeout, "timed out"),
    (Status::RuntimeError, "had a runtime error"),
    (Status::Flaky, "were flaky"),
    (Status::Pending, "did not run"),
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
    for (status, words) in UNDECIDED {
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
            doubt
                .reasons
                .push(format!("{whole} {} {words}", noun(whole)));
        }
        if bounded > 0 {
            doubt
                .bounded
                .push(format!("{bounded} {} {words}", noun(bounded)));
        }
    }
    doubt
}

/// The noun of `count` mutants.
pub const fn noun(count: usize) -> &'static str {
    if count == 1 { "mutant" } else { "mutants" }
}
