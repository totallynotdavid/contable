# Maintain Table General rows

```sh
contable tablas-generales listar CTG.csv 94 > table-94-full.csv
contable tablas-generales consultar CTG.csv 94 RVEN > entry.csv
# Edit entry.csv and keep its TCOD and TCLAVE values.
contable tablas-generales modificar CTG.csv 94 RVEN entry.csv \
  > CTG-next.csv
```

`listar` writes the selected active rows with the original CTG columns. The
lookup writes one matching row with its header:

```csv
TCOD,TCLAVE,TDESCRI
94,RVEN,Receivables
```

An exported CTG file may have more columns. `consultar` preserves its full
header and row.

Use `-` or omit the table code to list every active row. `emitir` remains the
short `table,code,name` catalog used by reports:

```sh
contable tablas-generales emitir CTG.csv 94 > table-94.csv
```

Add a row by copying an existing row from the same table, changing its key and
table-specific values, then passing it as the one-row entry file:

```sh
contable tablas-generales agregar CTG.csv ENTRY.csv > CTG-next.csv
```

The entry file must keep the full CTG header and column order. `TCOD` and
`TCLAVE` identify a row. `agregar` rejects an existing active key, and lookup
or edit fails when a key matches multiple active rows. `modificar` keeps the
selected identity. `eliminar` removes the selected active row.
Mutation commands write a complete replacement CSV to standard output and
keep the source row order. They preserve existing deleted rows and unknown
table-specific columns; the selected row is removed by `eliminar`. `listar` and
`consultar` emit active rows only.

These commands edit raw rows without applying each table's legacy defaults or
field-specific validation. Use a dedicated workflow when one exists, such as
the Table 02, 05, 26, 42, or 91 maintenance commands. Screen behavior and exact
legacy validation remain unverified.
