# Contable

Contable is a Rust tool for inspecting Concar DBF schemas and exporting records
to CSV. It does not yet implement accounting.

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
