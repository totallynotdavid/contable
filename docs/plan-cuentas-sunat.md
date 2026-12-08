# SUNAT chart maintenance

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

This module maintains the independent SUNAT chart only. Account assignments
from the company chart (§11.5.2), the December trial-balance preview (§11.5.3),
and the editable balance/export file (§11.5.4) remain separate work. The source
catalog and legacy screen behavior have not been compared with a populated
Concar installation.
