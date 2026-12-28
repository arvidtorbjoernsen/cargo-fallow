### Changed

- `cargo fallow mutants` makes two mutants of most arithmetic and bitwise operators
  where it made one: `a * b` becomes `a / b` and `a + b`. A run with
  `--fail-on-survivors` can fail on a new survivor. The ids of the other mutants do
  not change.
