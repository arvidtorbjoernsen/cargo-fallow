### Fixed

- The coverage map of `cargo fallow mutants` gives the profile of a test that
  starts a binary with an empty environment to that test. Before, a test that
  ran at the same time could take the profile, and a mutant that the test that
  started the binary kills could survive.
