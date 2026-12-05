### Added

- `cargo fallow mutants` makes mutants of kinds that cargo-mutants makes and it
  did not: return values for a reference, an array and `impl Iterator`, a guard
  in a match with no catch-all arm, a deleted field of a struct expression with
  a base, and the operators in the body of a closure in a `const` or a
  `static`.

### Fixed

- `cargo fallow mutants` no longer reads an arm `x @ pat` as a catch-all. A
  match whose only other catch-all is such an arm no longer gets deleted arms
  that do not compile.
