### Fixed

- A `cfg` rule of `cargo fallow boundaries` now reports a path through a
  module that each build compiles, for example `crate::m::f` when only `f`
  has a `cfg`. A run with `--fail-on-violations` can fail on a new finding.
- A `cfg` rule no longer reports a path to a name that an `extern` block or
  an import that is not `pub` gives in the build.
