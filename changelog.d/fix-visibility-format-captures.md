### Fixed

- `cargo fallow check` no longer reports `dead-public` for an item that only
  the inline arguments of a format string use, as in
  `format!("{label:>width$}")`. A string in macro tokens now counts the names
  that it captures.
