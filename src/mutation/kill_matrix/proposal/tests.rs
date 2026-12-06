use super::*;

pub fn test(name: &str, kills: &[&str]) -> MatrixTest {
    MatrixTest {
        test: name.to_owned(),
        kills: kills.iter().map(|id| (*id).to_owned()).collect(),
        unique_kills: Vec::new(),
        time_ms: None,
    }
}

fn timed(name: &str, kills: &[&str], ms: u64) -> MatrixTest {
    MatrixTest {
        time_ms: Some(ms),
        ..test(name, kills)
    }
}

fn removal(name: &str, covered_by: &[&str]) -> Removal {
    Removal {
        test: name.to_owned(),
        covered_by: covered_by.iter().map(|test| (*test).to_owned()).collect(),
    }
}

pub fn names(tests: &[&str]) -> Vec<String> {
    tests.iter().map(|test| (*test).to_owned()).collect()
}

#[test]
fn equal_kill_sets_remove_one_of_the_two() {
    let proposal = of(&[test("a", &["m1", "m2"]), test("b", &["m1", "m2"])], &[]);
    assert_eq!(proposal.keep, names(&["a"]));
    assert_eq!(proposal.remove, vec![removal("b", &["a"])]);
}

#[test]
fn the_kept_tests_kill_each_mutant() {
    let proposal = of(
        &[
            test("a", &["m1", "m2"]),
            test("b", &["m2", "m3"]),
            test("c", &["m1"]),
            test("d", &["m3"]),
        ],
        &[],
    );
    assert_eq!(proposal.keep, names(&["a", "b"]));
    assert_eq!(
        proposal.remove,
        vec![removal("c", &["a"]), removal("d", &["b"])]
    );
}

#[test]
fn a_later_pick_makes_an_earlier_pick_redundant() {
    // The cover picks `a` first, for its 4 mutants; `b` and `c` then kill each of them.
    let proposal = of(
        &[
            test("a", &["m1", "m2", "m3", "m4"]),
            test("b", &["m1", "m2", "m5"]),
            test("c", &["m3", "m4", "m6"]),
        ],
        &[],
    );
    assert_eq!(proposal.keep, names(&["b", "c"]));
    assert_eq!(proposal.remove, vec![removal("a", &["b", "c"])]);
}

#[test]
fn a_pin_keeps_its_tests() {
    let tests = [test("p::b a", &["m1"]), test("p::b b", &["m1"])];
    let proposal = of(&tests, &names(&["b b"]));
    assert_eq!(proposal.keep, names(&["p::b b"]));
    assert_eq!(proposal.remove, vec![removal("p::b a", &["p::b b"])]);
    let both = of(&tests, &names(&["p::b"]));
    assert_eq!(both.keep, names(&["p::b a", "p::b b"]));
    assert!(both.remove.is_empty());
}

#[test]
fn a_pin_that_matches_no_test_is_named() {
    let proposal = of(&[test("a", &["m1"])], &names(&["a", "zz"]));
    assert_eq!(proposal.keep, names(&["a"]));
    assert_eq!(proposal.unmatched_pins, names(&["zz"]));
}

#[test]
fn each_side_has_its_time_when_each_test_has_one() {
    let tests = [
        timed("e2e", &["m1", "m2", "m3"], 900),
        timed("u1", &["m1"], 1),
        timed("u2", &["m2"], 2),
        test("u3", &["m3"]),
    ];
    let proposal = of(&tests, &[]);
    assert_eq!(proposal.keep, names(&["e2e"]));
    assert_eq!((proposal.keep_ms, proposal.remove_ms), (Some(900), None));
    // An empty side has no time.
    let alone = of(&[timed("a", &["m1"], 5)], &[]);
    assert_eq!((alone.keep_ms, alone.remove_ms), (Some(5), None));
    let untimed = of(&[test("a", &["m1"])], &[]);
    assert_eq!((untimed.keep_ms, untimed.remove_ms), (None, None));
}
