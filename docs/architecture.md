# Architecture

The executable in [main.rs](../src/main.rs) routes commands to accounting,
legacy import, and reporting code.

For a native journal, [comprobantes.rs](../src/contabilidad/comprobantes.rs)
reads accounts and journal CSV, checks dates, and adapts the rows to the voucher
validator in [vouchers.rs](../src/vouchers.rs). The validator checks account
codes and balances using integer cents. For account totals,
[movements.rs](../src/movements.rs) sums the validated rows. For the journal
ledger, [libro_mayor.rs](../src/contabilidad/libro_mayor.rs) reads the same
inputs and calculates running movements. The commands write CSV to standard
output.

[plan_de_cuentas.rs](../src/contabilidad/plan_de_cuentas.rs) imports account
codes, names and types from an exported Concar chart. [export.rs](../src/export.rs)
exports legacy tables and [raw.rs](../src/raw.rs) preserves their original
bytes. [plan-de-cuentas.typ](../reports/plan-de-cuentas.typ) renders a native or
exported chart as a PDF.
