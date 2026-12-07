### Changed

- A mutant with a timeout, a runtime error or a flaky result no longer makes
  the kill matrix incomplete when the run knows the tests that ran with the
  mutant. These tests are inconclusive: they are not candidates, and the
  removal proposal keeps them.
