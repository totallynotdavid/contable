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

- Enter vouchers, check each currency independently, and summarize movements.
- Emit cumulative account balances through a consolidated month.
- Maintain bank account records in CSV and validate their chart accounts.
- Import Concar charts of accounts and preserve legacy DBF data.
- Generate a chart of accounts with Typst.

See the [workflows](docs/workflows.md) for CSV formats and migration commands,
and the [architecture](docs/architecture.md) for the code map.
The [legacy binary analysis](docs/legacy-binary-analysis.md) records recovered
source modules and dependencies, plus the limits of the current decompilation.
