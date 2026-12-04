# Contable

Contable is a Rust port of the Concar accounting software, under development.
It uses CSV for accounting data and Typst for reports. Its current journal
checks and account totals cover only part of the original system.

```sh
cargo install --path .
```

```sh
contable journal-check journal.csv accounts.csv
```

- Check voucher balances and summarize account movements.
- Import Concar account codes, names and types and preserve legacy DBF data.
- Generate a chart of accounts with Typst.

See the [workflows](docs/workflows.md) for CSV formats and migration commands,
and the [architecture](docs/architecture.md) for the code map.
