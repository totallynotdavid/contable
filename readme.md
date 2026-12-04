# Contable

Contable is a Rust tool for inspecting Concar DBF schemas and exporting records
to CSV, checking voucher balances, and generating a chart of accounts with Typst.

```sh
cargo install --path .
```

```sh
contable inventory /path/to/Concar80 > schema.csv
```

- Reads table and field metadata without modifying the source files.

Export one table using its character encoding:

```sh
contable export cp1252 /path/to/Concar80/CTTABE.DBF > table.csv
```

The export includes physical records, including deleted records marked by the
`_deleted` column. It supports character, numeric, date, and dBASE III memo
fields. Choose `cp1252` or `cp850` for each table; the supplied DBFs do not
identify their encoding. Numeric values remain text. Character field padding
and numeric and date whitespace are removed. A failed export can leave partial
CSV output, so check the command's exit status before using it.

Archive a table without choosing an encoding:

```sh
contable export-raw /path/to/Concar80/CTTABE.DBF > archive.csv
```

The archive stores hexadecimal bytes in `header`, `record`, `trailer`, and,
when present, `memo` rows. Concatenate the decoded header, records in ordinal
order, and trailer to reconstruct the DBF; the decoded memo row is the DBT.
The readable export and the raw archive serve different purposes.

Generate a chart of accounts from an exported `CPL` table with Typst:

```sh
typst compile --root / --input data=/tmp/accounts.csv --input start=101 --input end=101102 reports/plan-de-cuentas.typ /tmp/plan.pdf
```

The report excludes deleted rows and sorts account codes as text. The range is
inclusive; omit `start` or `end` for an open bound. `data` is an absolute path
under the root passed to Typst.

Check exported voucher details against an exported chart of accounts:

```sh
contable check-vouchers details.csv accounts.csv > balances.csv
```

Use a single company and accounting year in each details file. The command
excludes deleted rows, checks that each account exists, and totals `DIMPORT` by
subjournal, voucher and currency. It writes debit, credit and difference in
two-decimal units. Exit status 0 means all groups balance, 1 means at least one
does not, and 2 means the input could not be checked. The command checks neither
voucher status nor exchange conversion, tax, account settings or other posting
rules. An empty details file is not considered a successful check.

Summarize movements from the same inputs:

```sh
contable account-totals details.csv accounts.csv > movements.csv
```

The summary groups the supplied lines by account and currency after checking
that each voucher balances. Net movement is debit less credit. It does not add
opening balances or determine which vouchers are posted.
