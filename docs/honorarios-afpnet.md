# Export independent honorarios to AFP Net

The legacy CTCUAFP01 screen maintains monthly independent-worker contribution
rows. Maintain the replacement rows in CSV:

```sh
contable honorarios afpnet inicializar > afpnet.csv
```

The row key is the `period` and `employee_code`. Add one row per worker and
period:

```csv
period,employee_code,afp,cuspp,document_type,document_number,paternal_surname,maternal_surname,names,remuneration,voluntary_with_pension,voluntary_without_pension,employer_contribution
201408,10092715383,HA,451QEWQ485,5,25724195,POSTIGO,SAAVEDRA,HERNAN,1000.00,0.00,0.00,0.00
```

Amounts are non-negative values from 0 through 9,999,999.99 with at most two
decimal places. Text fields must fit the legacy field widths when encoded as
Windows-1252. `afp` accepts `HA`, `HO`, `NV`, `IN`, `PR`, or `RI`. `document_type`
preserves the one-digit legacy Table 06 code, including `5` for DNI in the
supplied example.

Review and maintain the monthly rows with CSV commands:

```sh
contable honorarios afpnet listar afpnet.csv 201408
contable honorarios afpnet consultar afpnet.csv 201408 10092715383
contable honorarios afpnet agregar afpnet.csv ENTRY.csv > afpnet-next.csv
contable honorarios afpnet modificar afpnet.csv 201408 10092715383 ENTRY.csv \
  > afpnet-next.csv
contable honorarios afpnet eliminar afpnet.csv 201408 10092715383 \
  > afpnet-next.csv
```

`ENTRY.csv` has the same header and one row. Review the output before replacing
the source CSV.

Generate the selected period in an existing output directory:

```sh
mkdir -p output
contable honorarios afpnet generar 201408 20435412311 afpnet.csv output
```

The command creates `AFP_20435412311M_201408.txt` and refuses to overwrite an
existing file. Rows sort by employee code, matching the recovered legacy index
`period + employee_code`.

The SQL menu's `CTCUAFP1` entry uses the same CSV workflow through the
`ctcuafp1` command. The selected-period CSV replaces the workbook data view.
Use Typst when a printable review is useful:

```sh
contable ctcuafp1 listar afpnet.csv 201408 > afpnet-201408.csv
typst compile --root / --input data=afpnet-201408.csv --input period=201408 \
  reports/ctcuafp01.typ afpnet-201408.pdf
```

The report checks the CSV schema, period, and amount fields before rendering.
It shows each worker's contribution values. Its layout does not claim parity
with the legacy Excel sheet. SQL data loading remains unported.

Each text line uses the legacy independent-worker layout shown on p.26 of the
2015 *Manual de Usuario: Pensiones Honorarios*. It contains 137 bytes before
the line ending:

| Positions | Field | Encoding |
| --- | --- | --- |
| 1–5 | Sequence | Five digits, zero-padded |
| 6–17 | CUSPP | 12 Windows-1252 bytes, right-padded with spaces |
| 18 | Document type | One legacy digit |
| 19–38 | Document number | 20 bytes, right-padded with spaces |
| 39–58 | Paternal surname | 20 bytes, right-padded with spaces |
| 59–78 | Maternal surname | 20 bytes, right-padded with spaces |
| 79–98 | Names | 20 bytes, right-padded with spaces |
| 99–107 | Remuneration | 9 digits, zero-padded; cents have no decimal point |
| 108–116 | Voluntary contribution with pension purpose | 9 digits, zero-padded |
| 117–125 | Voluntary contribution without pension purpose | 9 digits, zero-padded |
| 126–134 | Employer contribution | 9 digits, zero-padded |
| 135 | Worker type | `I` (independent) |
| 136–137 | AFP | Two-character AFP code |

The file uses Windows-1252 and CRLF line endings to match the legacy export.
The command exports the maintained values; it does not calculate contributions
from honorarios receipts or infer them from `PLANILLA.DBF`. AFP Net acceptance
of this historical layout remains unverified against a populated legacy file
and the target importer.
