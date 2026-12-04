# Contable

Contable is a Rust tool for inspecting Concar DBF schemas. It outputs field
metadata as CSV; it does not yet convert records or implement accounting.

```sh
cargo install --path .
```

```sh
contable inventory /path/to/Concar80 > schema.csv
```

- Reads table and field metadata without modifying the source files.
