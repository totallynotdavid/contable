# Workflows

Create a chart of accounts as CSV with columns `code,name,type`. Account type is
`A`, `P`, `G`, `V`, `O`, or `X`; `X` is a title account and cannot receive
journal entries. Optional columns configure `requires_cost_center`
(`true`/`false`), `registration_mode` (`M`/`A`), `debit_destination`,
`credit_destination`, `balance_level`, `annex_type`, `reference_annex_type`,
`requires_document_reference`, `requires_due_date`,
`requires_document_reference_2`, `reference_currency`, `bank_reconciliation`,
`requires_area`, `inflation_adjustment`,
`balance_sheet_format`, `income_function_format`, `income_nature_format`,
`cost_format`, `alternate_income_expenses_format`, `alternate_costs_format`,
`alternate_balance_sheet_format`, `alternate_income_function_format`,
`alternate_income_nature_format`, `requires_payment_method`, and
`tax_rate_type`. The reference switches, bank reconciliation, area, inflation
adjustment, and payment-method requirement use `S` or `N`; tax rate type is `1`
or `2`; balance level is `1`, `2`, or `3`; currency is `MN` or `US`. Use an
empty value for an unset field. Missing posting settings default to `false`,
`M`, and no destination.

Import an exported Concar chart with `contable import-accounts`. The importer
maps `PVCENCOS` to `requires_cost_center`, `PVNIVEL`, `PVANEXO`, `PVANEXO2`,
`PVDOCREF`, `PVFECVEN`, `PVDOCRE2`, `PMONREF`, `PVCONBAN`, `PVAREA`,
`PVCTAAJU`, `PFORBAL`, `PFORGYP`, `PFORGNA`, `PFORRE1`, `PFOR01`, `PFOR02`,
`PFOR03`, `PFOR04`, `PFOR05`, `PTASA`, and `PVMEDPAG` to native columns.
`PFOR03`–`PFOR05` map to alternate balance, income-by-function, and
income-by-nature formats, checked against Tables 20, 21, and 23 when configured.
The importer preserves other source fields with a `legacy_` prefix and keeps
blank or incomplete historical settings; it does not fill missing annex types
in accounts whose balance level is 2 or 3.

Import the annex types from Table 07 and the annex identities from the exported
`CTG` and `CAN` tables:

```csv
code,name
```

```sh
contable export cp1252 /data/CTG01.DBF > CTG.csv
contable anexos tipos importar CTG.csv > annex-types.csv
contable export cp1252 /data/CAN01.DBF > CAN.csv
contable anexos importar CAN.csv annex-types.csv > annexes.csv
```

Table 07 import keeps active rows where `TCOD=07`. Its blank code represents
`SIN ANEXO` and cannot be assigned to an annex record. Add a new type with
`contable anexos tipos agregar annex-types.csv CODE NAME > annex-types-new.csv`.
The manual says users can add types and should not modify existing ones; native
type editing and deletion are not implemented.

Import document types from Tables 06 and 15 in the same `CTG` export:

```sh
contable tipos-documento importar CTG.csv > document-types.csv
```

The native columns are `table,code,name,side`. Import keeps active rows where
`TCOD=06` or `TCOD=15`; document type codes are unique within each table.
Table 15 stores `D` or `H` in the last nonblank character of `TDESCRI`; the
importer separates it into `side`. Table 06 rows have an empty side. Voucher
validation uses Table 15 when the account has
`bank_reconciliation=S`, and Table 06 otherwise.

Import and maintain the Table 02 subjournal catalog from the same `CTG` export:

```sh
contable subdiarios importar CTG.csv > subjournals.csv
contable subdiarios listar subjournals.csv
contable subdiarios agregar subjournals.csv A1 "Other book" > subjournals-new.csv
contable subdiarios modificar subjournals-new.csv A1 "Updated book" \
  > subjournals-updated.csv
contable subdiarios eliminar subjournals-updated.csv journal.csv numbering.csv A1 \
  > subjournals-deleted.csv
```

The native columns are `code,name`. Import keeps active rows where `TCOD=02`
and removes DBF padding from the code and description. Codes contain one or two
letters or digits; names contain at most 60 characters. The manual reserves
`00`, `11`, `92`, `55`, `56`, and `99` for system workflows. They are imported
from the source but cannot be added, changed, or deleted. Voucher validation
recognizes those manual-listed codes as built-ins even when the exported table
omits one; the supplied export omits `92`. Import does not synthesize that row.
Deleting another subjournal is blocked while its code appears in the journal or
numbering CSV.
Voucher add, modification, and registration commands require this catalog and
reject unknown subjournal codes. Automatic numbering uses the same code length
and character rule.

Maintain voucher-number counters against the same catalog:

```sh
contable numeracion-comprobantes agregar numbering.csv subjournals.csv \
  2026-03 A1 0000 > numbering-new.csv
contable numeracion-comprobantes modificar numbering-new.csv subjournals.csv \
  2026-03 A1 0012 > numbering-updated.csv
contable numeracion-comprobantes eliminar numbering-updated.csv subjournals.csv \
  2026-03 A1 > numbering-deleted.csv
contable numeracion-comprobantes listar numbering-deleted.csv
```

Numbering rows must reference an imported or maintained subjournal code, or one
of the manual-reserved system codes. Add, modify, and delete validate every
existing counter against the catalog before writing output. Listing remains
available without the catalog so an invalid file can still be inspected.
Automatic voucher registration validates the existing counters and the assigned
subjournal against the same catalog before producing output.

Import the reconciliation categories from Table 16 in the same `CTG` export:

```sh
contable conciliacion rubros importar CTG.csv > reconciliation-categories.csv
```

The native columns are `code,name`. The import keeps nondeleted rows where
`TCOD=16` and rejects duplicate category codes. It provides the manual's fixed
category catalog; it does not assign categories to movements.

Import and maintain bank accounts from the exported `PCU` table:

```sh
contable export cp1252 /data/PCU01.DBF > PCU01.csv
contable cuentas-bancos importar PCU01.csv > bank-accounts.csv
contable cuentas-bancos listar bank-accounts.csv
```

The native columns are
`code,description,bank_name,account_number,currency,financial_entity,report_account_type,report_order,ledger_account`.
The importer maps `CT_CNUMCTA`, `CT_CDESCTA`, `CT_CCODMON`, `CT_CENTFIN`,
`CT_CTIPCTA`, and `CT_CCUENTA`. It preserves every other source column with a
`legacy_` prefix. The supplied PCU sample puts `llenar aqui numero cta` in
`CT_CNOMBAN`, so the importer does not guess which legacy fields hold the bank
name, account number, or report order. Those native columns import blank.
Complete them before using the records for cheque vouchers or reports.

Create, update, and delete bank account records by account code:

```sh
contable cuentas-bancos agregar bank-accounts.csv accounts.csv 011 \
  "Cuenta corriente soles" "Banco de Crédito" 00123456 MN 002 1 - 10401 \
  > bank-accounts-new.csv
contable cuentas-bancos modificar bank-accounts-new.csv accounts.csv 011 \
  "Cuenta corriente soles" "Banco de Crédito" 00123456 MN 002 1 - 10401 \
  > bank-accounts-updated.csv
contable cuentas-bancos eliminar bank-accounts-updated.csv 011 \
  > bank-accounts-deleted.csv
```

New and modified records require a code of one to eight letters or digits,
description, bank name, account number, currency (`MN` or `US`), financial
entity, report account type, and a posting account in the supplied chart.
Report order is optional; use `-` when it is unset. The current journal has no
bank account code field, so deletion cannot check cheque voucher references.
Commands write a new CSV and leave inputs unchanged. Imported historical rows
remain readable even when their native number or report order is blank.

Generate the bank movement report for a date and bank-code range:

```sh
contable ctbanc02 journal.csv accounts.csv bank-accounts.csv \
  2025-01-01 2025-01-31 011 099 document-date N \
  > bank-movements.csv
typst compile --root / \
  --input data=/path/to/bank-movements.csv \
  reports/ctbanc02.typ bank-movements.pdf
```

The dates are inclusive voucher dates. The bank range is inclusive and uses
the bank codes in `bank-accounts.csv`. The journal `annex` must match that bank
code, and the journal account must match its `ledger_account`. Choose
`document-date`, `document-type`, or `voucher-date` to apply the recovered
report ordering. Use `S` to include zero-value movements and `N` to omit them.
The CSV keeps each journal row's currency and amount, with debit as income and
credit as expense. It adds bank and grand totals by currency. The report
records the selected dates, bank range, order, and zero-row setting in its
criteria row, so the Typst output can show the applied filters. The report
workflow is implemented by [ctbanc02.rs](../src/contabilidad/ctbanc02.rs) and
[ctbanc02.typ](../reports/ctbanc02.typ).

Generate bank balances for a selected date and currency:

```sh
contable ctbanc01 journal.csv accounts.csv bank-accounts.csv \
  2025-01-31 MN > bank-balances.csv
typst compile --root / \
  --input data=/path/to/bank-balances.csv \
  reports/ctbanc01.typ bank-balances.pdf
```

The currency is `MN`, `US`, or `XX` for every bank-account currency. The report
matches journal rows by bank `annex`, ledger account, and the currency in the
bank registry. It calculates prior balance through the day before the selected
date, selected-day debit income and credit expense, and the resulting balance.
The CSV records the requested date and currency filter. The legacy report prints
both currency columns; Contable uses one currency per bank row. Arithmetic and
layout parity remain unverified. See
[ctbanc01.rs](../src/contabilidad/ctbanc01.rs) and
[ctbanc01.typ](../reports/ctbanc01.typ).

Register bank statement headers and movements as separate CSVs, then check
them against the bank-account and Table 15 catalogs:

```csv
bank,number,start_date,end_date,balance_date,charges,credits,opening_balance
011,000001,2024-12-31,2024-12-31,2024-12-31,,,1000.00
011,000101,2025-01-01,2025-01-31,2025-01-31,50.25,300.00,
```

```csv
bank,statement,item,date,reference,document_type,document_number,amount,situation
011,000101,1,2025-01-03,Cheque 1234,CH,1234,50.25,P
011,000101,3,2025-01-12,Depósito,EN,DEP-1,300.00,P
```

Create, modify, or remove statement movements through the native CSV workflow:

```sh
contable conciliacion estados movimientos agregar \
  bank-accounts.csv document-types.csv statements.csv statement-movements.csv \
  011 000101 2 2025-01-10 "Comisión bancaria" ND AB-1 25 \
  > statement-movements-new.csv

contable conciliacion estados movimientos modificar \
  bank-accounts.csv document-types.csv statements.csv statement-movements-new.csv \
  011 000101 2 2025-01-10 "Comisión ajustada" ND AB-1 25 \
  > statement-movements-updated.csv

contable conciliacion estados movimientos eliminar \
  bank-accounts.csv document-types.csv statements.csv statement-movements-updated.csv \
  011 000101 2 > statement-movements-without-item.csv
```

The key is `bank,statement,item`; item numbers must be positive and unique
within a statement. The command checks that the statement exists and is monthly,
the movement date is inside its period, and the document type is an accepted
Table 15 bank type. It formats amounts to two decimals and sorts by bank,
statement, then numeric item. The input files stay unchanged. Movement changes
do not change the header's charge or credit totals. Run `estados verificar`
after editing; it reports any difference until the header totals match the
movement sums.

The `situation` column uses `P` for pending and `R` for manual reconciliation.
Eight-column movement CSVs remain readable as `P`; movement maintenance writes
the current nine-column format. New movements start as `P`, and editing their
date or document fields preserves their situation. Change a movement's
situation by its bank, statement, and item key:

```sh
contable conciliacion estados movimientos situacion \
  bank-accounts.csv document-types.csv statements.csv statement-movements.csv \
  011 000101 1 R > statement-movements-manual.csv
```

Use `P` to return a movement to pending. The manual describes `R` as a movement
that cannot be matched automatically because its date or number differs from
the accounting document. Contable excludes `R` rows from automatic matching,
marks unmatched rows `REQUIERE_MANUAL`, and allows a matching row in
`manual-pairs.csv` to reconcile them. An unmatched `R` keeps that situation when
it carries into a later definitive comparison. Exact legacy state transitions
remain unverified.

Add a monthly header, adjust the January totals after adding the commission,
search or consult a header, and remove the empty February statement:

```sh
contable conciliacion estados agregar \
  bank-accounts.csv document-types.csv statements.csv statement-movements.csv \
  011 000201 2025-02-01 2025-02-28 2025-02-28 0 0 - \
  > statements-added.csv

contable conciliacion estados modificar \
  bank-accounts.csv document-types.csv statements-added.csv statement-movements-updated.csv \
  011 000101 2025-01-01 2025-01-31 2025-01-31 75.25 300 - \
  > statements-updated.csv

contable conciliacion estados consultar \
  bank-accounts.csv statements-updated.csv 011 000101 > one-statement.csv
contable conciliacion estados buscar \
  bank-accounts.csv statements-updated.csv 011 > bank-statements.csv
contable conciliacion estados eliminar \
  bank-accounts.csv document-types.csv statements-updated.csv statement-movements-updated.csv \
  011 000201 > statements-without-february.csv
```

Header changes emit a sorted replacement CSV and leave input files unchanged.
`-` means an empty amount. Modify keeps `bank,number` as its key and revalidates
all movements against the proposed period. Delete rejects a statement that
still has movements. Search matches substrings in the bank code or statement
number. Search and consultation include currency from the bank-account catalog.
Initial statements use six-digit numbers `000001`–`000099`, a month-end date for
both start and end, blank charges and credits, and an opening balance. Monthly
statements use numbers from `000100`, cover one full calendar month, and have
charge and credit totals with no opening balance. Currency comes from the
bank-account CSV.

```sh
contable conciliacion estados verificar \
  bank-accounts.csv document-types.csv statements-without-february.csv statement-movements-updated.csv \
  > statement-check.csv
```

Create the statement relationship CSV by an inclusive statement-number or bank
range, balance-date range, and currency filter. Compile it with Typst for a
printable report:

```sh
contable conciliacion estados relacion \
  bank-accounts.csv statements-without-february.csv numero 000101 000201 \
  2025-01-01 2025-02-28 MN > statement-relation.csv

typst compile --root . --input data=../statement-relation.csv \
  --input selection=numero --input range-start=000101 --input range-end=000201 \
  --input date-start=2025-01-01 --input date-end=2025-02-28 --input currency=MN \
  reports/relacion-estados-cuenta.typ statement-relation.pdf
```

Choose `numero` or `banco`. Number ranges use six-digit statement numbers;
bank range endpoints must exist in the bank-account CSV. The manual does not
identify which statement date its date filter uses, so this command filters
`balance_date`, which equals `end_date`. Use `MN` or `US` to select a currency,
or `-` to include all currencies. The command writes a CSV with the derived
bank currency. A header-only CSV renders an empty report.

Print the selected statement headers with their movement details:

```sh
contable conciliacion estados imprimir \
  bank-accounts.csv document-types.csv statements.csv statement-movements.csv \
  numero 000101 000201 2025-01-01 2025-02-28 > statement-detail.csv

typst compile --root . --input data=../statement-detail.csv \
  --input selection=numero --input range-start=000101 --input range-end=000201 \
  --input date-start=2025-01-01 --input date-end=2025-02-28 \
  reports/impresion-estados.typ statement-detail.pdf
```

Choose `numero` or `banco`. Number ranges use six-digit statement numbers;
bank range endpoints must exist in the bank-account CSV. The manual does not
identify which statement date its date filter uses, so this command selects
headers by inclusive `balance_date` and includes every movement for each
selected statement. It validates movement rows against the statement and Table
15 CSVs before writing output. The output columns are
`record_type,bank,statement,currency,start_date,end_date,balance_date,opening_balance,charges,credits,item,date,reference,document_type,document_number,side,amount`.
Each statement has an `ESTADO` row; its `MOVIMIENTO` rows follow in numeric
item order. Movement `side` comes from Table 15 (`D` or `H`). Initial
statements without movements still appear with their opening balance.

The statement columns are
`bank,number,start_date,end_date,balance_date,charges,credits,opening_balance`.
`balance_date` must equal `end_date` for both initial and monthly statements.

Movement item numbers are positive and unique within a statement. Movement
dates must fall inside the statement period. Only Table 15 types `EN`, `CH`,
`NA`, `ND`, `XA`, and `XC` are accepted. `D` types add to credits and `H`
types add to charges. Cheque document numbers contain the last four digits.
Amounts must be positive with at most two decimal places. The check report
shows stored opening balances, header totals, movement totals and differences.
It exits with status 1 when a monthly total differs and status 2 for invalid
input.

This validates and maintains statement headers and bank-reported movements. It
does not calculate the legacy monthly final balance, accumulate accounting
bank movements, match entries, apply Table 16 categories, or perform
reconciliation.

Register the reconciliation items still pending at the end of the month before
reconciliation starts. Start from a header-only CSV and add one entry per
document:

```sh
echo bank,date,subjournal,voucher,sequence,account,currency,side,document_type,document_number,document_date,description,amount,status \
  > initial-entries.csv
contable conciliacion carga-inicial agregar \
  initial-entries.csv bank-accounts.csv document-types.csv \
  011 2024-12-31 120001 0001 CH 001234 2024-12-20 "Cheque, proveedor" 1500.5 \
  > initial-entries-new.csv
```

```csv
bank,date,subjournal,voucher,sequence,account,currency,side,document_type,document_number,document_date,description,amount,status
011,2024-12-31,90,120001,0001,10401,MN,H,CH,001234,2024-12-20,"Cheque, proveedor",1500.50,P
```

The arguments after the two catalogs are bank, accounting date, voucher,
sequence, document type, document number, document date, description, and
amount. Modify an entry with the same arguments, list or search entries, and
delete an entry by its key:

```sh
contable conciliacion carga-inicial modificar \
  initial-entries-new.csv bank-accounts.csv document-types.csv \
  011 2024-12-31 120001 0001 CH 001234 2024-12-20 "Cheque, proveedor" 1450 \
  > initial-entries-updated.csv
contable conciliacion carga-inicial listar initial-entries-updated.csv proveedor
contable conciliacion carga-inicial eliminar \
  initial-entries-updated.csv 011 120001 0001 > initial-entries-deleted.csv
```

The key is `bank,voucher,sequence`. The command sets `subjournal` to `90` and
`status` to `P` (pending). It copies `account` and `currency` from the bank
account's `ledger_account` and `currency`, and `side` from the Table 15 row of
the document type. These columns are not arguments. A modification derives them
again; other rows keep their stored values.

- The accounting date is the last day of a month. All entries of one bank use
  the same accounting date.
- The voucher is the accounting date's two-digit month followed by a counter
  from `0001` to `9999`.
- The sequence is four digits from `0001` to `9999`.
- The bank account must exist and have a ledger account and an `MN` or `US`
  currency.
- The document type is `EN`, `CH`, `NA`, `ND`, `XA`, or `XC` and must exist in
  Table 15.
- The document number is required. The document number and description are kept
  as entered text; the description may be empty.
- The document date is a valid date no later than the accounting date. The
  amount is positive with at most two decimals and is written with two.

`listar` writes the rows where any column contains the query, ignoring case;
without a query it writes every row. Every command reads the whole file first
and stops at a row that breaks these rules, a duplicate key, a subjournal other
than `90`, or a status other than `P`. Commands write a new CSV to standard
output and leave their inputs unchanged.

Create the manual's initial-load accounting movement report for an inclusive
bank range and accounting date range:

```sh
contable conciliacion reporte-documentos carga-inicial \
  initial-entries.csv 011 011 2024-12-01 2024-12-31 \
  > initial-movement-report.csv
typst compile --root / \
  --input data=/path/to/initial-movement-report.csv \
  --input bank-start=011 --input bank-end=011 \
  --input date-start=2024-12-01 --input date-end=2024-12-31 \
  reports/carga-inicial-conciliacion.typ initial-movement-report.pdf
```

The CSV keeps the validated initial-entry columns and includes only rows in the
selected ranges. The date range uses the accounting `date` column; the manual
does not identify which date field the legacy report filters. The Typst report
prints the same rows in landscape orientation. The four choices in §10.2.9 now
have CSV and Typst workflows; legacy filter and layout parity remain
unverified.

Print accounting movements that remain pending after the latest definitive
reconciliation:

```sh
contable conciliacion reporte-documentos pendientes \
  accounting-bank-movements.csv reconciliation-history.csv \
  011 011 2025-01-01 2025-01-31 > pending-accounting-report.csv
typst compile --root / \
  --input data=/path/to/pending-accounting-report.csv \
  --input bank-start=011 --input bank-end=011 \
  --input date-start=2025-01-01 --input date-end=2025-01-31 \
  reports/movimientos-pendientes-conciliacion.typ pending-accounting-report.pdf
```

The command reuses the latest accounting movement situation derived by
`conciliacion consultas movimiento-contable-banco`, includes only `P` (pending)
rows, and filters bank and voucher-date ranges inclusively. The manual does not
identify the date field used by the legacy report. Voucher date is the native
filter because this option reports accounting movements. Legacy field and
layout parity remain unverified.

Print bank-statement movements in an inclusive bank and movement-date range:

```sh
contable conciliacion reporte-documentos estado-cuenta \
  bank-accounts.csv document-types.csv statements.csv \
  statement-movements.csv reconciliation-history.csv \
  011 011 2025-01-01 2025-01-31 > statement-movement-report.csv
typst compile --root / \
  --input data=/path/to/statement-movement-report.csv \
  --input bank-start=011 --input bank-end=011 \
  --input date-start=2025-01-01 --input date-end=2025-01-31 \
  reports/movimientos-estado-cuenta-conciliacion.typ statement-movement-report.pdf
```

The report reuses `conciliacion consultas movimientos-estado-banco`, retaining
its validated statement details and latest reconciliation situation. It filters
the bank and the statement movement's `date` inclusively. The manual specifies
the report option and filters but not its legacy columns or layout; parity is
unverified.

Print the movements selected by the manual reconciliation pairs in a preview:

```sh
contable conciliacion comparar \
  bank-accounts.csv document-types.csv statements.csv statement-movements.csv \
  accounting-bank-movements.csv 011 000101 manual-pairs.csv \
  > manual-comparison.csv
contable conciliacion reporte-documentos manuales \
  manual-comparison.csv 011 011 2025-01-01 2025-01-31 \
  > manual-movement-report.csv
typst compile --root / \
  --input data=/path/to/manual-movement-report.csv \
  --input bank-start=011 --input bank-end=011 \
  --input date-start=2025-01-01 --input date-end=2025-01-31 \
  reports/movimientos-conciliacion-manual.typ manual-movement-report.pdf
```

The report keeps only matched rows with `match_result=MANUAL` from the
comparison CSV, then filters by bank and statement movement date. It validates
that the selected pair is canceled, uses the same debit/credit side, and has
equal positive amounts. The manual does not identify which date the report
filters; statement movement date is the native choice. Legacy layout and filter
parity remain unverified.

Use this file to seed the first comparison for a bank. Pass a reconciliation
history file even when it contains only the header:

```sh
contable conciliacion comparar \
  bank-accounts.csv document-types.csv statements.csv statement-movements.csv \
  accounting-bank-movements.csv 011 000101 - reconciliation-history.csv \
  initial-entries.csv > comparison.csv

contable conciliacion definitivo \
  bank-accounts.csv document-types.csv statements.csv statement-movements.csv \
  accounting-bank-movements.csv 011 000101 reconciliation-history.csv - \
  initial-entries.csv > reconciliation-history-new.csv
```

The entries must be dated at the end of the month before the selected statement
month. Their ledger account and currency must match the selected bank account,
and their document type and side must match Table 15. The first definitive run
stores their comparison results in history. Later comparisons load pending rows
from that history and skip the initial-entry file. When history has a definitive
run from the prior year, the first comparison in a new year requires the annual
transfer command described below. The manual's print action has no native
report. The supplied `CCB*.DBF` tables have no rows, so legacy field mapping and
matcher parity remain unverified.

Accumulate accounting bank movements for a selected voucher month:

```sh
contable conciliacion acumular \
  journal.csv accounts.csv bank-accounts.csv document-types.csv 2025-01 \
  - - > accounting-bank-movements.csv
```

The optional cost-center and annex paths let the existing voucher validator
check the full journal; use `-` when that catalog is not used. The command
selects journal rows by voucher date where the account has
`bank_reconciliation=S`. Each such account must map to one bank account through
`ledger_account`. The journal currency must match the bank account currency;
currency conversion is not available. The Table 15 side must match the journal
side, and the document type must be one of `EN`, `CH`, `NA`, `ND`, `XA`, or
`XC`.

The output carries the voucher date and document date separately, plus the
voucher key, sequence, bank, account, document reference, side, currency and
amount. The journal must contain `document_type` and `document_number` columns
for selected bank rows. If it has no `sequence` column, the command records each
line's one-based position within its voucher. It writes a derived CSV and does
not persist a control status or reconcile anything. The manual specifies month
selection for accumulation but does not define stored status values or the
meaning of legacy `BC_IMPORTB`; those fields are not inferred.

Correct the accumulated movement's document type, number, or date using its
bank, month, voucher date, subjournal, voucher and sequence key:

```sh
contable conciliacion movimientos corregir \
  accounting-bank-movements.csv document-types.csv \
  011 2025-01 2025-01-15 01 000002 0001 ND AB-19 2025-01-13 \
  > accounting-bank-movements-corrected.csv
```

The selected row changes while the other movement fields remain intact:

```csv
bank,month,date,subjournal,voucher,sequence,account,currency,side,document_type,document_number,document_date,amount
011,2025-01,2025-01-15,01,000002,0001,10401,MN,H,ND,AB-19,2025-01-13,150.00
```

Pass `-` for a document field that should stay unchanged. Pass an empty quoted
argument (`''`) to clear the document date. At least one supplied field must
change. A replacement document type must be one of the supported Table 15 bank
types and keep the movement's debit or credit side. The command requires one
matching movement, rejects duplicate keys, writes a complete CSV to standard
output, and leaves the input unchanged. The manual permits changing document
type, number, and/or date; this CSV transform does not persist legacy control
state or verify screen-level behavior.

Remove one month from an accumulated movement CSV so that month can be
reaccumulated after accounting vouchers change:

```sh
contable conciliacion movimientos eliminar \
  accounting-bank-movements.csv 2025-01 \
  > accounting-bank-movements-without-january.csv
```

If the input also contains a February movement, the output contains that row:

```csv
bank,month,date,subjournal,voucher,sequence,account,currency,side,document_type,document_number,document_date,amount
011,2025-02,2025-02-03,01,000004,0001,10401,MN,H,CH,004321,2025-02-02,210.00
```

The output keeps rows from other months and writes only the header when no rows
remain. The command checks that each row has a valid accounting month and a
voucher date in that month. It writes a new CSV and leaves the input unchanged.
This filters a combined CSV; it does not delete persistent reconciliation
state.

Compare one monthly bank statement against its accumulated accounting
movements:

```sh
contable conciliacion comparar \
  bank-accounts.csv document-types.csv statements.csv statement-movements.csv \
  accounting-bank-movements.csv 011 000101 > reconciliation-preview.csv
```

The command verifies the statement headers and movement totals before matching.
It reports one row for each matched pair and pending rows for movements that
remain on either side. A matched pair is `CANCELADO`; unmatched and ambiguous
rows are `PENDIENTE`. `match_result` is `MANUAL`, `COINCIDE`,
`SIN_COINCIDENCIA`, `AMBIGUO`, or `REQUIERE_MANUAL`. Ambiguous candidates stay
pending because the manual gives no tie-breaking rule. Rows in situation `R`
stay pending until a manual pair selects them.

To reconcile pairs that the automatic matcher leaves pending, pass a
manual-pairs CSV after the statement number. Use `-` for automatic matching
only. If you also pass a history file, the manual-pairs argument is required;
use `-` when there are no manual pairs.

```sh
contable conciliacion comparar \
  bank-accounts.csv document-types.csv statements.csv statement-movements.csv \
  accounting-bank-movements.csv 011 000101 manual-pairs.csv \
  > reconciliation-preview.csv
```

```csv
bank,statement,statement_item,accounting_subjournal,accounting_voucher,accounting_sequence
011,000101,1,01,000002,0001
```

Each row pairs one statement movement with one accounting movement. `bank` and
`statement` must equal the selected statement. `statement_item` must match an
`item` from that statement or a carried item in the supplied history. Carried
items use their stable `CF:` identifier. The three accounting columns must
match the `subjournal`, `voucher`, and `sequence` of exactly one current or
carried accounting movement for that bank. A statement item or accounting
movement can appear in only one row. The paired movements must have the same
amount and the same debit/credit side; these are native safety rules. Any
invalid row stops the command with status 1 and no report.

Manual pairs are applied first and reported as `CONCILIADO`, `CANCELADO`,
`MANUAL`. The automatic matcher then runs on the remaining movements. The
command rejects a manual pair if the automatic matcher would already cancel
either movement. It reads the CSV and does not store the pairs, so supply it
again on each run.

The manual matches cheques by bank, last four document digits and amount. For
other document types, it says to compare bank, date and amount but does not say
which accounting date to use. This native implementation compares statement
movement date with the accounting `document_date`, which the manual's correction
screen lets users change. It also requires the debit/credit sides to agree so
equal amounts in opposite directions do not match. These date and side choices
are native rules; parity with Concar's automatic and manual reconciliation is
unverified. The manual names `P` and `D` preliminary/definitive process modes;
`comparar` implements the repeatable preview and does not change reconciliation
state. Pass the history file after the manual-pairs argument to include pending
rows from the latest definitive run:

```sh
contable conciliacion comparar \
  bank-accounts.csv document-types.csv statements.csv statement-movements.csv \
  accounting-bank-movements.csv 011 000102 - reconciliation-history.csv \
  > reconciliation-preview.csv
```

Pending statement items carry forward with a `CF:`-prefixed item identifier
that includes their original reconciliation month, statement and item. The
identifier remains stable while the item stays pending; source statement items
must not begin with `CF:`. Pending accounting rows retain their original
voucher date and key. A definitive run reads the same history automatically.
The history does not store currency, so carry-forward assumes each bank account
keeps the same currency. Initial pending entries seed the first comparison as
described above. Table 16 category assignment is not integrated into the
matcher.

Store a definitive comparison after reviewing its preview:

```sh
contable conciliacion definitivo \
  bank-accounts.csv document-types.csv statements.csv statement-movements.csv \
  accounting-bank-movements.csv 011 000101 reconciliation-history.csv \
  manual-pairs.csv > reconciliation-history-new.csv
```

Initialize `reconciliation-history.csv` with this header before the first
definitive run:

```csv
record,bank,month,run,statement,comparison_type,statement_item,statement_date,statement_side,statement_document_type,statement_document_number,statement_amount,accounting_subjournal,accounting_voucher,accounting_sequence,accounting_date,accounting_side,accounting_document_type,accounting_document_number,accounting_document_date,accounting_amount,comparison_status,match_result
```

The command reruns the selected comparison and writes the full history as a new
CSV. A `RUN` row records the bank, month, statement and four-digit run number.
Each `ROW` record stores one matched or pending comparison result, including
pending rows carried from the previous definitive month. A definitive run must
follow the bank's latest definitive month; use `comparar` with the history file
for repeatable preliminary previews that include those pending rows.

List definitive runs and search the control history by a bank, month, run, or
statement substring:

```sh
contable conciliacion control consultar reconciliation-history.csv \
  > reconciliation-control.csv
contable conciliacion control consultar reconciliation-history.csv 000102 \
  > selected-reconciliation.csv
```

The output columns are `bank,next_run,month,run,statement`. `next_run` is the
next four-digit run number for that bank; it is repeated on each row for that
bank. It is blank when that bank has used all 9,999 run numbers. The query uses
a case-insensitive substring match across the other four columns. The history
does not store the legacy operation, close/process dates, start/end times, or
user, so this control listing cannot reproduce those fields.

Transfer pending rows into a new year after the prior December run is
definitive:

```sh
contable conciliacion transferir-pendientes \
  reconciliation-history.csv 011 2025 \
  > reconciliation-history-transferred.csv
```

The target year must follow the bank's latest definitive December. The command
adds one `TRANSFER` record to the history. That record points to the December
run; the first comparison in the target year carries its pending rows. Later
comparisons carry pending rows from the latest definitive run. The transfer
does not copy or rewrite the December `ROW` records. A second transfer for the
same bank and year is rejected. Undoing the referenced December run also removes
its `TRANSFER` record.

Write output to a new file, validate it, then replace the history file. Do not
redirect output into the input history path. Only one definitive, undo, or
transfer command may update a history at a time; these commands do not lock
concurrent writers. For a single automatic match, the output contains a run
record and its comparison row:

```csv
RUN,011,2025-01,0001,000101,,,,,,,,,,,,,,,,,,
ROW,011,2025-01,0001,000101,CONCILIADO,1,2025-01-03,H,CH,1234,50.00,01,000001,0001,2025-01-14,H,CH,00001234,,50.00,CANCELADO,COINCIDE
```

Undo the latest definitive run or all runs for one bank:

```sh
contable conciliacion desconciliar \
  reconciliation-history.csv 011 ultima S \
  > reconciliation-history-undone.csv
```

Use `ultima` or `todas`. The final argument is `S` to retain manual matches
from removed runs or `N` to discard them. Recalculate the run number from the
remaining definitive snapshots. Export retained manual matches for the same
statement and pass the resulting file to a later definitive run:

```sh
contable conciliacion manuales exportar \
  reconciliation-history-undone.csv 011 000101 > manual-pairs.csv
```

The history stores `RUN` and `ROW` snapshots from definitive comparisons,
`MANUAL` reservations kept by undo, and `TRANSFER` records written by the
annual transfer command. Definitive snapshots, undo, and transfer behavior are
native CSV behavior, not verified against legacy state.

Render a comparison CSV with Typst:

```sh
typst compile --root / \
  --input data=reconciliation-preview.csv \
  --input bank=011 --input statement=000101 \
  reports/conciliacion.typ reconciliation.pdf
```

The report requires one bank and statement number and checks that every input
row matches them. It displays the bank and accounting movements, both amounts,
the status, and the match result. A header-only CSV renders an empty-state
message.

List canceled and pending documents for the latest definitive run of each bank
in an inclusive currency and bank range:

```sh
contable conciliacion reportes cancelacion-documentos \
  reconciliation-history.csv bank-accounts.csv MN 011 099 \
  > canceled-and-pending.csv
typst compile --root / \
  --input data=/path/to/canceled-and-pending.csv \
  --input currency=MN --input bank-start=011 --input bank-end=099 \
  reports/cancelacion-documentos.typ canceled-and-pending.pdf
```

The currency comes from `bank-accounts.csv`. The output contains comparison
rows from each selected bank's latest definitive run, including canceled pairs
and pending rows. The manual does not specify which period the report selects;
using the latest run per bank is the native rule. Exact legacy period selection
and report layout remain unverified.

Report prior balances, period movements, and current balances for bank accounts
in one currency:

```sh
contable conciliacion reportes movimiento-contable-bancario \
  periods.csv states.csv journal.csv accounts.csv rates.csv \
  bank-accounts.csv MN > bank-movements.csv
typst compile --root / \
  --input data=/path/to/bank-movements.csv --input currency=MN \
  reports/movimiento-contable-bancario.typ bank-movements.pdf
```

The report uses the latest month in `periods.csv`, whether its state is `P`
(preview) or `D` (definitive). It derives prior balances through the previous
month, period debit and credit movements, and current balances from journal
activity through that month. Bank currencies and ledger accounts come from
`bank-accounts.csv`. Append a cost-center CSV when the journal uses cost
centers. Append `--references annexes.csv document-types.csv` when chart
settings require those catalogs. The manual specifies a currency filter but
does not specify the period or output layout; latest-period selection and the
CSV/Typst layout are native behavior.

Summarize the latest processed reconciliation month by currency and inclusive
bank range:

```sh
contable conciliacion reportes resumen-conciliacion \
  reconciliation-history.csv bank-accounts.csv MN 011 099 \
  > reconciliation-summary.csv
typst compile --root / \
  --input data=/path/to/reconciliation-summary.csv \
  --input currency=MN --input bank-start=011 --input bank-end=099 \
  reports/resumen-conciliacion.typ reconciliation-summary.pdf
```

The report selects the latest month in definitive reconciliation history,
then includes each selected bank's run from that month. It lists counts and
amounts for statement and accounting movements, matched movements, pending
movements on each side, and statement movements marked for manual
reconciliation. Currency comes from `bank-accounts.csv`. The manual specifies
the latest processed month, currency, and bank range, but not these totals or
the output layout; aggregation and CSV/Typst layout are native behavior.

List pending bank and accounting documents for the latest definitive run of
each selected bank:

```sh
contable conciliacion reportes pendientes-comparativo \
  reconciliation-history.csv bank-accounts.csv MN 011 099 \
  > pending-comparison.csv
typst compile --root / \
  --input data=/path/to/pending-comparison.csv \
  --input currency=MN --input bank-start=011 --input bank-end=099 \
  reports/pendientes-comparativo.typ pending-comparison.pdf
```

The report includes only pending rows and shows each bank's latest definitive
month and statement, both sides' document details and amounts, the statement
situation, and the match result. Currency comes from `bank-accounts.csv`; the
bank range is inclusive. The manual specifies these filters and the pending
document comparison, but not a period rule or output layout. Selecting the
latest run per bank and the CSV/Typst layout are native behavior, so legacy
period selection and visual parity remain unverified. `Pendientes por Rubro`
is a separate manual report and still needs the Table 16 category assignment
workflow.

List accumulated bank-accounting movements with their latest definitive
reconciliation situation:

```sh
contable conciliacion consultas movimiento-contable-banco \
  bank-movements.csv reconciliation-history.csv \
  > bank-movements-with-status.csv
```

Combine the CSVs produced by `acumular` when the inquiry should cover multiple
months. The output columns are bank, document date and number, voucher date,
currency, debit/credit side, amount, and situation. The latest history row for
each voucher key controls its status: `CANCELADO` is `C`, and `PENDIENTE` is
`P`. A later run that omits a cleared movement leaves its `C` status intact;
movements with no definitive row remain `P`. An optional query filters
displayed fields by case-insensitive substring. The manual defines the
displayed movement fields and `P`/`C` meanings, but not search matching. Status
derivation and substring search are native behavior; the query does not persist
reconciliation state.

List bank-statement movements with their current reconciliation status:

```sh
contable conciliacion consultas movimientos-estado-banco \
  bank-accounts.csv document-types.csv statements.csv \
  statement-movements.csv reconciliation-history.csv \
  > statement-movements-with-status.csv
```

The output shows bank, statement, item, date, document, status, debit/credit
side, and amount. The latest definitive history row for an item sets `C` or
`P`; a carried `CF:` item maps back to its originating statement item. Items
without a definitive row remain `P`. An optional case-insensitive substring
filters the displayed fields. The manual defines the columns and `P`/`C`
meanings, but not search matching. Carry-forward mapping and search are native
behavior; the query does not persist statement status.

The native annex columns are `type,code,name,reference,ruc,currency,status`.
Codes are unique within their type and can contain up to 18 characters; names
up to 40; references up to 50; and RUC values up to 18. RUC values remain text
because the sample includes nonnumeric foreign IDs. Currency is `MN`, `US`, or
`-` for empty. Status is `V` (current) or `A` (annulled). Manual section 4.2.1
requires RUC for clients and suppliers. The supplied data has three generic
records without RUC (`C/0000`, `C/0001`, `P/0000`); those remain allowed.

`importar` skips logically deleted DBF rows. It keeps all unmapped `CAN` fields
as `legacy_*` CSV columns, including audit and retention fields whose meaning
is not established by the manual. Imported rows with blank RUC remain readable;
new and modified rows use the manual validation rules. The imports read the
CSV produced by `contable export`, not the original DBF directly.

Maintain the native annex CSV against the imported type catalog:

```sh
contable anexos agregar annexes.csv annex-types.csv C 20100000001 "Cliente de prueba" - 20100000001 MN V > annexes-new.csv
contable anexos listar annexes-new.csv annex-types.csv prueba
contable anexos modificar annexes-new.csv annex-types.csv 2 C 20100000001 "Cliente de prueba S.A." - 20100000001 MN V > annexes-updated.csv
contable anexos eliminar annexes-updated.csv annex-types.csv 1 > annexes-deleted.csv
```

`listar` adds a one-based `row` column sorted by type and code. Use that row for
modify and delete. Commands write CSV to standard output and leave their inputs
unchanged. Deletion is a native command; the manual's maintenance description
does not establish legacy deletion behavior. The native file does not yet store
document type, person type, domestic or foreign status, or personal and address
details from the `CAO` supplement table. Journal entries do not yet reference
annexes, so deletion cannot check journal references. The §4.2.2 printed annex
report can be rendered from the native annex list:

```sh
contable anexos listar /tmp/annexes.csv /tmp/annex-types.csv > /tmp/annexes-report.csv
typst compile --root / --input data=/tmp/annexes-report.csv \
  reports/anexos.typ /tmp/anexos.pdf
```

The template displays the fields stored in the native annex CSV and ignores
listing and preserved legacy columns. Parity with the §4.2.2 legacy report is
unverified.

Create a journal with columns
`date,subjournal,voucher,currency,account,side,amount`. Add the optional
`cost_center`, `annex`, `reference_annex`, `document_type`, `document_number`,
`document_date`, `due_date`, `document_reference_2_type`,
`document_reference_2_number`, `document_reference_2_date`, and
`payment_method` columns when needed. Dates use `YYYY-MM-DD`. Each voucher uses
one date within a subjournal. Side is `D` or `+` for debit, and `H` or `-` for
credit. Amounts have at most two decimal places. Keep each company and
accounting year in separate files.

Create an account by writing a new chart file:

```sh
contable plan-cuentas agregar accounts.csv 101103 "Caja chica" A > accounts-new.csv
```

The command accepts a one-to-eight-digit code and rejects duplicate codes. It
leaves the input file unchanged. Write output to a different file; shell
redirection to the input file would erase it before the command reads it.

Change or delete an account by writing a new chart file:

```sh
contable plan-cuentas modificar accounts.csv journal.csv 101103 "Caja principal" A > accounts-new.csv
contable plan-cuentas eliminar accounts.csv journal.csv 101103 > accounts-new.csv
```

The supplied journal is checked for account references. A referenced account
cannot be deleted or changed to type `X`. An account with posting settings also
cannot be changed to type `X`. The commands only check that journal; include
every journal that can reference the chart in the supplied file. Write the
output to a different file from the inputs.

Configure fixed destinations, cost-center requirements, and manual registration
mode:

```sh
contable plan-cuentas configurar accounts.csv 601101 true M - - > accounts-new.csv
contable plan-cuentas configurar accounts.csv 601101 false M 921101 791101 > accounts-new.csv
```

The command adds missing settings columns and preserves existing chart fields.
Use `-` for an empty destination. Destination codes must exist and cannot be
title accounts or the source account itself. An account cannot require a cost
center and have fixed destinations at the same time. A destination account
cannot be deleted or changed to a title account.

Configure balance levels, annex types, document references, due dates,
reference currency, bank reconciliation, area, inflation adjustment, payment
method, and tax-rate settings against the chart and imported Table 07 catalog:

```sh
contable plan-cuentas configurar-control \
  accounts.csv annex-types.csv 10101 2 C - S N N MN N S N N - \
  > accounts-new.csv
```

`requires_area=S` is valid only for accounts in element 10. The manual uses
`inflation_adjustment` to mark accounts created by inflation correction; this
flag stores the chart setting only, and no inflation adjustment workflow is
implemented yet.

`requires_payment_method=S` requires the `payment_method` detail field during
voucher validation. Its maximum length is eight bytes.
`tax_rate_type=1` is for detraction accounts beginning `422`; type `2` is for
perception accounts beginning `401`. These codes follow the manual's Tasa 1 and
Tasa 2 descriptions; the supplied chart has no populated `PTASA` or
`PVMEDPAG` values, and tax calculation and payment-method reporting remain
unimplemented.

Import the payment-method catalog from Table 51 and the per-program settings
from either PGP table:

```sh
contable tipo-pago-programa medios importar CTG.csv > payment-methods.csv
contable tipo-pago-programa importar PGP01 PGP01.csv > payment-programs.csv
contable tipo-pago-programa listar payment-programs.csv
```

The Table 51 import keeps active rows and writes `code,name`. PGP imports write
`source_table,program,payment_method,module,created_by,created_date`; the
`source_table` column identifies whether a row came from PGP01 or PGP02. To
replace the selected methods for one program and module, provide a one-column
`code` CSV containing the selected Table 51 codes:

```csv
code
01
02
```

```sh
contable tipo-pago-programa configurar payment-programs.csv payment-methods.csv \
  PGP01 SP CTMOVI09 USER 2025-01-03 selected-methods.csv \
  > payment-programs-new.csv
```

The command replaces only the selected PGP table, program, and module scope.
It requires each selected code to exist in `payment-methods.csv`. An empty
selection removes all methods for that scope. Journal rows do not store the
voucher-generation program, so pass that context on each voucher mutation when
you want PGP filtering:

```sh
contable comprobantes agregar PERIODS JOURNAL VOUCHER ACCOUNTS SUBJOURNALS \
  - - - --payment-program payment-programs.csv payment-methods.csv \
  PGP01 SP CTMOVI09 > journal-new.csv
```

The command checks the submitted voucher against active Table 51 methods and
the selected PGP table, module, and program. It does not apply that context to
older journal rows. If the selected scope has no active methods, it falls back
to the full Table 51 list, matching the legacy entry form. Other voucher
mutation commands accept the same suffix after their optional reference CSVs:
`agregar-auto`, `modificar`, `registrar`, and `registrar-auto`. The PGP context
is not persisted in the journal, so supply it again for each mutation.
Formato 1.2 output also remains unimplemented.

Import account-format catalogs from Table General 10–13 and 20, 21, 23, 71,
and 72. Maintain the primary report formats:

```sh
contable plan-cuentas formatos importar CTG.csv > account-formats.csv
contable plan-cuentas formatos configurar accounts.csv account-formats.csv \
  10101 1101 - - - > accounts-formatted.csv
contable plan-cuentas formatos configurar accounts-formatted.csv account-formats.csv \
  60101 - - 1201 0010 > accounts-cost-formatted.csv

contable plan-cuentas formatos configurar-alternos accounts.csv account-formats.csv \
  65901 B023 - - - - > accounts-alternate-income-expenses.csv
contable plan-cuentas formatos configurar-alternos accounts-alternate-income-expenses.csv account-formats.csv \
  10101 - - 2001 - - > accounts-alternate-balance.csv
```

The fields map to Tables 10 (balance sheet), 11 (income by function), 13
(income by nature), and 12 (cost). A balance-sheet format applies to A/P
accounts; an income-by-function format applies to G accounts; an income-by-
nature format applies to account codes beginning 6 through 9; a cost format
requires `requires_cost_center=true`. The alternate fields map to Tables 71
(income and expenses), 72 (costs), 20 (balance sheet), 21 (income by function),
and 23 (income by nature), in that order. Alternate balance, function, and
nature formats use the same account eligibility rules as their primary forms.
The manual does not specify an account-type or cost-center restriction for
Tables 71 and 72.

`PFORRE1` to Table 12 follows the supplied chart's matching cost-format codes
and cost-center flags. `PFOR01` to Table 71 and `PFOR02` to Table 72 follow the
supplied chart's matching values. `PFOR03`–`PFOR05` map to Tables 20, 21, and
23. The supplied chart has no PFOR03–PFOR05 assignments and those catalogs are
empty, so these mappings have no populated example for a runtime comparison.
The importer preserves blank descriptions and legacy format values missing
from the current CTG catalog. Configuration accepts only codes present in the
matching active catalog.

The columns after the account code are balance level, annex type, reference
annex type, document reference, due date, second document reference, and
reference currency, followed by bank reconciliation (`S` or `N`). Use `-` for
an empty level, annex type, reference annex, or currency. Annex type codes must
exist in the supplied catalog. Levels 2 and 3 require an annex type; level 3
also requires document reference `S`. Nonblank annex values must match the
configured type and an entry in the annex catalog. Enabled document references,
due dates, and second document references require their voucher fields. The
manual does not require a reference annex. The command leaves the input chart
unchanged.

Create and maintain the cost-center CSV from Table 05:

```csv
code,name
```

```sh
contable centros-costo agregar centers.csv 010 "Administración" > centers-new.csv
contable centros-costo listar centers-new.csv
contable centros-costo modificar centers-new.csv 010 "Operaciones" > centers-updated.csv
contable centros-costo eliminar centers.csv journal.csv transfers.csv 010 > centers-new.csv
```

Codes contain one to six ASCII letters or digits. Names contain up to 60
characters. A center used by a journal cannot be deleted. The delete command
checks the supplied journal and transfer table; combine all relevant journal
years in that file before deleting. Cost-center commands write a new CSV and
leave their input unchanged. Pass `-` as the transfer table when the optional
table is not used.

Emit the monthly cost-center summary by Table 12 rubric:

```sh
contable ctcost07 periods.csv states.csv journal.csv accounts.csv rates.csv \
  account-formats.csv centers.csv 2025-01 MN 010 099 > costs-by-rubric.csv
typst compile --root / \
  --input data=/path/to/costs-by-rubric.csv \
  --input month=2025-01 --input currency=MN \
  --input center-start=010 --input center-end=099 \
  reports/ctcost07.typ costs-by-rubric.pdf
```

The month must be consolidated. Select `MN` or `US` and existing inclusive
cost-center endpoints. The CSV aggregates journal debit and credit by center
and the account's Table 12 `cost_format`. It leaves both sides separate. The
manual describes the report at rubric level; the recovered index also includes
the account code, but the exact legacy subtotal and sign presentation are not
verified.

Emit the monthly cost-center report at rubric, title, and register-account
levels:

```sh
contable costos centro-rubro-cuenta periods.csv states.csv journal.csv \
  accounts.csv account-formats.csv rates.csv 2025-01 MN centers.csv \
  010 099 rubro > costs-by-center.csv
typst compile --root / \
  --input data=/path/to/costs-by-center.csv \
  --input month=2025-01 --input currency=MN \
  --input center-start=010 --input center-end=099 \
  --input subtotal-by=rubro \
  reports/ctcost08.typ costs-by-center.pdf
```

The month must be consolidated. Select `MN` or `US`, existing inclusive center
endpoints, and `rubro` or `cuenta`. The CSV includes only the selected month and
currency. It preserves journal debit and credit as separate amounts and marks
every row `scope=partial`. The module groups costed rows by Table 12 format,
two-digit account title, and register account. The manual does not define the
expense filter, amount signs, or exact subtotal and line-order rules; this
workpaper is not a claim of legacy parity.

Compare cost-center activity by Table 12 rubric from January through a selected
month:

```sh
contable ctcost31 periods.csv states.csv journal.csv accounts.csv rates.csv \
  account-formats.csv centers.csv 2025-03 MN 010 099 S \
  > cost-center-rubric-months.csv
typst compile --root / \
  --input data=/path/to/cost-center-rubric-months.csv \
  --input month=2025-03 --input currency=MN \
  --input center-start=010 --input center-end=099 \
  --input paginate=S reports/ctcost31.typ cost-center-rubric-months.pdf
```

The selected month must be consolidated. Choose `MN` or `US`, existing
inclusive cost-center endpoints, and `S` or `N` to start each center on a new
page. The CSV contains one debit and credit column for each month from January
through the selected month, grouped by center and Table 12 rubric. It keeps the
sides separate because the legacy net-sign and subtotal rules are not
established. Exact legacy output parity remains unverified.

Maintain the optional transfer table described in section 4.5:

```csv
cost_center,debit_account,credit_account,factor
```

```sh
contable transferencias agregar transfers.csv centers.csv accounts.csv 010 901101 791101 100 > transfers-new.csv
contable transferencias listar transfers-new.csv centers.csv accounts.csv
contable transferencias modificar transfers-new.csv centers.csv accounts.csv 1 010 901101 791101 50 > transfers-updated.csv
contable transferencias eliminar transfers-updated.csv 1 > transfers-deleted.csv
```

Each row must reference an existing center, a posting account in element 9, and
a posting account beginning with 79. The factor is an integer percentage from 0
to 100; 100 represents the full amount. The manual does not specify a required
sum across rows, so the table does not enforce one. `listar` adds a one-based
`row` column; use that row number for modify and delete. All commands write new
CSV output and leave their input unchanged. An empty table is valid. The table
is not yet used to create accounting entries during consolidation. The manual
says postings use element-6 source accounts with a center and exclude subjournals
in series 9X. Factor application, aggregation, and rounding remain unimplemented.
The sample transfer DBF also contains `TT_COSDIS`, whose meaning is not in the
manual; the native CSV does not map that field, so keep the raw archive.

Look up accounts by code or name. Omit the search term to list all accounts:

```sh
contable plan-cuentas consultar accounts.csv caja
```

```sh
contable journal-check journal.csv accounts.csv
contable journal-check journal.csv accounts.csv centers.csv annexes.csv document-types.csv
contable journal-totals journal.csv accounts.csv
```

Pass `centers.csv` when the journal contains center codes. Pass `-` in its
position to provide annex or document type catalogs without a center catalog.
Both commands validate configured annex and document reference fields. A
nonblank annex code must exist under the account's configured annex type. A
document type must exist in Table 06 or 15 according to the account's
bank-reconciliation setting. Configured document references, due dates, and
second document references are required and must contain valid dates.

Generate a ledger of the journal's movements:

```sh
contable journal-ledger journal.csv accounts.csv > ledger.csv
```

Add `centers.csv` when the journal contains cost centers. Annexes and document
types follow it in that order; use `-` when a preceding catalog is omitted.

The ledger requires balanced vouchers and orders each account and currency by
date, preserving input order for lines on the same date. Running movement starts
at zero. Include an opening voucher when needed; the command does not select
posted vouchers or produce a SUNAT statutory ledger.

Create the monthly state file with columns `month,status` and no rows:

```csv
month,status
```

`P` marks a month as previewed and still open. `D` marks the latest definitive
close. That month and all earlier months are closed. Commands read state files
and write updated CSV to standard output; keep the input file unchanged until
the new file is ready.

Register one balanced voucher and its pending status in an open month:

```sh
contable comprobantes registrar periods.csv states.csv journal.csv voucher.csv \
  accounts.csv journal-new.csv states-new.csv subjournals.csv \
  - annexes.csv document-types.csv
```

Register a voucher with automatic numbering:

```sh
contable comprobantes registrar-auto periods.csv states.csv journal.csv \
  voucher-template.csv accounts.csv numbering.csv journal-new.csv \
  states-new.csv numbering-new.csv subjournals.csv
```

The voucher CSV usually has the same columns, in the same order, as the
journal. It must contain one voucher. It may contain rows in multiple
currencies; each currency group must balance independently.

For manually entered bimonetary amounts, replace `currency,amount` with
`mn_amount,us_amount`:

```csv
date,subjournal,voucher,account,side,mn_amount,us_amount
2025-01-02,01,000001,101,D,100.00,25.00
2025-01-02,01,000001,201,H,100.00,25.00
```

All other column names must match the journal. Column order can differ. Blank
amounts count as zero; both amounts cannot be zero on one row. The command
expands each nonzero amount to a native journal row in `MN` or `US` and does not
calculate an exchange conversion. It validates the combined journal, adds a
`P` row to the state CSV, and writes both results to new files. It rejects
duplicate voucher keys and dates in closed months. The pending row keeps any
extra state columns blank. Output paths must be distinct from each other and
from every input path.

For the standard-with-conversion workflow, start with one amount per line and
convert the whole voucher with one rate:

```sh
contable comprobantes convertir rates.csv MN M voucher-single-currency.csv \
  > voucher-bimonetary.csv
contable comprobantes registrar periods.csv states.csv journal.csv \
  voucher-bimonetary.csv accounts.csv journal-new.csv states-new.csv \
  subjournals.csv
```

`M` selects the day's US buy rate and `V` the day's sell rate. `F` selects the
buy or sell rate on an explicit rate date; `C` takes a custom rate and does not
read a rate file:

```sh
contable comprobantes convertir rates.csv MN F 2025-01-14 sell \
  voucher-single-currency.csv > voucher-bimonetary.csv
contable comprobantes convertir MN C 3.75 voucher-single-currency.csv \
  > voucher-bimonetary.csv
```

The input keeps the journal's detail columns except `currency`; its single
`amount` column is replaced with `mn_amount,us_amount` in the output. All rows
must belong to the same dated voucher. The native rate convention is moneda
nacional per US dollar: MN amounts divide by the rate and US amounts multiply
by it. Results round to cents, with half values away from zero. The manual's
page 107 describes multiplication for MN-to-US conversion, which conflicts
with the rate convention used elsewhere in the native accounting calculations;
legacy parity remains unverified. Registration does not yet retain the
conversion type or rate in voucher state.

For standard-without-conversion vouchers, select a conversion type per detail
line or enter both currency amounts manually:

```csv
date,subjournal,voucher,account,side,mn_amount,us_amount,conversion_type,rate_date,rate_selection,exchange_rate
2025-01-15,01,000004,101,D,100.00,,M,,,
2025-01-15,01,000004,201,H,100.00,,M,,,
```

Convert the template, then register it with the normal voucher command:

```sh
contable comprobantes convertir-detalle rates.csv voucher-detail.csv \
  > voucher-bimonetary.csv
contable comprobantes registrar periods.csv states.csv journal.csv \
  voucher-bimonetary.csv accounts.csv journal-new.csv states-new.csv \
  subjournals.csv
```

`M` and `V` use the voucher date's US buy and sell rates. `F` requires
`rate_date` and `rate_selection` (`buy` or `sell`); the manual's section 5.2
does not specify which side to choose, so the native template makes that choice
explicit. `C` reads its custom rate from `exchange_rate`. A blank
`conversion_type` keeps the entered MN and US amounts. When conversion is
selected, `mn_amount` must be nonzero and `us_amount` must be blank or zero.
The command applies the same MN-per-US rate convention and cent rounding as
the standard-with-conversion path, then removes the per-line rate fields from
the registration template. Voucher state still does not retain those fields;
legacy calculation parity remains unverified.

`comprobantes agregar` updates only the journal CSV. `agregar-auto` updates the
journal and numbering CSVs. Neither command updates voucher state. Use
`registrar` for manual numbering or `registrar-auto` for automatic numbering;
both create the pending state row with blank extra fields.

Copy a voucher's detail rows to a new date, then review and register the
template with automatic numbering:

```sh
contable comprobantes copiar journal.csv 01 000123 2024-12-31 2025-01-02 \
  > voucher-template.csv
contable comprobantes registrar-auto periods.csv states.csv journal.csv \
  voucher-template.csv accounts.csv numbering.csv journal-new.csv \
  states-new.csv numbering-new.csv subjournals.csv
```

The source key includes its date, subjournal, and voucher number. The copy
keeps every source detail and currency amount, retains the subjournal, changes
the voucher date, and sets `voucher` to `AUTO`. It rejects a source whose
amounts do not balance independently by currency. You can edit the template's
accounts, annexes, centers, document details, and dates before registration.
This does not apply the manual's currency conversion or copy its header
description; registration leaves the new state's extra fields blank.

`cost_center` is required and enabled only when its account has
`requires_cost_center=true`. Any nonblank center code must exist in the supplied
cost-center CSV. Pass that file as the optional final argument to voucher add or
modify, registration, finalization, journal checks, journal ledger, and
consolidation commands whenever the journal contains center codes. Accounts
with `registration_mode=A` cannot be entered manually by add or modify commands.
Configured annex, document, due-date, second-document-reference, and payment
method fields are also validated. `payment_method` maps the legacy `DMEDPAG`
field and is required for accounts with `requires_payment_method=S`. It is
limited to eight bytes, matching the legacy detail field. The PGP table's
per-program method restrictions are not imported, so the code is not checked
against those restrictions yet. Pass `-` for the optional cost-center catalog
when supplying annex or document type catalogs.
Fixed destinations are validated as chart references. Transfer-table entries
can be maintained and validated, but automatic postings and voucher currency
conversion are not implemented.

The check validates dates, account existence and debit and credit totals by
voucher and currency. A check exits 1 for unbalanced vouchers and 2 for invalid
input. Totals require balanced vouchers and report movement, not opening
balances or posting status. These checks do not yet implement all Concar
accounting and tax rules.

To import account codes and names from an exported Concar chart:

```sh
contable import-accounts legacy-accounts.csv > accounts.csv
```

The import maps code, name and type to native columns. It retains the other
legacy fields as `legacy_` columns. Configure the native account-entry settings
explicitly with `plan-cuentas configurar`; automatic destination postings and
the cost-center transfer table are not implemented. Keep the original data and
raw archive.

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

Generate a chart of accounts from a native accounts CSV or an exported `CPL` table with Typst:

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

Replace an existing pending voucher with corrected lines:

```sh
contable comprobantes modificar periods.csv states.csv journal.csv voucher.csv \
  accounts.csv subjournals.csv \
  - annexes.csv document-types.csv > journal-new.csv
```

The status file must contain the voucher as pending (`P`), with a blank
`finalized_hash` and a `date` matching the replacement lines. A finalized voucher
must be reopened first. The month must also be open. The replacement must use
the same subjournal and voucher number. Each currency group must balance
independently. The command validates the resulting journal and leaves the input
unchanged.

Finalize a pending voucher using a status CSV with columns
`date,subjournal,voucher,status,finalized_hash`:

```sh
contable comprobantes finalizar periods.csv states.csv journal.csv accounts.csv \
  01 000001 - annexes.csv document-types.csv > states-new.csv
```

The selected voucher must be pending (`P`), have valid accounts and dates, and
balance. The new status is finalized (`F`) and stores a hash of the voucher
details. The command leaves the input files unchanged, requires a `date` column,
and rejects vouchers in closed months.

Look up or remove a voucher by subjournal and voucher number:

```sh
contable comprobantes consultar journal.csv 01 000001
contable comprobantes eliminar periods.csv states.csv journal.csv 01 000001 \
  journal-new.csv states-new.csv
```

Removal writes both the remaining journal rows and status rows to new files.
The month must be open. Pending vouchers may have no detail rows. Finalized
vouchers must still match their stored hash and balance by currency. The command
does not change its inputs; both output paths must be new files distinct from
each other and from every input.

List voucher status for one month or a full year, or search by exact subjournal
and voucher:

```sh
contable comprobantes situacion states.csv journal.csv 2025 01
contable comprobantes situacion states.csv journal.csv 2025 00 01 000001
```

`00` selects all months in the year. The CSV contains one row per voucher
currency with `debit_total` and `credit_total`; pending vouchers can have
different totals. A pending status with no detail has blank currency and totals.
The `description` and `conversion` columns are blank because the native status
and journal CSVs do not store the manual's general description or conversion
flag. Finalized vouchers must match their stored detail hash and balance by
currency. This checks native CSV integrity and does not establish screen-level
parity with Concar.

Count vouchers and journal lines by subjournal:

```sh
contable comprobantes totales states.csv journal.csv > voucher-totals.csv
```

The CSV contains `subjournal,voucher_count,line_count`. Voucher counts include
pending and finalized status rows; line counts include their journal detail
rows. A pending voucher with no details counts as one voucher and zero lines.
The command checks finalized hashes and balances before counting them. Its scope
is all vouchers in the supplied files.

Render the totals as a Typst report:

```sh
typst compile --root . --input data=../voucher-totals.csv \
  reports/reporte-totales-comprobantes.typ voucher-totals.pdf
```

The report lists voucher counts and journal line counts by subjournal, followed
by totals for all subjournals. It also renders when the CSV contains only its
header.

List all voucher numbers or only missing numbers between active vouchers:

```sh
contable comprobantes faltantes states.csv 2025-01 01 010001 010004 todos \
  > voucher-numbers.csv
contable comprobantes faltantes states.csv 2025-01 01 010001 010004 faltantes \
  > missing-vouchers.csv

typst compile --root . --input data=../missing-vouchers.csv \
  --input month=2025-01 --input subjournal=01 --input selection=faltantes \
  reports/comprobantes-faltantes.typ missing-vouchers.pdf
```

Voucher ranges use the native `MMNNNN` number form. Both range endpoints and
the month's first voucher must be active for the selected subjournal. This
matches the manual's selection and first-voucher conditions. The CSV labels
absent numbers as `missing`; native status files cannot distinguish a deleted
voucher from a number that was never used. The report does not claim legacy
output parity.

List vouchers by accounting month or subjournal and an inclusive voucher range:

```sh
contable comprobantes relacion states.csv journal.csv mes 2025-01 pendientes \
  000001 999999 > voucher-relation.csv
contable comprobantes relacion states.csv journal.csv subdiario 01 \
  000001 999999 > subjournal-relation.csv

typst compile --root . --input data=../voucher-relation.csv \
  --input scope=mes --input value=2025-01 --input selection=pendientes \
  --input voucher-start=000001 --input voucher-end=999999 \
  reports/relacion-comprobantes.typ voucher-relation.pdf
```

The monthly report accepts `todos`, `pendientes`, or `descuadrados`. The last
selection includes a voucher when any currency is unbalanced and prints all of
its currency totals. Subjournal mode includes pending and finalized vouchers;
the manual disables status selection in this mode. Voucher ranges compare the
stored text values, so use values with a consistent width. The CSV contains
`date,subjournal,voucher,currency,debit_total,credit_total,status,balance`.
Pending vouchers without details have blank totals and `no_details`. Finalized
rows must match their stored hash. The Typst layout is native; legacy report
layout and output parity are unverified.

Check the prerequisites for monthly consolidation:

```sh
contable consolidacion verificar states.csv journal.csv accounts.csv rates.csv 2024-03 \
  - annexes.csv document-types.csv
```

Append `centers.csv` when the journal contains cost-center codes, then the
annex and document type catalogs. Use `-` for a missing cost-center catalog.
`rates.csv` must contain a `US` rate dated on the first day of the month.

For this check, `states.csv` also requires a `date` column. The command checks
that every voucher header in the month is finalized and has matching details,
that every detail has a matching header and date, the vouchers balance, and the
details match their finalized hashes. It also requires the first-day `US` rate
for the month. It does not update account balances or generate automatic
postings.

Run a preview or definitive month close after the check passes:

```sh
contable consolidacion previo periods.csv states.csv journal.csv accounts.csv rates.csv 2024-03 \
  - annexes.csv document-types.csv > periods-preview.csv
contable consolidacion definitivo periods.csv states.csv journal.csv accounts.csv rates.csv 2024-03 \
  - annexes.csv document-types.csv > periods-closed.csv
```

Append `centers.csv` when the journal contains cost-center codes, then the
annex and document type catalogs. Use `-` for a missing cost-center catalog.

Both commands verify the rate and every voucher before recording period state.
`previo` records `P` and leaves the month open. `definitivo` records `D` and
closes it. Neither command stores account balances or generates automatic
destination entries.

Consult a month's consolidation state:

```sh
contable consolidacion consultar periods.csv 2024-03
```

The CSV columns are `month,status,date,time,user,type`. `P` means the month has
a preview run and remains open; `D` means it is closed through the latest
definitive month. A month without either state has blank status and type. The
period file does not record consolidation date, time, or user, so those fields
are blank. The legacy query displays them; matching that metadata remains
unimplemented.

Emit cumulative analytical balances through a consolidated month:

```sh
contable balance-comprobacion periods.csv states.csv journal.csv \
  accounts.csv rates.csv 2024-03 > balances.csv
contable balance-comprobacion periods.csv states.csv journal.csv \
  accounts.csv rates.csv 2024-03 101000 101999 MN > balances-mn.csv
contable balance-comprobacion periods.csv states.csv journal.csv \
  accounts.csv rates.csv 2024-03 --references annexes.csv document-types.csv
```

The first command emits every account and currency. The second selects an
inclusive account range and one exact currency. Use `-` for an open account
bound or to include every currency. The bounds compare as account-code strings,
including leading zeros. The command also accepts the earlier unfiltered form
with `centers.csv` immediately after the month. In the filtered form, append
`centers.csv` after the currency when the journal contains cost-center codes.
Append `--references annexes.csv document-types.csv` when chart settings enable
those voucher fields. Use `-` for a missing center catalog before
`--references`.

The command checks each month with journal or voucher-state rows through the
requested month. It applies the same first-day `US` rate and finalized-voucher
checks as consolidation. Filters narrow emitted rows; they do not skip
consolidation checks. The requested month must be previewed or at or before the
latest definitive month. The reference catalogs check configured annex and
document fields for each journal month.

The CSV contains one row per account and currency with journal activity through
the requested month. For example:

```csv
account,name,type,currency,debit,credit,debit_balance,credit_balance
101,Cash,A,MN,140.00,0.00,140.00,0.00
201,Liability,P,MN,0.00,100.00,0.00,100.00
```

Debit and credit are cumulative totals through the requested month. The balance
columns split the net amount by side. The command derives these values from the
journal on each run and leaves its inputs unchanged. Each currency appears in
a separate row. The command does not emit subtotal rows. Render the CSV as a
PDF with Typst:

```sh
typst compile --root / --input data=/tmp/balances.csv \
  --input month=2024-03 reports/balance-comprobacion.typ /tmp/balance.pdf
```

The template preserves CSV row order, displays the consolidated month, and
handles an empty report.

Show balances in moneda nacional and US dollars in one row per account:

```sh
contable balance-comprobacion monedas periods.csv states.csv journal.csv \
  accounts.csv rates.csv 2024-03 > balance-monedas.csv
contable balance-comprobacion monedas periods.csv states.csv journal.csv \
  accounts.csv rates.csv 2024-03 101000 101999 > balance-rango.csv
typst compile --root / --input data=/tmp/balance-monedas.csv \
  --input month=2024-03 reports/balance-comprobacion-monedas.typ \
  /tmp/balance-monedas.pdf
```

The CSV carries cumulative debit, credit, and balance columns for each
currency. Optional account bounds are inclusive. Append a cost-center CSV
after the month or account bounds when the journal has centers. Append
--references annexes.csv document-types.csv when chart settings enable those
fields; put the center CSV before that option, or pass - when it is not needed.
The report shows each currency's debit and credit balance without converting
one currency to the other. The manual offers an optional exchange-rate column
but does not identify the rate date or side, so this workflow leaves that
column out. Layout and result parity with the legacy report remain unverified.

Emit the register-level Sumas y saldos workpaper for one currency:

```sh
contable sumas-saldos periods.csv states.csv journal.csv accounts.csv \
  rates.csv 2024-03 MN N registral > sumas-saldos.csv
typst compile --root / --input data=/tmp/sumas-saldos.csv \
  --input month=2024-03 --input currency=MN --input include-order=N \
  --input level=registral --input form=132 \
  reports/sumas-saldos.typ /tmp/sumas-saldos.pdf
```

Use `S` to include accounts of order and `N` to omit them. The CSV includes
cumulative account balances and the account's Balance, P&L function, P&L nature,
and cost-format assignments. Append a cost-center CSV after the summary level
when the journal has centers; append `--references ANNEXES DOCUMENT_TYPES`
after the center when chart settings require those catalogs. Use `registral` for
account detail or `2`, `3`, or `4` to summarize by that many leading account
digits.
Each summary requires a matching `X` title account in the chart. The 80/132-
column choice is passed to Typst as `form=80` or `form=132`. The 80-column
layout separates movement and balance values from the account-format assignments;
132 columns shows all fields horizontally. The manual does not specify the exact
80-column split, so these native layouts have not been compared with legacy output.
Inventory-book calculations remain unimplemented.

Emit the accumulated analytical general balance from the standard Table 10 or
alternate Table 20 account format:

```sh
contable balance-general analitico periods.csv states.csv journal.csv \
  accounts.csv rates.csv formats.csv 2024-03 MN 10 > balance-general.csv
typst compile --root / --input data=/tmp/balance-general.csv \
  --input month=2024-03 --input currency=MN --input table=10 \
  reports/balance-general-analitico.typ /tmp/balance-general.pdf
```

The month must be consolidated. The command uses the account's
`balance_sheet_format` for Table 10 and `alternate_balance_sheet_format` for
Table 20, joined to the `table,code,name` format catalog. It includes accounts
of type `A` and `P` that have a matching nonblank format assignment and keeps
debit and credit balances in separate columns. Accounts without a matching
format row are omitted, as in the recovered legacy format-table join. Append a
cost-center CSV after the format table when the journal uses centers; append
`--references ANNEXES DOCUMENT_TYPES` after the center if chart settings
require those catalogs. Pass `-` before `--references` when no centers apply.

The manual identifies the report's cumulative month and analytical account
level. It does not specify the exact sign presentation, subtotals, or print
layout. Contable therefore reports each account's debit and credit balances
without adding format totals. The extended company-name option and Excel/Word
exports are not implemented. Legacy arithmetic and visual parity remain
unverified.

Emit the account-register analysis with previous balance and selected-month
movement:

```sh
contable balance-general analisis periods.csv states.csv journal.csv \
  accounts.csv rates.csv formats.csv 2024-03 MN 10 N \
  > balance-general-analysis.csv
typst compile --root / --input data=/tmp/balance-general-analysis.csv \
  --input month=2024-03 --input currency=MN --input table=10 \
  --input include-acm=N reports/balance-general-analisis.typ \
  /tmp/balance-general-analysis.pdf
```

The month must be consolidated. The report selects Table 10 or Table 20 and
emits accounts with activity in the selected fiscal year that have a matching
format assignment. `N` excludes accounts marked `inflation_adjustment=S`; `S`
includes them. For January, subjournal `00` is the previous balance and other
January entries are the month's movement. Later months carry the selected
fiscal year's earlier entries into the previous balance. The CSV keeps debit
and credit balances and monthly movements separate. Append a cost-center CSV
after `S|N` when the journal uses centers;
append `--references ANNEXES DOCUMENT_TYPES` after the center when chart
settings require those catalogs.

This preserves the manual's opening-balance case and ACM filter. It does not
infer format subtotals or the legacy report's signed display. The extended
company-name option, Excel/Word exports, and legacy arithmetic/layout parity
remain unimplemented or unverified.

Emit the general balance through each month of the fiscal year up to the
selected month:

```sh
contable balance-general doce-meses periods.csv states.csv journal.csv \
  accounts.csv rates.csv formats.csv 2024-06 MN 10 S 80 > balance-12.csv
typst compile --root / --input data=balance-12.csv \
  --input month=2024-06 --input currency=MN --input table=10 \
  --input measure=S --input form=80 \
  reports/balance-general-doce-meses.typ balance-12.pdf
```

The selected month needs a `P` or `D` consolidation record. Choose Table `10`
or `20`, currency `MN` or `US`, measure `S` for each month's ending balance or
`M` for monthly net movement, and form `80` or `132`. Values are signed (debit
positive, credit negative). January subjournal `00` supplies the initial
balance; other January entries are movement. Contable emits `A` and `P`
accounts with a matching format assignment. Table 10 uses
`balance_sheet_format`; Table 20 uses `alternate_balance_sheet_format`, joined
to the format catalog. The 80-column Typst layout places January–June and
July–selection on separate pages; 132 columns keeps the selected months
together. Append a cost-center CSV after the form when the journal uses
centers; append `--references ANNEXES DOCUMENT_TYPES` after the center when
chart settings require those catalogs. Pass `-` when no centers apply.

Format subtotals, the manual's extended company-name option, and direct legacy
output comparison remain unresolved. Typst replaces the legacy print and
spreadsheet output paths.

Emit the selected-month and year-to-date profit and loss activity by account:

```sh
contable ganancias-perdidas mes-acumulado periods.csv states.csv journal.csv \
  accounts.csv rates.csv formats.csv 2024-03 MN 11 ambos \
  > /tmp/ganancias-perdidas.csv
typst compile --root / --input data=/tmp/ganancias-perdidas.csv \
  --input month=2024-03 --input currency=MN --input table=11 \
  --input columns=ambos --input language=es \
  reports/ganancias-perdidas-mes-acumulado.typ /tmp/ganancias-perdidas.pdf
```

The month must be consolidated. Select currency `MN` or `US`, one of the
Function/Nature format tables `11`, `13`, `21`, or `23`, and `mes`,
`acumulado`, or `ambos` columns. Function and Nature use the account chart's
standard or alternate assignments and the `table,code,name` format catalog.
Function tables include type `G` accounts. Nature tables include account codes
starting with `6` through `9`, as required by chart-format validation.
Accumulated activity covers January through the selected month. January
subjournal `00` is an opening entry and is excluded from P&L activity. Append a
cost-center CSV after the column choice when the journal uses centers; append
`--references ANNEXES DOCUMENT_TYPES` after the center when chart settings
require those catalogs. Pass `-` when no centers apply.

The CSV keeps debit and credit activity separate. The manual and recovered
code do not establish the net rubric arithmetic, unspecified report
parameters, or extended company header. Table 3.20 output is not implemented;
the Typst report replaces print and spreadsheet output without claiming legacy
layout or arithmetic parity.

Emit account-level profit and loss analysis for the selected month:

```sh
contable ganancias-perdidas analisis periods.csv states.csv journal.csv \
  accounts.csv rates.csv formats.csv 2024-03 MN 11 N \
  > /tmp/ganancias-perdidas-analisis.csv
typst compile --root / --input data=/tmp/ganancias-perdidas-analisis.csv \
  --input month=2024-03 --input currency=MN --input table=11 \
  --input columns=mes --input include-acm=N --input language=es \
  reports/ganancias-perdidas-analisis.typ \
  /tmp/ganancias-perdidas-analisis.pdf
```

The month must be consolidated. Select currency `MN` or `US` and one of the
Function/Nature format tables `11`, `13`, `21`, or `23`. The legacy query
filters to `inflation_adjustment=N` when ACM is unchecked. Thus `N` includes
only accounts explicitly marked `N`; accounts marked `S` or left blank are
excluded. `S` includes accounts regardless of that flag. The output shows the
selected month's debit and credit activity using the table's eligibility rule:
type `G` for Function tables, account codes beginning `6` through `9` for
Nature tables. Append a cost-center CSV after the ACM choice when the journal uses centers;
append `--references ANNEXES DOCUMENT_TYPES` after the center when chart
settings require those catalogs. Pass `-` when no centers apply.

The manual and recovered CTGYP05 code establish the ACM filter and account
format join, but not net rubric totals, the extended company header, or print
layout. The report keeps debit and credit amounts separate and does not claim
legacy arithmetic or presentation parity.

Emit an eight-digit account balance for one currency and group the rows by
their first two account digits:

```sh
contable balance-comprobacion ocho periods.csv states.csv journal.csv \
  accounts.csv rates.csv 2024-03 10100000 10199999 MN > balance-ocho.csv
typst compile --root / --input data=/tmp/balance-ocho.csv \
  --input month=2024-03 --input currency=MN \
  reports/balance-comprobacion-ocho.typ /tmp/balance-ocho.pdf
```

The account bounds are inclusive. Select `MN` or `US`; this report does not
convert currencies. Append a cost-center CSV after the currency when the
journal has centers. Append `--references ANNEXES DOCUMENT_TYPES` when chart
settings require those catalogs, after the center CSV if present. The Typst
report groups active detail rows by their first two digits and does not add
synthetic subtotals. The manual mentions an extended company-name option, but
the native inputs do not yet carry company metadata. Legacy output parity and
the exact two-digit grouping layout remain unverified.

Emit cumulative balances grouped by two, three, or four leading account digits:

```sh
contable balance-comprobacion nivel periods.csv states.csv journal.csv \
  accounts.csv rates.csv 2024-03 2 MN > balance-2.csv
typst compile --root . --input data=balance-2.csv --input month=2024-03 \
  --input digits=2 --input currency=MN \
  reports/balance-comprobacion-nivel.typ balance-2.pdf
```

Choose `2`, `3`, or `4` for the title-account code width and `MN` or `US` for
one currency. The command uses cumulative journal totals through a consolidated
month. It combines debit and credit totals for each account prefix before
calculating the net balance. Each active prefix must have a matching `X` title
account in the chart. Append a cost-center CSV after the currency when the
journal contains centers. Append `--references annexes.csv document-types.csv`
when chart settings enable those voucher fields; put the center CSV before that
option, or pass `-` when it is not needed.

The CSV includes the title account, name, digit level, currency, cumulative
debit and credit, and the net balance split by side. For example:

```csv
account,name,level,currency,debit,credit,debit_balance,credit_balance
10,Activo,2,MN,100.00,20.00,80.00,0.00
20,Pasivo,2,MN,0.00,80.00,0.00,80.00
```

The Typst template renders the selected level and currency. The manual defines
the levels and currency selection but not subtotal rules, layout, or exact
legacy output parity; prefix grouping and report layout are native behavior.

## Document and annex balances

Query account documents or annex balances through a cutoff date:

```sh
contable documentos pendientes states.csv journal.csv accounts.csv 2024-03-31 \
  120000 479999 cost-centers.csv annexes.csv document-types.csv > pending.csv
contable documentos pendientes states.csv journal.csv accounts.csv 2024-03-31 \
  - - - annexes.csv document-types.csv --cancelados > documents.csv
contable documentos saldo-anexo states.csv journal.csv accounts.csv 2024-03-31 \
  120000 479999 - annexes.csv document-types.csv > annex-balances.csv
```

The account range is inclusive and compares account codes as text. Use `-` for
either open bound or when no cost-center catalog is needed. The report reads
finalized vouchers on or before the cutoff and checks their saved hashes,
account rules, and reference catalogs.
It derives results from journal CSV on each run; it does not need month-end
consolidation or a generated balance file. The cutoff uses voucher date, a
native choice because the manual does not say which date controls this report.
Only movements in the supplied journal are included; a separate opening
balance is not added.

`pendientes` reports accounts with balance level `3` and groups by account,
annex, document references, and currency. It omits zero-balance documents by
default; `--cancelados` includes them and labels them `cancelled`.
That label means the grouped journal balance is zero; it does not reproduce a
separate legacy cancellation state. `saldo-anexo` groups by account, annex, and
the journal currency for accounts with balance level `2` or `3`. Level `2`
balances aggregate journal movements directly by annex. Level `3` balances
aggregate document rows by annex. Each CSV row includes debit, credit, and the
signed net balance. The output headers are:

`pendientes`:

```csv
account,name,annex_type,annex,reference_annex,document_type,document_number,document_date,due_date,document_reference_2_type,document_reference_2_number,document_reference_2_date,currency,debit,credit,balance,status
```

`saldo-anexo`:

```csv
account,name,annex_type,annex,currency,debit,credit,balance
```

Amounts stay in the currency recorded on journal lines. These reports do not
convert currencies or produce the manual's bimonetary totals because voucher
conversion is not implemented. The manual does not identify which date controls
the cutoff, and §8.3.1 and §8.3.2 define the `Pendientes` selector differently.
This command follows §8.3.2 and includes documents with nonzero journal-currency
balances. Its native grouping uses stored document dates and reference fields;
legacy output parity is unverified. `Pendientes x Regularizar` is not
implemented because its foreign-exchange matching rule is not fully specified.

Render either report CSV as a PDF with Typst:

```sh
typst compile --root / --input data=/tmp/pending.csv \
  --input cutoff=2024-03-31 reports/documentos-pendientes.typ /tmp/pending.pdf
typst compile --root / --input data=/tmp/annex-balances.csv \
  --input cutoff=2024-03-31 reports/saldo-anexo.typ /tmp/annex-balances.pdf
```

The templates preserve CSV row order, show the cutoff date, and handle an
empty report. The pending-document PDF labels zero-balance rows `Cancelado`.

Reopen a closed month before reopening or writing vouchers in it:

```sh
contable consolidacion reabrir periods.csv 2024-03 > periods-open.csv
```

Reopening moves the `D` boundary to the previous month and drops preview rows
for the selected and later months. The manual sets the latest consolidation
date to the last day of the previous month. The CSV state stores that boundary
as a month.

After reopening the month, reopen a finalized voucher before editing it:

```sh
contable comprobantes reabrir periods-open.csv states.csv 01 000001 > states-pending.csv
```

The operation sets its status to `P` and clears its finalized hash. It rejects
vouchers in closed months. To migrate an older status CSV, add the
`finalized_hash` column, reopen each finalized voucher, and finalize it again
against its current details.

Maintain exchange rates in a CSV with columns `date,currency,buy,sell`:

```sh
contable tipo-cambio agregar rates.csv 2024-02-29 US 3.7123456 3.7600000 > rates-new.csv
contable tipo-cambio modificar rates-new.csv 2024-02-29 US 3.72 3.77 > rates-updated.csv
contable tipo-cambio eliminar rates-updated.csv 2024-02-29 US > rates-deleted.csv
contable tipo-cambio consultar rates-new.csv 2024-02-29 US
contable tipo-cambio emitir rates-new.csv 2024-02-29
contable tipo-cambio resolver M rates-new.csv 2024-02-29 US
contable tipo-cambio resolver F rates-new.csv 2024-02-29 US 2024-02-28 sell
contable tipo-cambio resolver C 2024-02-29 US 3.74
```

Rates are positive decimals with up to seven fractional digits. Each date and
currency pair is unique. The commands add, modify, delete, or look up one pair
and write CSV to standard output. Keep output in a different file from the
input. `US` stores a daily rate. `UZ` stores a closing rate and must use the
last day of the month. A rate for the first day of each month is required for
month-end close, and consolidation checks for it before recording period state.
`resolver` emits the rate selected by Table 17: `M` selects `buy`, `V` selects
`sell`, `F` selects `buy` or `sell` for the supplied rate date, and `C` reports
the supplied special rate. It selects a rate only; voucher amounts are not
converted. `emitir` prints each rate for
the requested date in currency order. It fails when the date has no rates.

Maintain the year-end closing rules from Table 07 in a CSV:

```csv
sequence,rule,description,voucher,operation,account,target_account
```

```sh
contable asientos-cierre importar cp1252 CCI01.DBF CID01.dbf > closing.csv
contable asientos-cierre emitir closing.csv 001 > closing-001.csv
contable asientos-cierre agregar closing.csv accounts.csv \
  001 01 "Transferir ventas" 001 T 70X 801101 > closing-new.csv
contable asientos-cierre listar closing-new.csv
contable asientos-cierre modificar closing-new.csv accounts.csv \
  1 001 01 "Transferir ventas" 001 T 70X 801101 > closing-updated.csv
contable asientos-cierre eliminar closing-updated.csv 1 > closing-deleted.csv
```

Sequence and voucher numbers use three digits. Rule numbers use two digits.
Descriptions allow up to 50 characters, matching the legacy CCI header field.
Each sequence can have multiple rules; its description, voucher number and
operation must match across those rows. A voucher number belongs to one
sequence. Operations are `T` (transfer), `S` (clear) and `X` (omit). `T`
requires a target account. `S` and `X` leave it blank; pass `-` for those
operations. Each source pattern must match at least one posting account. A `T`
target must be a posting account. The supplied table uses a final `X` as a
prefix pattern, such as `70X`; the native table keeps this pattern.

`importar` reads active rows from the legacy `CCI` header and `CID` detail
tables, ignores logically deleted rows, and writes native rules from active
detail rows. It omits header sequences with no active details, including the
manual closing entries. Choose `cp1252` or `cp850` for legacy text. Add an
accounts CSV to validate source and target references. Without one, the importer
preserves source rules even when the current chart does not contain those
accounts.
`listar` adds a one-based `row` column. Use that row for modify and delete.
`emitir` writes the rule rows for one selected sequence without the maintenance
row number. It fails when the sequence has no rule rows, including header-only
manual sequences omitted during import. CSV output does not model the legacy
report's line spacing. Render the listing as a Typst PDF:

```sh
contable asientos-cierre listar closing-new.csv > closing-list.csv
typst compile --root / --input data=closing-list.csv \
  reports/tabla-cierre.typ closing-list.pdf
```

The template labels each operation and lays out the configured rules. The
manual section names the closing-table report but does not provide recoverable
layout details, so legacy visual parity is unverified.
The commands write CSV to standard output and leave their inputs unchanged.

Prepare one closing sequence as a registration template after all months of
the year have been consolidated:

```sh
contable asientos-cierre generar \
  periods.csv states.csv journal.csv accounts.csv rates.csv closing.csv \
  2024-12 002 > closing-voucher.csv

contable comprobantes registrar \
  periods.csv states.csv journal.csv closing-voucher.csv accounts.csv \
  journal-new.csv states-new.csv subjournals.csv
```

The generator requires P/D consolidation for each month from January through
December and verifies finalized voucher hashes for every month with voucher
data. It reads the selected calendar year's journal balances, sets the
template date to December 31, uses subjournal `99`, and uses the voucher number
from the selected sequence. `S` reverses the matched source balances. `T`
reverses each matched source balance and posts the same signed amount to its
target. Account patterns ending in `X` match account prefixes. MN and US
balances are calculated and checked independently. The template retains the
journal's other detail fields, grouping by account and those fields. `X`
operation sequences are omissions and do not produce a voucher template.

The caller must follow the manual's sequence and consolidation order. If
December is definitively closed, reopen it before registering a generated
template. The command does not update journal, state, or consolidation files.
Its reversal and target-account calculation is a native rule: the manual does
not specify generated-line ordering, aggregation across detail dimensions, or
target metadata handling, and no populated legacy journal is available for
comparison. Legacy output parity remains unverified.

Import the Table 55 settings for exchange-difference regularization and build
the first-stage candidate file after consolidating the selected month:

```sh
contable asientos-diferencia-cambio importar CTG.csv > exchange-difference-parameters.csv
contable asientos-diferencia-cambio generar-diferencia \
  periods.csv states.csv journal.csv accounts.csv rates.csv \
  exchange-difference-parameters.csv 2024-03 > exchange-difference-candidates.csv
```

The importer keeps active Table 55 account, subjournal, gain, and loss settings.
Candidate generation requires the configured subjournal 55 and valid posting
accounts. It verifies consolidated months, finalized voucher hashes, balances,
and required exchange rates. It groups selected accounts at their configured
balance level and lists rows whose chart reference currency has a zero balance
while the other currency has a nonzero balance. The output is a CSV work file
for review. It does not generate the regularization voucher; the manual does
not define the gain/loss calculation or the generated line details. Legacy
parity is unverified, including the use of the chart's reference currency as
the account's original currency.

Render the first-stage candidate CSV for review with Typst:

```sh
typst compile --root / --input data=/data/exchange-difference-candidates.csv \
  --input month=2024-03 reports/asientos-diferencia-cambio.typ \
  /data/exchange-difference-candidates.pdf
```

The report shows each account and its balance dimensions, its configured
reference-currency balance, and the balance in the other currency. A
header-only CSV renders an empty result. This is a review report for the
candidate file. It does not replace the manual's optional print action for a
generated voucher.

Import Table 58 and calculate FASB52 adjustment candidates for an open month:

```sh
contable asientos-fasb52 importar CTG.csv > fasb52-parameters.csv
contable asientos-fasb52 calcular \
  periods.csv states.csv journal.csv accounts.csv rates.csv \
  fasb52-parameters.csv 2024-03 \
  --references annexes.csv document-types.csv > fasb52-candidates.csv
```

The importer keeps active Table 58 account, rate type, gain, loss, subjournal,
and closing-currency settings. The table must identify subjournal `56` and
closing currency `UZ`. Calculation requires preview consolidation for the
selected month, an open period, finalized vouchers through month end, and a UZ
rate dated on the month's last day. It uses each account's `M` buy rate or
`V` sell rate, groups balances at levels 1, 2, or 3, and calculates the other
currency balance from the configured reference currency. A level 2 bank account
with blank reference currency uses the matching annex currency. Supply both
reference files for level 2 or 3 accounts; level 3 calculations require both.

The candidate file reports current and target balances, the adjustment, and
the configured gain and loss accounts. It emits nonzero signed reference
balances when the rounded target differs from the current balance. Debit is
positive and credit is negative. Native calculation rounds to cents, half away
from zero. The manual does not define signed-balance handling, that rounding
rule, or the generated voucher lines, so this command does not choose a gain or
loss account or register a voucher. Legacy result parity remains unverified.
The manual also requires the Table 55 regularization first, but the native CSV
state does not record whether that process ran. It cannot confirm that
subjournal `56` is registered in the subjournal table.

Render the candidate CSV for review with Typst:

```sh
typst compile --root . --input data=fasb52-candidates.csv \
  --input month=2024-03 reports/ajuste-fasb52.typ fasb52-candidates.pdf
```

The report shows each account and its balance dimensions, reference and current
balances, closing rate, target, adjustment, and configured gain and loss
accounts. A header-only CSV renders an empty result. Invalid amounts, accounts,
currencies, rates, or row widths stop compilation. The report is a review aid;
it does not register an accounting voucher.

Check the documented prerequisites for an opening entry:

```sh
contable asientos-apertura validar \
  prior-periods.csv prior-states.csv prior-journal.csv prior-accounts.csv \
  prior-rates.csv current-periods.csv current-accounts.csv 2025-01-01 \
  - --references prior-annexes.csv prior-document-types.csv \
  > opening-plan.csv
```

The command requires prior December to be definitively consolidated. It repeats
the consolidation checks for every month with journal or status records through
December, including finalized, balanced vouchers, matching details and hashes,
and that month's first-day US rate. It requires the prior and current charts to
have the same account codes and the requested month to be open. Add the prior
`centers.csv` when the prior journal contains cost centers. Append
`--references prior-annexes.csv prior-document-types.csv` when
chart settings enable those voucher fields. Use `-` for a missing center
catalog before `--references`. It checks that accounts other than type `A`
(asset) or `P` (liability/equity) have zero net balance in each currency after
the prior close. The output gives the prior and current months and the reserved
subjournal: `00` for January or `92` for another month. It leaves all inputs
unchanged.

Generate separate voucher templates for each currency and register them with
automatic numbering:

```sh
contable asientos-apertura generar \
  prior-periods.csv prior-states.csv prior-journal.csv prior-accounts.csv \
  prior-rates.csv current-periods.csv current-accounts.csv 2025-01-01 MN \
  - --references prior-annexes.csv prior-document-types.csv > opening-mn.csv
contable comprobantes registrar-auto \
  current-periods.csv current-states.csv current-journal.csv opening-mn.csv \
  current-accounts.csv numbering.csv journal-mn.csv states-mn.csv \
  numbering-mn.csv subjournals.csv
```

Use `MN` or `US` for one voucher per currency. Use `AMBAS` to create one
bimonetary voucher template:

```sh
contable asientos-apertura generar \
  prior-periods.csv prior-states.csv prior-journal.csv prior-accounts.csv \
  prior-rates.csv current-periods.csv current-accounts.csv 2025-01-01 AMBAS \
  - --references prior-annexes.csv prior-document-types.csv \
  > opening-bimonetary.csv
contable comprobantes registrar-auto \
  current-periods.csv current-states.csv current-journal.csv \
  opening-bimonetary.csv current-accounts.csv numbering.csv \
  journal-bimonetary.csv states-bimonetary.csv numbering-bimonetary.csv \
  subjournals.csv
```

The command checks the same prerequisites as `validar`, then derives balances
for the selected currencies from finalized prior-year journal rows. It emits
balance accounts (`A` and `P`) as a voucher template. Rows with the same
account and reference details are netted. MN and US balances are kept separate
and checked independently. If one account has opposite debit/credit balances
across the two currencies, the template writes separate lines so each line has
one side. The date is the opening date; the subjournal is `00` in January and
`92` in another month. The voucher number is `AUTO`; `registrar-auto` assigns
one number to both currencies and writes one pending voucher. A mode with no
nonzero balances in its selected currencies produces an error. The template keeps
the journal's account, cost-center, annex, and document fields so the normal
registration checks still apply.

The native inputs do not identify whether the legacy final closing voucher 17
was processed, so the command cannot confirm that it remains unprocessed. The
manual requires the same plan of accounts in both years; the command compares
account codes, not names or settings. Legacy output parity remains unverified.
