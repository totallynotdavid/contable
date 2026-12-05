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

[ctbanc02.rs](../src/contabilidad/ctbanc02.rs) selects journal lines through
the bank account's `annex` code and ledger account. It filters by voucher date,
applies the report's three sort orders, and writes detail and currency totals
to CSV along with the selected filters. [ctbanc02.typ](../reports/ctbanc02.typ)
renders those details, filters, and totals.

[ctbanc01.rs](../src/contabilidad/ctbanc01.rs) matches journal movements to
the bank registry and derives previous-day and selected-day balances by the
bank account's currency. It writes CSV with the requested date and currency
filter. [ctbanc01.typ](../reports/ctbanc01.typ) renders those balances.

[periodos.rs](../src/contabilidad/periodos.rs) owns the `month,status` CSV for
monthly consolidation state. `P` records a preview and leaves the month open;
`D` records a definitive close and closes that month and earlier months.
The file has at most one `D` row, which marks the latest closed month. Reopening
a month moves that boundary to the previous month and drops preview rows.
`consolidacion::previo` records `P`; `definitivo` validates vouchers and advances
the `D` boundary; `reabrir` moves the boundary back. `periodos::validar_abierto`
blocks voucher changes through that boundary. `periodos::consultar` reports a
month's P/D state; dates, times, and users are blank because the native state
file does not store those fields. The consolidation path checks the
rate table through [tipo_cambio.rs](../src/contabilidad/tipo_cambio.rs) before
it writes period state. That module owns rate lookup and daily rate reporting.
[balance_comprobacion.rs](../src/contabilidad/balance_comprobacion.rs) verifies
the contributing months and derives account balances from finalized journal
rows on demand. It writes a cumulative CSV for the requested month and does not
store a separate balance table. Account range and currency filters narrow the
emitted rows. `emitir_monedas` pivots cumulative balances into MN and US columns
per account and renders them through
[balance-comprobacion-monedas.typ](../reports/balance-comprobacion-monedas.typ).
The report omits the manual's optional exchange-rate column because its date
and rate side are unspecified. The consolidation commands do not generate
automatic destination entries. The `nivel` inquiry groups cumulative totals by
two, three, or four leading account digits, requires the matching `X` title
account, and renders through
[balance-comprobacion-nivel.typ](../reports/balance-comprobacion-nivel.typ).
Its grouping and layout have no verified legacy output comparison.
[balance_comprobacion_ocho.rs](../src/contabilidad/balance_comprobacion_ocho.rs)
reuses the analytical balances for the eight-digit report's account range and
currency selection. Its Typst report groups detail rows by the first two
account digits; the manual's exact grouping layout and extended company name
are not implemented.
[sumas_saldos.rs](../src/contabilidad/sumas_saldos.rs) joins register-level
balances with each account's Balance, P&L function, P&L nature, and cost-format
assignments. It can omit off-balance accounts. Title-level aggregation and the
subtitle aggregation use matching `X` title accounts. Inventory-book
calculations and the legacy worksheet formulas remain open. The Typst report
supports an 80-column layout that separates movement and balance fields from
format assignments and a 132-column layout that shows all fields horizontally.
The manual does not specify its 80-column split, so report parity is unverified.
[documentos_pendientes.rs](../src/contabilidad/documentos_pendientes.rs)
derives document and annex balances from finalized journal CSV through a cutoff
date. It verifies voucher hashes and reference catalogs without requiring a
month-close run. `pendientes` reports balance-level-3 accounts. `saldo-anexo`
aggregates balance levels 2 and 3 by annex and journal currency. Neither report
converts amounts or matches foreign-exchange regularizations.

[plan_de_cuentas.rs](../src/contabilidad/plan_de_cuentas.rs) imports account
codes, names and types from an exported Concar chart. It owns native chart
settings for balance levels, annex types, document references, due dates,
reference currency, cost-center and area requirements, inflation-adjustment
flags, primary and alternate report formats, manual or automatic registration,
payment-method and tax-rate settings, and fixed debit and credit destinations.
It maps the corresponding `CPL` fields to native columns. Unmapped fields keep
a `legacy_*` prefix. The area flag is restricted to element 10 accounts. The
inflation-adjustment flag records the account setting; its workflow remains
unimplemented. Payment-method and tax reporting are also not implemented. The
`configurar-control` command checks annex type codes against the catalog owned
by [anexos.rs](../src/contabilidad/anexos.rs). [formatos_cuenta.rs](../src/contabilidad/formatos_cuenta.rs)
imports active Table 10–13 and 20, 21, 23, 71, and 72 account-format codes. The
primary and alternate format commands check each code against its table and
the account eligibility required by the manual. `PFORRE1` to Table 12,
`PFOR01` to Table 71, and `PFOR02` to Table 72 follow matching codes in the
supplied chart. `PFOR03`–`PFOR05` map to alternate balance, function, and nature
formats from Tables 20, 21, and 23. The supplied chart has no assignments for
these fields and their catalogs are empty, so no populated runtime example is
available. Legacy runtime behavior remains unverified.
[subdiarios.rs](../src/contabilidad/subdiarios.rs) imports active Table 02 rows
and owns the native `code,name` catalog. It protects the six manual-listed
system codes from maintenance, checks journal and numbering references before
deletion, and validates new voucher subjournals. The validator recognizes the
manual-listed codes as built-ins if an export omits one; it does not add a
synthetic row to the catalog. Automatic numbering accepts the same one- or
two-character alphanumeric codes.
[numeracion_comprobantes.rs](../src/contabilidad/numeracion_comprobantes.rs)
validates maintained and existing counters against that catalog, and
[comprobantes.rs](../src/contabilidad/comprobantes.rs) passes the same catalog
when it assigns numbers during automatic registration.
[comprobantes.rs](../src/contabilidad/comprobantes.rs) enforces cost-center and
manual-registration settings when users add or edit vouchers. Registration
expands manual MN/US amounts into native currency rows. Its status inquiry
selects vouchers by year, month, and optional exact key from the state
and journal CSVs, verifies finalized hashes and currency balances, and leaves
general description and conversion blank because neither CSV stores those
fields. Its `eliminar` command checks the open month, then writes the remaining
journal and status rows to separate new files. It verifies finalized details
before removing them. Its `registrar` and `registrar-auto` commands validate a
new voucher and add its pending status row while writing the merged journal and
updated statuses to separate new files. The automatic command also advances the
numbering CSV. Voucher add, modification, and registration commands require the
Table 02 catalog and reject unknown subjournal codes. Its `copiar` command
selects source detail by date, subjournal,
and voucher, then emits a bimonetary registration template with the same
currency amounts and a new date. It does not apply currency conversion or copy
header description metadata. Its `reporte_totales` command counts status rows
and journal lines by subjournal, including pending vouchers. The
[reporte-totales-comprobantes.typ](../reports/reporte-totales-comprobantes.typ)
template renders these counts with per-subjournal and overall totals. Its
visual parity with a legacy report has not been checked. The
[faltantes.rs](../src/contabilidad/comprobantes/faltantes.rs) child reports
missing native voucher numbers between active endpoints and enforces the
manual's first-number condition. Its Typst template renders the selected range;
native status data cannot prove that a gap was caused by deletion. The
[relacion.rs](../src/contabilidad/comprobantes/relacion.rs) child filters the
manual's voucher relationship report by month or subjournal, inclusive voucher
range, and status. It reports debit and credit totals by currency and checks
finalized hashes. The
[relacion-comprobantes.typ](../reports/relacion-comprobantes.typ) template
renders the derived CSV; its layout has no verified legacy comparison. Its
[detalle.rs](../src/contabilidad/comprobantes/detalle.rs) module validates
configured annexes and document references against the native annex and
document type catalogs. It maps the legacy detail field `DMEDPAG` to the native
`payment_method` column and requires it when `PVMEDPAG` is enabled in the chart.
It enforces the legacy field's eight-byte limit. The
[tipos_pago_programa.rs](../src/contabilidad/tipos_pago_programa.rs) module
imports Table 51, maintains the PGP program-to-method selections, and validates
payment methods for a newly added voucher when its PGP table, module, and
program are supplied. The submitted voucher is checked against Table 51 and
that selection; existing journal rows are not reinterpreted with the supplied
program context. Add, modify, register, and automatically numbered voucher
commands accept this context. It is not persisted in the journal, so callers
must supply it for every mutation. Formato 1.2 output remains unimplemented.
[tipos_documento.rs](../src/contabilidad/tipos_documento.rs) imports active
Table 06 and Table 15 rows from the exported `CTG` table. It separates Table
15's debit/credit side from its fixed-width description. Chart loading checks
fixed destination references. `PVCONBAN` selects Table 15 for document type
validation; other accounts use Table 06. Reference currency is stored in the
chart. The
[conversion.rs](../src/contabilidad/comprobantes/conversion.rs) child converts
a single-currency template into a bimonetary registration template with one
voucher rate, and converts 5.2 detail rows with per-line Table 17 M/V/C/F
selection or manual MN/US amounts. Both paths use the shared exchange-rate CSV
and fixed-point rate scale. The 5.2 F input explicitly selects buy or sell
because the manual does not name a side. Voucher state does not retain
conversion metadata. The manual's MN-to-US multiplication wording conflicts
with the native rate convention, and legacy output parity is unverified.
[conciliacion.rs](../src/contabilidad/conciliacion.rs) imports Table 16
reconciliation categories. Its `estados_cuenta` child verifies native statement
headers and movements against bank-account and Table 15 CSVs. It derives
currency and movement side from those catalogs and compares header charges and
credits with movement totals. It does not calculate the legacy final balance.
Header add, modify, and delete commands emit replacement CSVs. Modifications
revalidate linked movement dates, and deletion is blocked while movements
remain. Search and exact consultation read the validated headers and include
currency derived from the bank-account catalog.
The `relacion` command filters statement headers by an inclusive number or bank
range, `balance_date`, and currency, then emits a CSV with the derived currency.
The [relacion-estados-cuenta.typ](../reports/relacion-estados-cuenta.typ)
template renders that CSV as a printable statement-list report.
The `imprimir` command uses the same inclusive number or bank range and
`balance_date` filter, then emits each selected statement header and its
validated Table 15 movement details. The
[impresion-estados.typ](../reports/impresion-estados.typ) template renders the
header and movement rows as a printable report.
Statement-movement add, modify, and delete commands validate rows against the
selected monthly statement and Table 15 types, then emit a replacement movement
CSV. New rows start in situation `P`; the separate `situacion` command changes a
row to `P` (pending) or `R` (for manual reconciliation). Eight-column movement
CSVs remain readable as `P`, and writes use the nine-column schema. The detail
report includes each movement's situation.
Its `movimientos_contables` child derives the selected month's bank-ledger rows
from validated journal CSV, using the configured bank ledger account and Table
15 side. It emits a CSV instead of persisting legacy reconciliation state;
currency conversion and ambiguous bank-to-ledger mappings remain unsupported.
The `corregir` command changes a selected accumulated movement's Table 15
document type, number, or document date in a derived CSV. It checks that the
movement key is unique and that a replacement type keeps the accounting side;
it does not persist legacy reconciliation state.
The `eliminar` command filters one accounting month from a combined movement
CSV so the month can be accumulated again after voucher edits. It validates
that each row's voucher date belongs to its accounting month.
Its `proceso` child compares one validated bank statement with those accounting
movements. It first applies the optional manual-pairs CSV, after checking each
pair's selectors, uniqueness, amount, side, and pending status. It excludes
statement items in situation `R` from automatic matching and reports unmatched
ones as `REQUIERE_MANUAL`; manual pairs can select them. Definitive history
stores each statement situation so unmatched `R` items retain it when carried
forward. It cancels only mutually unique
matches and leaves duplicates pending. For non-cheques it uses document date,
a native choice because the manual does not identify which accounting date
field the legacy matcher reads. It also requires debit/credit side equality.
This produces a preview, not persisted reconciliation. The manual's repeatable
preliminary (`P`) run remains a repeatable preview. Within a year, history lets
the comparison carry pending statement and accounting rows from the bank's
latest definitive run into the selected month. At a year boundary, the first
comparison with prior-year history requires a `TRANSFER` record for the prior
December run. Carried
statement items keep a stable `CF:` identifier so manual pairs can select them
without colliding with current statement item numbers; that prefix is reserved.
The [estado.rs](../src/contabilidad/conciliacion/estado.rs) child owns the
history transitions. It reads the prior 23-column history with statement
situation defaulted to `P`, and writes the current 24-column schema.
`definitivo` appends `RUN` and `ROW` snapshot records;
`desconciliar` removes selected snapshots and may retain manual matches as
`MANUAL` records; undoing all runs with `N` removes retained manual records.
Its control query lists each definitive run and the next per-bank run number,
with a case-insensitive substring search over bank, month, run, or statement.
`transferir_pendientes` appends a `TRANSFER` record only when the latest run is
the prior December. The transfer record points to that run; it does not copy
its `ROW` records. Undoing the referenced run removes its transfer record. The
caller replaces the full history CSV with each command's output and must
serialize definitive, undo, and transfer updates; concurrent writers are not
coordinated. The snapshots do not store currency, so
carry-forward assumes a bank account's currency stays unchanged. The store does
not establish legacy state parity. Table 16 category assignment remains
outside the comparison. Its
[carga_inicial](../src/contabilidad/conciliacion/carga_inicial.rs) child owns
the native CSV of pending entries from the month before reconciliation starts,
keyed by bank, voucher and sequence. It copies each entry's ledger account and
currency from the bank account registry and its side from Table 15, and assigns
subjournal `90` and status `P`. It validates every stored row on each read. The
[reporte_documentos.rs](../src/contabilidad/conciliacion/reporte_documentos.rs)
child filters validated initial entries by inclusive bank and accounting-date
ranges and returns their CSV; the
[carga-inicial-conciliacion.typ](../reports/carga-inicial-conciliacion.typ)
template renders that data as a landscape report. The
`proceso` child reads these entries for a bank's first comparison when history
has no definitive run. The [workflow guide](workflows.md) documents the command
contract.
The [consultas.rs](../src/contabilidad/conciliacion/consultas.rs) child derives
accounting movement situation from the latest matching history row. The
`reporte_documentos` child reuses that result to select pending accounting
movements by inclusive bank and voucher-date ranges. The
[Typst report](../reports/movimientos-pendientes-conciliacion.typ) renders the
filtered CSV; the manual does not identify the legacy date field or layout.
The same child uses `movimientos_estado_banco` to filter validated bank
statement movements by their statement date and bank range, retaining each
movement's latest reconciliation situation. The
[Typst report](../reports/movimientos-estado-cuenta-conciliacion.typ) renders
those rows. Legacy report layout remains unverified.
The manual-selection report filters `MANUAL` matched rows from a validated
comparison CSV by bank and statement movement date. It checks the match status,
amounts, and debit/credit side before rendering them through
[Typst](../reports/movimientos-conciliacion-manual.typ). The manual does not
specify the date field or report layout.
[reportes.rs](../src/contabilidad/conciliacion/reportes.rs) uses bank registry
currencies and each bank's latest definitive rows for the cancellation report;
the [cancelacion-documentos.typ](../reports/cancelacion-documentos.typ)
template renders canceled and pending documents. The manual does not specify
which period to report.
The [bank movement report][bank-movement-report] reads bank account details
from [cuentas_bancos.rs](../src/contabilidad/cuentas_bancos.rs) and selects the
latest recorded period from [periodos.rs](../src/contabilidad/periodos.rs). It
calls the [trial balance][trial-balance] for current and prior month totals.
The [Typst template](../reports/movimiento-contable-bancario.typ) renders its
CSV output.
[bank-movement-report]:
  ../src/contabilidad/conciliacion/movimiento_contable_bancario.rs
[trial-balance]: ../src/contabilidad/balance_comprobacion.rs
The [reconciliation summary][reconciliation-summary] reads validated history
from [estado.rs](../src/contabilidad/conciliacion/estado.rs), uses bank
registry currencies, and aggregates the latest processed month by bank. Its
[Typst template](../reports/resumen-conciliacion.typ) renders the counts and
amounts.
[reconciliation-summary]:
  ../src/contabilidad/conciliacion/resumen_conciliacion.rs
The [pending comparison report][pending-comparison] reads validated definitive
history and bank registry currencies, selects the latest run per bank, and
filters for pending rows. Its [Typst template](../reports/pendientes-comparativo.typ)
renders bank, period, statement, document details, amounts, situation, and
match result. The manual does not specify a period rule or report layout, so
latest-run selection and visual parity remain unverified.
[pending-comparison]:
  ../src/contabilidad/conciliacion/pendientes_comparativo.rs
The [bank movement inquiry][bank-movement-inquiry] combines accumulated bank
movements with validated history. The latest history row for each voucher key
sets its `C` or `P` situation; a later run that omits a cleared movement leaves
its `C` status intact. Movements with no definitive match remain pending. Its
query option uses a case-insensitive substring over displayed fields, a native
search rule not specified by the manual.
[bank-movement-inquiry]:
  ../src/contabilidad/conciliacion/consultas.rs
The [statement movement inquiry][statement-movement-inquiry] validates bank
statement and movement CSVs, then derives `C`/`P` from definitive history. It
maps carried `CF:` identifiers to the original statement item so later
reconciliation updates that item's status. Search uses a native
case-insensitive substring over displayed fields.
[statement-movement-inquiry]:
  ../src/contabilidad/conciliacion/consultas.rs
[cuentas_bancos.rs](../src/contabilidad/cuentas_bancos.rs) imports and maintains
the bank account registry from `PCU`, preserving unmapped fields under
`legacy_*`. New and modified records validate their ledger account against the
chart.
[anexos.rs](../src/contabilidad/anexos.rs) imports Table 07 and the `CAN`
annex table from exported CSV, owns the native annex-type and identity files,
and preserves unmapped legacy columns. It validates annex types, keys, names,
references, RUC, currency, and status for new entries. Voucher rows do not yet
reference annexes, and the module does not store the manual's person, document,
or address details from `CAO`.
[asientos_cierre.rs](../src/contabilidad/asientos_cierre.rs) imports legacy
CCI/CID closing tables and owns the native year-end closing-rule CSV, checking
its account references against the chart. Its `generar` command prepares one
December closing voucher at a time from consolidated, finalized annual journal
balances. It reverses source balances for `S` and offsets them to configured
targets for `T`, preserving detail fields and balancing MN and US separately.
This is a native calculation; the manual and empty sample journal do not
establish exact legacy aggregation or line ordering. `X` operation sequences
are not generated.
[asientos_apertura.rs](../src/contabilidad/asientos_apertura.rs) validates the
documented prerequisites for an opening entry. It checks prior December's
definitive consolidation, repeats consolidation checks for every month with
records through December, checks account-code continuity, and requires an open
target month. It rejects nonzero closing balances on accounts outside the
balance types `A` and `P`. Its `generar` command emits registration templates
from finalized balance-account rows grouped by account and journal detail
fields. Separate MN or US vouchers and one combined bimonetary voucher are
supported; the currencies balance independently.
[asientos_diferencia_cambio.rs](../src/contabilidad/asientos_diferencia_cambio.rs)
imports Table 55 and derives the manual's first-stage exchange-regularization
candidates from finalized, consolidated journal rows. It groups balances by
the account's configured balance level and selects rows where the reference
currency is zero and the other currency is nonzero. It emits a CSV work file;
voucher calculation and registration remain unimplemented because the manual
does not specify the gain/loss math or generated line details. Using the chart
reference currency as the original currency is a native interpretation and
needs comparison with a populated legacy result.
[asientos-diferencia-cambio.typ](../reports/asientos-diferencia-cambio.typ)
renders those candidates as a review report; it does not print a generated
voucher or claim parity with the legacy print action.
[asientos_fasb52.rs](../src/contabilidad/asientos_fasb52.rs) imports Table 58
and calculates month-end adjustment candidates from finalized balances, the
configured reference currency, and the UZ close rate. Its signed balances and
cent rounding are native rules; it does not select gain/loss postings or
register vouchers. [ajuste-fasb52.typ](../reports/ajuste-fasb52.typ) renders
the candidate CSV for review and validates its report fields; visual parity
with the legacy print step is unverified.
[comprobantes.rs](../src/contabilidad/comprobantes.rs) assigns the number and
writes the pending state and journal rows.
The native inputs cannot prove that the legacy final closing voucher was left
unprocessed.
[centros_costo.rs](../src/contabilidad/centros_costo.rs) owns the `code,name`
cost-center CSV and checks journal and transfer-table references before deletion.
[ctcost07.rs](../src/contabilidad/ctcost07.rs) validates a consolidated month,
selects an inclusive center range, and aggregates finalized journal debit and
credit by center and Table 12 cost format. The [Typst report](../reports/ctcost07.typ)
renders the monthly rubric workpaper. Its output keeps debit and credit
separate; exact legacy subtotals and sign presentation remain unverified.
[ctcost08.rs](../src/contabilidad/ctcost08.rs) validates a consolidated month,
selects a currency and inclusive center range, and builds a partial workpaper
from finalized costed journal rows. It groups by Table 12 format, two-digit
account title, and register account. It retains debit and credit separately.
The [Typst report](../reports/ctcost08.typ) renders rubric and account subtotal
views. Expense filtering, legacy signs, subtotal semantics, and line order are
not established by the available sources.

[ctcost31.rs](../src/contabilidad/ctcost31.rs) validates the consolidated months
through the selected month and emits monthly debit and credit columns by center
and Table 12 cost format. Its [Typst report](../reports/ctcost31.typ) can start
each center on a new page. The output keeps debit and credit separate because
legacy net-sign and subtotal rules remain unknown.
[transferencias.rs](../src/contabilidad/transferencias.rs) owns transfer-table
CSV maintenance and validates center and account references. It does not create
postings; automatic destination and transfer-table postings are future
consolidation work. [export.rs](../src/export.rs) exports legacy tables and
[raw.rs](../src/raw.rs) preserves their original bytes.
[plan-de-cuentas.typ](../reports/plan-de-cuentas.typ) renders a native or
exported chart as a PDF. [libro-diario.typ](../reports/libro-diario.typ) and
[libro-mayor.typ](../reports/libro-mayor.typ) render journal and ledger CSVs.
[tabla-cierre.typ](../reports/tabla-cierre.typ) renders the configured closing
rules from the `asientos-cierre listar` output.
[anexos.typ](../reports/anexos.typ) renders the native annex list.
[balance-comprobacion.typ](../reports/balance-comprobacion.typ) renders
consolidated analytical balances.
[balance_general_analitico.rs](../src/contabilidad/balance_general_analitico.rs)
joins cumulative account balances to the selected Table 10 or Table 20 account
format and emits a CSV workpaper. Its Typst template
[balance-general-analitico.typ](../reports/balance-general-analitico.typ)
prints the assigned rubro and account balances without inferred format totals;
legacy arithmetic and layout parity remain unverified.
[balance_general_analisis.rs](../src/contabilidad/balance_general_analisis.rs)
emits prior balance, selected-month movement, and current balance by account,
with the manual's January opening and optional ACM rules. Its Typst template
[balance-general-analisis.typ](../reports/balance-general-analisis.typ) renders
the workpaper; subtotals and legacy presentation parity remain unverified.
[balance_general_doce_meses.rs](../src/contabilidad/balance_general_doce_meses.rs)
builds an annual opening balance and monthly CSV workpaper. Its Typst template
[balance-general-doce-meses.typ](../reports/balance-general-doce-meses.typ)
renders the workpaper. The invocation and CSV behavior are in
[workflows](workflows.md#emit-the-general-balance-through-each-month-of-the-fiscal-year-up-to-the-selected-month).
[ganancias_perdidas.rs](../src/contabilidad/ganancias_perdidas.rs) owns the
shared workpaper loader. It validates consolidation state, maps account
assignments to the selected standard or alternate format, and accumulates
debit/credit activity. Function tables select type `G`; Nature tables select
account codes starting with `6` through `9`.
[ganancias_perdidas_mes_acumulado.rs](../src/contabilidad/ganancias_perdidas_mes_acumulado.rs)
emits the CTGYP01 selected-month and year-to-date report.
[ganancias_perdidas_analisis.rs](../src/contabilidad/ganancias_perdidas_analisis.rs)
emits the CTGYP05 account analysis for one month and applies the ACM filter.
The
[month/acumulado](../reports/ganancias-perdidas-mes-acumulado.typ) and
[analysis](../reports/ganancias-perdidas-analisis.typ) entrypoints use the
[shared Typst template](../reports/ganancias-perdidas-common.typ). Neither
calculates net rubric totals or the legacy's unspecified report parameters;
exact legacy arithmetic and layout parity remain unverified.
[documentos-pendientes.typ](../reports/documentos-pendientes.typ) and
[saldo-anexo.typ](../reports/saldo-anexo.typ) render the pending-document and
annex-balance CSVs. [conciliacion.typ](../reports/conciliacion.typ) renders a
bank reconciliation comparison CSV. All report templates use Typst to produce
PDFs.
