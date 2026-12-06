//! The removal proposal of a complete kill matrix: one set of tests to remove
//! together, so that the kept tests still kill each killed mutant.
//!
//! A candidate has no unique kill, but two candidates with equal kill sets cover
//! each other: the removal of both removes the last test of their mutants. The
//! proposal picks the tests to keep instead. The tests that `--keep` names stay
//! first. Then a greedy set cover adds the test that kills the most mutants that no
//! kept test kills, until the kept tests kill each mutant, and a last pass removes
//! a picked test whose kills the other kept tests have. The result is small, not
//! the smallest set. Each test to remove names the kept tests that kill its mutants.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use super::MatrixTest;

/// One test that the proposal removes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct Removal {
    /// The test, as `killed_by` names it.
    pub test: String,
    /// The kept tests that kill the mutants of this test, sorted by name.
    pub covered_by: Vec<String>,
}

/// The tests to keep and the tests to remove together.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct Proposal {
    /// The tests with kills that the proposal keeps, sorted by name.
    pub keep: Vec<String>,
    /// The tests with kills that the proposal removes, sorted by name.
    pub remove: Vec<Removal>,
    /// The `--keep` values that match no test with kills.
    pub unmatched_pins: Vec<String>,
    /// The baseline time of the kept tests together, in milliseconds. Absent when
    /// a kept test has no time, or none is kept.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keep_ms: Option<u64>,
    /// The baseline time of the tests to remove together, in milliseconds. Absent
    /// when a test to remove has no time, or none is removed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remove_ms: Option<u64>,
}

/// The proposal for `tests`. A test whose name contains a value of `pins` stays.
pub fn of(tests: &[MatrixTest], pins: &[String]) -> Proposal {
    let kills: Vec<BTreeSet<&str>> = tests
        .iter()
        .map(|test| test.kills.iter().map(String::as_str).collect())
        .collect();
    let pinned: Vec<bool> = tests
        .iter()
        .map(|test| pins.iter().any(|pin| test.test.contains(pin.as_str())))
        .collect();
    let universe: BTreeSet<&str> = kills.iter().flatten().copied().collect();
    let mut kept: BTreeSet<usize> = (0..tests.len()).filter(|&i| pinned[i]).collect();
    let mut covered: BTreeSet<&str> = kept.iter().flat_map(|&i| &kills[i]).copied().collect();
    while covered != universe {
        // The first test with the largest gain, so the order of names breaks a tie.
        let Some(best) = (0..tests.len())
            .filter(|i| !kept.contains(i))
            .map(|i| (kills[i].difference(&covered).count(), i))
            .filter(|&(gain, _)| gain > 0)
            .max_by_key(|&(gain, i)| (gain, std::cmp::Reverse(i)))
            .map(|(_, i)| i)
        else {
            break;
        };
        kept.insert(best);
        covered.extend(&kills[best]);
    }
    // A later pick can make an earlier pick redundant.
    for i in kept.clone().into_iter().rev() {
        if pinned[i] {
            continue;
        }
        let others: BTreeSet<&str> = kept
            .iter()
            .filter(|&&j| j != i)
            .flat_map(|&j| &kills[j])
            .copied()
            .collect();
        if kills[i].is_subset(&others) {
            kept.remove(&i);
        }
    }
    let removed: Vec<usize> = (0..tests.len()).filter(|i| !kept.contains(i)).collect();
    // An empty side has no time, so the proposal of a report with no time gains no field.
    let total = |picked: &mut dyn Iterator<Item = &usize>| {
        let times: Option<Vec<u64>> = picked.map(|&i| tests[i].time_ms).collect();
        times
            .filter(|times| !times.is_empty())
            .map(|times| times.iter().sum())
    };
    Proposal {
        keep: kept.iter().map(|&i| tests[i].test.clone()).collect(),
        remove: removed
            .iter()
            .map(|&i| Removal {
                test: tests[i].test.clone(),
                covered_by: kept
                    .iter()
                    .filter(|&&j| !kills[i].is_disjoint(&kills[j]))
                    .map(|&j| tests[j].test.clone())
                    .collect(),
            })
            .collect(),
        unmatched_pins: pins
            .iter()
            .filter(|pin| !tests.iter().any(|test| test.test.contains(pin.as_str())))
            .cloned()
            .collect(),
        keep_ms: total(&mut kept.iter()),
        remove_ms: total(&mut removed.iter()),
    }
}

// The replay's tests make their matrix with `test` and `names` of these tests.
#[cfg(test)]
pub(super) mod tests;
