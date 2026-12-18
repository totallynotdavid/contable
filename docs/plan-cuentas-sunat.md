# SUNAT chart and account assignments

The PDT Renta Anual workflow uses a SUNAT account chart separate from the
company's accounting chart. The manual (§11.5.1, pp. 498–501) assigns each
SUNAT account a code, description, and indicator from 1 to 3.

Initialize a native CSV, or validate and import a source CSV that uses the
same columns:

```sh
contable plan-cuentas-sunat inicializar > sunat-accounts.csv
contable plan-cuentas-sunat importar downloaded-plan.csv > sunat-accounts.csv
```

The columns are `code,name,indicator`. Codes contain two to five digits, and
indicators are `1`, `2`, or `3`. SUNAT's [2025 Formulario Virtual 710 help](https://renta.sunat.gob.pe/sites/default/files/inline-files/COMPL2025_Ayuda%20FV_710_completo_2025_V22122025_0.pdf)
lists PCGE accounts with up to five digits. Indicator 1 stores REI debit and credit;
indicator 2 stores general-ledger sums and transfer/cancellation debit and
credit; indicator 3 also stores additions and deductions. Use the current
SUNAT plan as the input source. The manual does not specify its download file
format, so this command accepts the native CSV schema and does not parse an
Excel or DBF source.

The SQL menu item CTPLAB01 exposes the chart operations under its legacy name:

```sh
contable ctplab01 importar downloaded-plan.csv > sunat-accounts.csv
```

Use the same operation names and arguments as `plan-cuentas-sunat`.

Maintain the chart by writing each result to a new file:

```sh
contable plan-cuentas-sunat agregar sunat-accounts.csv 101 "Current assets" 2 \
  > sunat-accounts-new.csv
contable plan-cuentas-sunat modificar sunat-accounts-new.csv 101 102 \
  "Cash and cash equivalents" 2 > sunat-accounts-newer.csv
contable plan-cuentas-sunat eliminar sunat-accounts-newer.csv 102 \
  > sunat-accounts-final.csv
```

`consultar FILE CODE` selects one exact code. `buscar FILE TEXT` finds a
case-insensitive substring in the code or description. `ordenar FILE` orders
by description, then code; `listar FILE` emits rows in their stored order.
All commands write CSV to standard output. They leave their input files
unchanged.

Assign company accounts to SUNAT accounts (§11.5.2) in a separate CSV:

```sh
contable plan-cuentas-sunat asignaciones inicializar > sunat-assignments.csv
contable plan-cuentas-sunat asignaciones asignar accounts.csv sunat-accounts.csv \
  sunat-assignments.csv 4011 401 > sunat-assignments-new.csv
contable plan-cuentas-sunat asignaciones listar accounts.csv sunat-accounts.csv \
  sunat-assignments-new.csv
contable plan-cuentas-sunat asignaciones eliminar sunat-assignments-new.csv 4011 \
  > sunat-assignments-final.csv
```

The mapping file has `company_account,sunat_account` columns. `asignar` checks
both codes against their chart files. It replaces the existing mapping for a
company account or appends a new one; several company accounts may map to one
SUNAT account. `eliminar` removes one company's mapping. `listar` joins account
codes to names and emits `company_account,company_name,sunat_account,sunat_name`.
The SQL menu module CTBALS03 has the same operations under its legacy name:

```sh
contable ctbals03 inicializar > sunat-assignments.csv
contable ctbals03 asignar accounts.csv sunat-accounts.csv sunat-assignments.csv \
  4011 401 > sunat-assignments-new.csv
contable ctbals03 listar accounts.csv sunat-accounts.csv sunat-assignments-new.csv
```

The manual says used company accounts need SUNAT equivalents. These commands
maintain the mappings but do not identify used accounts. The December
trial-balance preview checks those mappings and lists any used company accounts
that remain unassigned:

```sh
contable plan-cuentas-sunat pendientes PERIODS STATES JOURNAL ACCOUNTS RATES \
  SUNAT_ACCOUNTS ASSIGNMENTS YYYY COST_CENTERS|- ANNEXES|- DOCUMENT_TYPES|- \
  > unassigned-accounts.csv
contable plan-cuentas-sunat previo PERIODS STATES JOURNAL ACCOUNTS RATES \
  SUNAT_ACCOUNTS ASSIGNMENTS YYYY COST_CENTERS|- ANNEXES|- DOCUMENT_TYPES|- \
  > sunat-preview.csv
```

The SQL menu item CTBALS01 exposes the same preview under its legacy name:

```sh
contable ctbals01 previo PERIODS STATES JOURNAL ACCOUNTS RATES \
  SUNAT_ACCOUNTS ASSIGNMENTS YYYY COST_CENTERS|- ANNEXES|- DOCUMENT_TYPES|- \
  > sunat-preview.csv
```

This route emits the shared CSV preview. SQL persistence and the legacy output
file layout remain unverified.

All three commands require December to be consolidated and verify finalized
vouchers through that month. `pendientes` lists used company accounts without
SUNAT mappings. Both preview commands require mappings for every company
account used in the selected year. They emit every SUNAT account once per
currency with these columns:

```csv
sunat_account,sunat_name,indicator,currency,opening_debit,opening_credit,movement_debit,movement_credit,transfer_debit,transfer_credit,rei_debit,rei_credit,additions,deductions
```

Indicator 2 receives opening amounts
from subjournal 00 and current-year movement totals from other subjournals;
indicator 3 receives current-year movement totals. Other indicator-specific
amounts remain blank for review.

The preview keeps MN and US separate. The manual does not specify the currency
combination or conversion used by the legacy report. The generated CSV is a
review workpaper, not a PDT import file. It writes to standard output; redirect
to a new file until you are ready to discard earlier manual edits. A regenerated
preview resets calculated values and leaves manual adjustment fields blank.
Transfer/cancellation calculations and exact legacy screen and output parity
remain unverified.

Maintain the generated workpaper with CTBALS02 (§11.5.4):

```sh
contable ctbals02 listar sunat-preview.csv > sunat-review.csv
contable ctbals02 consultar sunat-review.csv 101 MN
contable ctbals02 buscar sunat-review.csv "caja"
contable ctbals02 modificar sunat-review.csv 101 MN transfer_debit 15.00 \
  > sunat-review-next.csv
contable ctbals02 eliminar sunat-review-next.csv 101 US \
  > sunat-review-final.csv
contable ctbals02 listar sunat-review-final.csv > ctbals02-report.csv
typst compile --input data=ctbals02-report.csv --input exercise=2024 \
  reports/ctbals02.typ \
  ctbals02-report.pdf
```

The report exercise label is supplied to Typst because the preview CSV does not
store its source year.

Modification fields use the CSV names. Indicator 1 permits REI debit/credit;
indicator 2 permits opening, exercise movement, and transfer/cancellation
debit/credit; indicator 3 permits exercise movement, transfer/cancellation,
additions, and deductions. The two `adjustment_*` fields preserve the NIIF
adjustment controls recovered from the CTBALS02 edit form. The 2015 manual does
not describe those controls; SUNAT's 2024 Form 0710 instructions describe NIIF
adjustments as a separate amount that is excluded from exercise movement.
Legacy 14-column preview CSV files remain readable, and maintenance writes the
current 16-column schema.

Generate the text import from the maintained MN rows. The command writes a new
file in the output directory and refuses to overwrite an existing file:

```sh
contable ctbals02 pdt sunat-review-final.csv MN 0710 20123456789 2024 output/
```

The name is `PDT_CODE` + 11-digit RUC + year + `.txt`, as in the manual's
§11.5.4 filename rule. The importer row uses the nine fields and order in the
historical PDT 0654 instructions: account, sums-major debit/credit,
transfer/cancellation debit/credit, additions, deductions, and REI debit/credit.
Indicator 2 sums opening and exercise movement for the sums-major fields;
indicator 3 uses exercise movement; indicator 1 uses REI. The prior balance
workpaper retains every SUNAT account, including zero-value accounts, as the
manual requires (§11.5.4, p.507). The PDT import omits rows with no information
and skips SUNAT account `89`, matching the import instructions and recovered
handler (`decompiled.vb:521877–521959`). The command requires whole-sol amounts
and does not round cents.
It accepts MN only because the presentation-currency conversion is not
documented. Nonzero NIIF adjustments block export because the import layout has
no verified mapping for them. [SUNAT's 2025 Form 0710 instructions](https://renta.sunat.gob.pe/sites/default/files/inline-files/COMPL2025_Ayuda%20FV_710_completo_2025_V22122025_0.pdf#page=65)
show a nine-field text example, while the [SUNAT PDT 0654 import
instructions](https://www2.sunat.gob.pe/pdt/pdtModulos/independientes/renta2004/balance/balanceComprobacion.pdf)
document the field order and 12-digit amount limits. The Concar manual's
year-specific form codes do not establish whether that layout stayed unchanged
for every year. Exact PDT-code compatibility, CONCAR conversion, rounding,
NIIF mapping, and printed-layout parity remain unverified.
