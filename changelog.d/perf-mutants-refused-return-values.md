### Performance

- `cargo fallow mutation` no longer rebuilds a `return-value` mutant when the
  schema build shows that the return type has no `Default`. The mutant gets
  `compile_error` at once.
