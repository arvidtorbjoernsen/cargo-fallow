### Fixed

- `cargo fallow dead-code` reports one visibility finding for an item in a file
  that more than one target holds, for example `tests/common/mod.rs`. Before, each
  target got its own finding, and two of them could give different steps for one
  keyword. A saved baseline still matches: the id of each target hides the finding.
  `cargo fallow audit` keeps the finding `inherited` when a target is added, removed
  or renamed.
- The step of `cargo fallow dead-code` for a `pub` item is correct for each target that
  holds the file. An item that an example uses does not get `#[cfg(test)]`, and an item
  that an example re-exports with `pub use` gets no finding.
- `cargo fallow fix` leaves out one edit, not all edits, when the compiler names a file
  of a module with `#[path = "../util.rs"]`.
