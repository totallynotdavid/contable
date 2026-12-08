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

The columns are `code,name,indicator`. Codes contain two to four digits, and
indicators are `1`, `2`, or `3`. Indicator 1 stores REI debit and credit;
indicator 2 stores general-ledger sums and transfer/cancellation debit and
credit; indicator 3 also stores additions and deductions. Use the current
SUNAT plan as the input source. The manual does not specify its download file
format, so this command accepts the native CSV schema and does not parse an
Excel or DBF source.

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

Both commands require December to be consolidated and verify finalized vouchers
through that month. `previo` requires a mapping for every company account used
in the selected year. It emits every SUNAT account once per currency with
these columns:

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
Transfer/cancellation calculations, the editable balance/export workflow
(§11.5.4), and exact legacy screen and output parity remain unimplemented or
unverified.
