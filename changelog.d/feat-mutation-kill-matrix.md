### Added

- `cargo fallow mutants --kill-matrix` runs each test that the coverage map
  selects for a mutant to its end and records each test that kills the mutant.
  Each row of the report gets `killers`, and the report gets `kill_matrix`: the
  kills and unique kills of each test, and the redundant test candidates, the
  tests with kills and no unique kill. An incomplete matrix gives no candidate.
  Thanks @arvidtorbjoernsen for the contribution.
