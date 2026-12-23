# Architecture

The [library crate](../src/lib.rs) exposes accounting, legacy import, reporting,
and shared journal modules, plus a `run_cli` entry point. The internal
[cli.rs](../src/cli.rs) module dispatches commands to those workflows. Legacy
module adapters live under [cli](../src/cli); for example,
[ctmovi40.rs](../src/cli/ctmovi40.rs) parses the SQL voucher import command and
passes its inputs to the CTMOVI40 workflow. The binary in
[main.rs](../src/main.rs) passes operating system arguments to `run_cli` and
returns its status. The [raw.rs](../src/raw.rs) module owns DBF
field-descriptor parsing used by DBF export and the legacy PLANILLA importer.
The [balances.rs](../src/cli/balances.rs) adapter owns argument parsing for the
trial balance, balance sheet, sums-and-balances, and detailed account balance
reports.
The [ganancias_perdidas.rs](../src/cli/ganancias_perdidas.rs) adapter owns
argument parsing for CTGYP, CTLIST, and profit-and-loss commands.
The [ctlibr.rs](../src/cli/ctlibr.rs) adapter owns argument parsing for
CTLIBR report, configuration, and electronic-book commands.

[ctmovi61.rs](../src/cli/ctmovi61.rs) and
[ctmovi62.rs](../src/cli/ctmovi62.rs) parse the purchase and sales import
commands, then pass their CSV inputs, catalogs, and output paths to the matching
accounting workflows. Those workflows use the shared voucher registrar in
[carga_csv.rs](../src/contabilidad/comprobantes/carga_csv.rs).
[comprobantes_import.rs](../src/cli/comprobantes_import.rs) parses the shared
voucher CSV import, CTMOVI32 and CTMOVI54 imports, and CSV voucher transfers.
CTMOVI32 DBF commands normalize CC/CD tables through the shared DBF exporter
before passing them to the voucher workflow. Those adapters pass their inputs
to the corresponding accounting workflows.
[ctmovi37.rs](../src/contabilidad/ctmovi37.rs) exposes the recovered
CTMOVI37 transfer menu name. It routes CSV export to the shared voucher
transfer workflow and provides a one-command path to validate selected source
vouchers against a destination dataset and write new destination journal/state
CSV snapshots.
[ctmovi33.rs](../src/contabilidad/ctmovi33.rs) exposes the legacy CTMOVI33
transfer command and routes its month or subjournal selection through the same
CSV transfer workflow. It uses the shared implementation without writing DBF
files.

The [ctmovi_postings.rs](../src/cli/ctmovi_postings.rs) adapter parses the
legacy-named purchase and sales voucher generators for CTMOVI07, CTMOVI09,
CTMOVI12, CTMOVI31, CTMOVI36, CTMOVI38, CTMOVI43/45, and CTMOVF09. Their
accounting rules remain in the corresponding `contabilidad` modules.
The [ctarea.rs](../src/cli/ctarea.rs) adapter parses CTAREA01–08 report
arguments, including their optional area-group, chart, and cost-center inputs.
The [ctcost.rs](../src/cli/ctcost.rs) adapter parses CTCOST30–35 report
arguments and passes them to the matching accounting workflows.
The [ctmovi02.rs](../src/cli/ctmovi02.rs) adapter parses the voucher-status,
SQL projection, document inquiry, and attachment commands. The SQL-facing
queries read normalized CSV projections and call the shared CTMOVI02 workflow.

[ctfoes.rs](../src/cli/ctfoes.rs) owns routing and argument parsing for the
CTFOES bank-reconciliation command family. The accounting workflows remain in
the matching modules under [conciliacion](../src/contabilidad/conciliacion).
[conciliacion.rs](../src/cli/conciliacion.rs) owns the CTCON command routing and
argument adapters, including the shared adapters used by the general
`conciliacion` commands. Reconciliation calculations and CSV updates remain in
the accounting modules.

[consolidacion.rs](../src/cli/consolidacion.rs) parses monthly preview, close,
reopen, verification, and bundle-generation commands. The accounting rules and
generated files remain in
[contabilidad/consolidacion.rs](../src/contabilidad/consolidacion.rs).
[ctctl3.rs](../src/cli/ctctl3.rs) routes the recovered monthly consolidation
register and selected-month inquiry to
[contabilidad/ctctl3.rs](../src/contabilidad/ctctl3.rs). It projects the
canonical period ledger through the shared parser in `periodos.rs`; SQL
persistence, company-name lookup, and per-month historical definitive audit
rows remain unported.

[comprobantes.rs](../src/cli/comprobantes.rs) parses voucher creation,
registration, modification, finalization, reopening, deletion, and lookup
commands. The voucher lifecycle and ledger rules remain in
[contabilidad/comprobantes.rs](../src/contabilidad/comprobantes.rs).
The recovered CTELIM01 batch workflow has a dedicated adapter in
[ctelim01.rs](../src/cli/ctelim01.rs) and CSV selection, deletion, and audit
logic in [contabilidad/ctelim01.rs](../src/contabilidad/ctelim01.rs). It reuses
the shared voucher deletion checks; legacy authentication and audit formatting
remain unverified.
[ctlogc01.rs](../src/cli/ctlogc01.rs) routes the CTLOGC01 deletion-log inquiry
to [contabilidad/ctlogc01.rs](../src/contabilidad/ctlogc01.rs), which filters
normalized `LG_*` log CSV rows and exports the recovered grid columns. Legacy
matching, user-name lookup, and interactive pagination remain unverified. Its
`auditoria` command queries the native audit CSV produced by CTELIM01; the
shared seven-column contract is owned by `ctelim01`.

[tipo_cambio.rs](../src/cli/tipo_cambio.rs) parses exchange-rate catalog,
resolution, and voucher-conversion commands. The accounting rules remain in
[tipo_cambio.rs](../src/contabilidad/tipo_cambio.rs),
[ctcamb01.rs](../src/contabilidad/ctcamb01.rs),
[ctcamb02.rs](../src/contabilidad/ctcamb02.rs),
[ctcamb03.rs](../src/contabilidad/ctcamb03.rs), and
[conversion.rs](../src/contabilidad/comprobantes/conversion.rs).

[acerca.rs](../src/acerca.rs) reports the Contable package version and the
canonical path of an existing directory supplied as the dataset root.

[historial_reportes.rs](../src/contabilidad/historial_reportes.rs) lists saved
CSV, PDF, and Typst report files from a selected directory as a sorted CSV
index. It does not open or print the listed files.

[salida.rs](../src/contabilidad/salida.rs) owns publication of new output
directories. It writes each file to a unique sibling staging directory, checks
that the destination is still absent, rejects duplicate output filenames, then
renames the completed directory. A staged writer can validate files that depend
on earlier staged files before publication. Failed writes and validation remove
the staging directory.

For a native journal, [comprobantes.rs](../src/contabilidad/comprobantes.rs)
owns voucher validation, lookup, copy, and deletion operations. Its
[`registro.rs`](../src/contabilidad/comprobantes/registro.rs) module owns
addition, registration, editing, automatic numbering, and fixed-destination
row generation. Its `registrar_secuencia` API validates an ordered voucher set
against successive in-memory journal and state snapshots before the caller
publishes the final files. CTREGU04 uses this path to register its generated
currency vouchers together. The parent re-exports that API for accounting
callers.
It also re-exports the shared CSV-to-validator adapters in
[`adaptador_ledger.rs`](../src/contabilidad/comprobantes/adaptador_ledger.rs).
That adapter maps account and journal CSV rows to the voucher validator in
[vouchers.rs](../src/vouchers.rs) and checks dates and deleted-row state.
It rejects rows whose field count differs from the header before reading
indexed fields. The shared
[fechas.rs](../src/contabilidad/fechas.rs) module validates ISO dates and
extracts year/month values; `comprobantes.rs` re-exports those helpers for
existing accounting callers. The validator checks account
codes and balances using integer cents. Account-linked detail requirements are
validated in [detalle.rs](../src/contabilidad/comprobantes/detalle.rs), while
account type, cost-center, area, registration-mode, and payment-method rules
live in [cuentas.rs](../src/contabilidad/comprobantes/cuentas.rs). Generic
voucher registration validates nonblank area codes against the Table 26
catalog. Finalization and journal checks apply the lookup when the catalog is
provided. The chart
loader parses account types as code-preserving `TipoCuenta` variants, keeping
the unresolved `M` code opaque. It stores account status as `EstadoCuenta`,
registration mode as `ModoRegistroCuenta`, reference currency as an optional
`MonedaAsiento`, yes/no settings as booleans, and tax-rate destinations as an
optional `TipoTasaCuenta` that maps to Table 28 or 29. `cuentas.rs` rejects
annulled accounts for manual entry and finalization, and automatic accounts for
manual entry. The
[metadata.rs](../src/contabilidad/comprobantes/metadata.rs) module owns voucher
header and per-line conversion metadata, validation, and CSV schema expansion.
`VoucherDateIndex` in `comprobantes.rs` keeps each subjournal/voucher pair on
one date within an accounting year. Reports that combine years match details
and status rows by date, subjournal, and voucher so a number reused in another
year stays separate.
Shared fixed-decimal amount parsing and formatting lives in
[importes.rs](../src/contabilidad/importes.rs). Voucher validation, posting,
accounting reports, and bank reconciliation use it.
The shared journal amount reader in
[`comprobantes/amounts.rs`](../src/contabilidad/comprobantes/amounts.rs)
prefers populated `mn_amount` and `us_amount` fields. When both are empty, it
maps `currency` and `amount` into the matching native currency. The voucher
status summary in [comprobantes.rs](../src/contabilidad/comprobantes.rs),
relationship report in [relacion.rs](../src/contabilidad/comprobantes/relacion.rs),
and detail report in [reporte.rs](../src/contabilidad/comprobantes/reporte.rs)
also use it. It serves
[CTAREA01](../src/contabilidad/ctarea01.rs),
[CTAREA02](../src/contabilidad/ctarea02.rs),
[CTAREA03](../src/contabilidad/ctarea03.rs),
[CTAREA04](../src/contabilidad/ctarea04.rs),
[CTAREA05](../src/contabilidad/ctarea05.rs),
[CTAREA06](../src/contabilidad/ctarea06.rs),
[CTAREA07](../src/contabilidad/ctarea07.rs),
[CTAREA08](../src/contabilidad/ctarea08.rs),
[CTBALA07](../src/contabilidad/ctbala07.rs),
[CTBALA10](../src/contabilidad/ctbala10.rs),
[CTBALA35](../src/contabilidad/ctbala35.rs),
[CTBALC01](../src/contabilidad/ctbalc01.rs),
[CTBALC13](../src/contabilidad/ctbalc13.rs),
[CTBALC18](../src/contabilidad/ctbalc18.rs),
[CTBANC01](../src/contabilidad/ctbanc01.rs),
[CTCOST13](../src/contabilidad/ctcost13.rs), and
[CTDOCU30](../src/contabilidad/ctdocu30.rs). The consolidation workflow also
uses it to build balance snapshots. [registro.rs](../src/contabilidad/comprobantes/registro.rs)
validates fixed-destination amounts, and
[transferencias.rs](../src/contabilidad/transferencias.rs) scales both stored
currencies independently. Its `write_both` method preserves the journal's
amount-column format.
Its methods preserve the input handling of their report callers: `for_currency`
leaves nonempty amount text unchanged, `both` parses exact amount text, and
CTCOST13 uses `both_trimmed` because its legacy reader trims amount cells.
[lado_asiento.rs](../src/contabilidad/lado_asiento.rs) defines the shared
debit/credit side contract. It parses native journal `D`/`H` values separately
from legacy detail aliases `D`/`H`/`+`/`-`.
[moneda.rs](../src/contabilidad/moneda.rs) defines `MonedaAsiento` for voucher
operations limited to MN and US. Conversion, conversion metadata, restricted
CSV imports, fixed-destination generation, and voucher relationship reports use
this type. The voucher status summary reads the currency code from legacy rows
and labels bimonetary amount columns as MN or US. Generic journal validation
preserves other nonempty currency codes.
[plan_de_cuentas/configuracion.rs](../src/contabilidad/plan_de_cuentas/configuracion.rs)
parses the shared account CSV settings used by voucher validation and accounting
workflows, including the one-to-eight-digit account-code contract. The parent
[plan_de_cuentas.rs](../src/contabilidad/plan_de_cuentas.rs) owns chart import,
lookup, edits, and setup commands. Chart maintenance and fixed-destination
generation reject an account configured to require a cost center and also use
fixed destinations, as prohibited by manual §4.1.
The shared `BalanceLevel` keeps the absent level distinct from explicit level
1 while serializing both to their original CSV values. The
[balance_dimensions.rs](../src/contabilidad/balance_dimensions.rs) module uses
that typed level to select annex and document identity fields for opening and
adjustment workpapers.
[cppagp01.rs](../src/contabilidad/cppagp01.rs) exposes manual §4.10 payment
settings under the legacy SQL module name. It reuses
`tipos_pago_programa.rs`; voucher registration validates payment methods against
the same settings.
[almacenamiento.rs](../src/contabilidad/comprobantes/almacenamiento.rs) owns
the shared no-overwrite writer used for multi-file voucher updates.
[estado.rs](../src/contabilidad/comprobantes/estado.rs) owns pending and
finalized transitions and checks the finalized content hash.
[consolidacion.rs](../src/contabilidad/consolidacion.rs) uses the same typed
status codes and validates finalized hashes against journal rows. Rows marked
`_deleted=true` are omitted from balance validation and journal aggregation.
Its `balances.csv` snapshot includes journal rows whose subjournal starts with
`00` in the balance entering the selected month, even in January. This matches
the recovered SQL accumulator's prior-balance treatment. The snapshot also
records the net amounts from those rows in `mn_opening_balance` and
`us_opening_balance`, corresponding to `AAMNSALI` and `AAUSSALI`.
Its `balance_level` column comes from the account chart and corresponds to
CTANAR `AAVNIVEL`. A nonblank journal `dfeccom2` controls the account snapshot's
cutoff and period buckets, matching the recovered `CreaCTDOCU` handler; absent
or blank values fall back to voucher `date`. Opening balance generation uses
the same effective journal date before it compares journal groups with these
snapshots. Both writers apply the recovered CTDOCU chart selection and receive
Table 93 `APET` from the consolidation and rebuild commands. The filter and
command details are in the [snapshot workflow](workflows.md#rebuild-monthly-balance-snapshots).
The consolidation bundle also contains `document-balances.csv` for level-3
accounts, keyed by account, annex, document type, and document number. Its
current MN/US balances map to CTANAC `A1MNSALDO`/`A1USSALDO`. A nonblank
journal `dfeccom2` supplies the recovered CTANAC cutoff date; absent or blank
values fall back to `date`. CTMOVI40 normalizes source `DFECCOM2` into that
field. The snapshot also emits `document_date`, `first_commit_date`,
`last_commit_date`, and `due_date` for CTANAC `A1FECDOC`, `A1FECCOM1`,
`A1FECCOM2`, and `A1FECVEN`. It normalizes SQL timestamp and day/month/year
values to ISO dates and falls back from a blank due date to the document date.
The first commitment date comes from the first journal row for the document;
the last comes from the final included journal row. The recovered SQL reader's
row order and populated legacy comparison remain unverified. The snapshot
also emits `first_glosa`, `first_detail_currency`, `first_area`,
`account_annex_type`, `first_subjournal`, `first_voucher`, `first_us_amount`,
and `first_mn_amount`. These carry the first journal row's `DXGLOSA`,
`DCODMON`, `DAREA`, `DSUBDIA`, `DCOMPRO`, `DUSIMPOR`, and `DMNIMPOR` values;
the annex type comes from chart `PVANEXO`. They map to CTANAC `A1GLOSA`,
`A1CODMON`, `A1AREA`, `A1VANEXO`, `A1SUBDIA`, `A1COMPRO`, `A1USIMPO1`, and
`A1MNIMPO1`. The snapshot also emits prior balances and current-month MN/US
debit and credit totals.
When the journal has `te_amount`, `legacy_te_initial_amount` is `0.00`.
Recovered `fCTANACTE` gives `A1TEIMPO1` a zero default, and `CreaCTDOCUTE`
omits it from its insert; the source `DTEIMPOR` is not copied into this field
(recovered source lines 238674–238716 and 238780–238808).
Prior balances include `00`-prefixed opening subjournals; current-month debit
and credit totals exclude them. Those totals correspond to CTANAC
`A1MNDEBE`/`A1MNHABER` and `A1USDEBE`/`A1USHABER`; the prior balances are a
native value accumulated from pre-month movements and opening rows. CTANAC
stores only the ending balance and current-period movements.
The CSV contract is documented under
[monthly consolidation](workflows.md#run-monthly-consolidation).
When the normalized journal contains `te_amount`, both snapshots also retain
the recovered third-amount balance from `DTEIMPOR`. `balances.csv` adds
`te_opening_balance`, `te_prior_balance`, and `te_balance`, corresponding to
CTANAR `AATESALI`, `AATESALAN`, and `AATESALDO`; `document-balances.csv` adds
`te_prior_balance`, `te_debit`, `te_credit`, and `te_balance`. Both snapshots
also emit `te_currency`. A normalized journal may carry the configured
`PUTERM` code in that column. When the column is present, active nonzero TE
amounts need a code, all nonblank codes must match, and the code must differ
from `MN` and `US`. Deleted rows do not supply or conflict with the code. The
code is not checked against Table 03. The snapshots leave the output code blank
when the journal has no identity. The movement fields
correspond to CTANAC `A1TEDEBE`/`A1TEHABER`; `te_balance` corresponds to
`A1TESALDO`. The CTMOVI40 importer does not populate `PUTERM`.
Finalized-voucher balance checks use the shared journal amount reader to total
each currency from either `currency,amount` or `mn_amount,us_amount` columns.
The same rule applies to period discovery, opening and closing balances,
exchange-difference candidates, CTAREA and CTREGB reports, and CTBALA10/35,
CTCUEN01/02/04, and
CTLIBR51/52/61 workpapers. It also applies to document-pending reports and the
CTMOVI08 and CTVARI06 reports, the twelve-month balance, CTCOMCO1, CTPVC01,
cost-elements, CTCOPI07, CTCPL557, PLE exports, CTGRAF01, CTPRES12/16, and
CTLIBR311/315/316/89, CTLIBR32, CTREGC38, CTPROA05, CTLIST11, the auxiliary
inventory report, and CTDOCU02.
Voucher hashes retain every raw detail row, including deletion markers, so a
post-finalization edit remains detectable. Generated vouchers mark their rows
active. [saldos.rs](../src/contabilidad/saldos.rs) owns checked debit and credit
accumulation and splits net balances by side. The generic movement summary and
trial-balance reports share this contract. For the journal
ledger, [libro_mayor.rs](../src/contabilidad/libro_mayor.rs) reads the same
inputs and calculates running movements. The commands write CSV to standard
output.

[ctmovi26.rs](../src/contabilidad/ctmovi26.rs) implements the SQL menu's
all-period and annual voucher-count reports. It reads the Table 02 catalog
through [subdiarios.rs](../src/contabilidad/subdiarios.rs) and uses
[totales.rs](../src/contabilidad/comprobantes/totales.rs) to validate voucher
state and count active details. The annual workpaper groups those counts by
voucher year, month, and subjournal, then
[ctmovi26-anual.typ](../reports/ctmovi26-anual.typ) renders the CSV with a
partial-parity notice. The recovered legacy month mapping and print layout are
not established.

[ctmovi01.rs](../src/contabilidad/ctmovi01.rs) and
[ctmovi03.rs](../src/contabilidad/ctmovi03.rs) expose manual sections 5.1 and
5.2 under their legacy menu names. Both route voucher-entry and maintenance
operations through the shared API in `comprobantes.rs`, with registration and
editing implemented in `comprobantes/registro.rs`. CTMOVI01 also routes
`convertir` to the whole-voucher
converter; CTMOVI03 routes `convertir-detalle` to the per-detail converter.
Its [`ctmovi03/sql.rs`](../src/contabilidad/ctmovi03/sql.rs) module applies
the recovered subjournal, period, status, document-type, and document-number
filters to CSV exports of CTCOMC, CTTABL, CPCARX, and UTFREC, then emits the
XML/PDF join projection. The
[`ctmovi03/exportar_adjuntos.rs`](../src/contabilidad/ctmovi03/exportar_adjuntos.rs)
module decodes selected attachment bytes, derives filenames from Table 06,
and writes a manifest and files to a new output directory. Neither command
connects to SQL Server. SQL collation and legacy parity remain partial.

[ctmovi02.rs](../src/contabilidad/ctmovi02.rs) owns the menu-mapped CTMOVI02
voucher-status entry and delegates to the shared status and balance validation
in `comprobantes.rs`. Its `estado` command applies the SQL screen's all,
pending, or finalized status selection. Its `documentos` command joins
normalized CPCARX and optional UTFREC CSV projections to show document
references, XML/PDF metadata, and attachment bytes. It preserves the recovered
SQL join multiplicity for multiple XML/PDF rows. Its `adjuntos agregar-utfrec`,
`extraer`, and `eliminar` commands stage copy-on-write UTFREC/UTIMAV CSV edits
from the recovered attachment records. `adjuntos nombre-archivo` builds the
legacy attachment base name from CPCARX and Table 06 projections in
[`utfrec.rs`](../src/contabilidad/ctmovi02/utfrec.rs). Other `adjuntos`
commands operate on a separate portable filesystem catalog to list paths,
copy a PDF into the process directory, or remove one while writing an updated
catalog. Its `consulta-sql` path reads raw CTCOMC, CTTABL, CPCARX, and UTFREC
CSV projections and emits the recovered SQL column order, subjournal filter,
date/status filters, and XML/PDF join combinations. Its
[`sql.rs`](../src/contabilidad/ctmovi02/sql.rs) module owns that projection;
SQL collation and NULL values in exports without the `\N` sentinel remain
unverified. Shared SQL export text, date, and `LIKE` behavior lives in
[`sql_compat.rs`](../src/contabilidad/sql_compat.rs). CTMOVI02 and CTMOVI03 use
that module for their SQL projections, while CTBALC16 and CTBALC17 use its SQL
text decoder. UTFREC attachment parsing remains in
[`ctmovi02/utfrec.rs`](../src/contabilidad/ctmovi02/utfrec.rs). Its
`adjuntos importar-archivo` path derives the SUNAT type and document number
from the selected file name, then composes the CPCARX, UTFREC, and UTIMAV CSV
projections through the shared CTMOVI09 and UTFREC workflows.
Its `detalle` command selects one voucher and validates
its status, balance, and finalized hash through the shared path. It then emits
the stored journal rows with voucher metadata. Per-line conversion fields pass
through when present. The CSV keeps journal order; legacy detail-grid ordering and
field presentation remain unverified. The workflow is in
[Voucher status and detail](workflows.md#list-voucher-status-and-details).

[ctmovi05.rs](../src/contabilidad/ctmovi05.rs) exposes voucher deletion by its
legacy menu name and delegates to `comprobantes::eliminar`. It removes the
selected voucher's rows from copied journal and status CSVs after checking the
open period and finalized integrity.

[ctmovi90.rs](../src/contabilidad/ctmovi90.rs) maps the recovered CTMOVI90
monthly voucher query to the native journal. It emits tax-populated detail rows
to CSV for review and leaves stored amounts unchanged. The command validates
the complete journal against the supplied chart before filtering. The recovered
form loads voucher, account, document, rate, and IGV fields; month-only versus
year/month selection depends on a company setting, while the exact row filter,
account selection, and display order remain unknown, so the workpaper is
explicitly partial.

[ctcopi07.rs](../src/contabilidad/ctcopi07.rs) selects one voucher from the
journal and emits an editable copy with a new date and automatic number. Its
conversion path requires every detail row to use the selected source currency,
then passes a single-amount template to
[conversion.rs](../src/contabilidad/comprobantes/conversion.rs). The shared
converter emits both currency amounts and voucher-level rate metadata for the
normal registration path. The command syntax is in
[Copy vouchers with CTCOPI07](workflows.md#copy-vouchers-with-ctcopi07).

[ctutil07.rs](../src/contabilidad/ctutil07.rs) prepares a selected month's
voucher transfer for account conversion. It scopes journal and state rows to
the selected month before grouping, because subjournal and voucher numbers can
repeat in later years. It reads the recovered `PCTAEXT`
mapping from `legacy_PCTAEXT`, validates target codes against the destination
chart, checks finalized source hashes, maps active detail accounts, and
recomputes finalized hashes for the converted rows. It uses
[ctanex07.rs](../src/contabilidad/ctanex07.rs) to merge annex keys missing from
the destination CSV while preserving existing rows. The generated journal and
state pair uses the shared voucher transfer importer with CTUTIL07's recovered
replacement rule for matching `(subjournal, voucher)` keys. The importer writes
new journal and state files and leaves the supplied dataset files unchanged.

[ctinte03.rs](../src/contabilidad/ctinte03.rs) consolidates same-month voucher
rows from a company manifest into new journal and state CSVs. A voucher map
assigns each source key a unique target key. The module validates source
schemas and finalized hashes, then recalculates finalized hashes after key
remapping. Account and reference catalogs are supplied by the common-company
dataset and are not rewritten here.

[ctinte04.rs](../src/contabilidad/ctinte04.rs) uses each independent company's
chart and CTUTIL22 account equivalences while reusing the same voucher merge
and finalization-hash checks. Account codes and voucher keys are remapped;
other reference codes remain unchanged and must already match the target
dataset.

[ctbanc02.rs](../src/contabilidad/ctbanc02.rs) selects journal lines through
the bank account's `annex` code and ledger account. It filters by voucher date,
ignores deleted journal rows, applies the report's three sort orders, and writes
detail and currency totals to CSV along with the selected filters.
[ctbanc02.typ](../reports/ctbanc02.typ)
renders those details, filters, and totals.

[ctbanc01.rs](../src/contabilidad/ctbanc01.rs) matches journal movements to
the bank registry and derives previous-day and selected-day balances in MN and
US, ignoring deleted journal rows. It reads converted amounts from the journal's
MN/US columns and uses `currency` plus `amount` for unconverted rows.
[ctbanc01.typ](../reports/ctbanc01.typ) renders both currency balances.

[ctbanc03.rs](../src/contabilidad/ctbanc03.rs) reuses CTBANC01's account
selection and balances, then sums each selected bank account's MN and US
balances into corporate totals. The CSV and
[ctbanc03.typ](../reports/ctbanc03.typ) mark parity partial because the manual
and recovered source do not establish CTBANC03's selection or aggregation
rules.

[ctbanc04.rs](../src/contabilidad/ctbanc04.rs) reuses CTBANC01's bank-account
selection and balance rows, then projects current MN and US balances into a
compact CSV workpaper. Its [Typst report](../reports/ctbanc04.typ) marks parity
partial because the manual does not define CTBANC04's columns or selection
rules.

[ctpcdcb.rs](../src/contabilidad/ctpcdcb.rs) exposes the CTPCDCB report as a
CSV workpaper and Typst report. Its cost section reuses CTPRES12's budget and
journal calculations. Its reference-annex section groups the selected
`A1MNSALDO` or `A1USSALDO` values from CTANAR by annex and account. The old
report also has a cash-and-bank selection and additional balance calculations
that are not yet recovered; the output marks this implementation partial.

[ctpbis01.rs](../src/contabilidad/ctpbis01.rs) maintains the recovered
CTPBIS01 goods/services default by analytical account. The native chart importer
maps legacy `PVGLODET` to `goods_services_type`; list, individual assignment,
and bulk assignment operate on `accounts.csv`. CTCPL533 accepts matching PLE
8.1 codes in explicit metadata and can optionally use the posting account's
stored default. Legacy catalog and exact screen/save behavior remain
unverified.

[conciliacion/estados_cuenta.rs](../src/contabilidad/conciliacion/estados_cuenta.rs)
owns statement headers, movements, queries, lists, and detail reports. Its
`ctcone01`–`ctcone05` module paths map the sample menu's registration,
consultation, relation, printing, and movement-status correction entries to
the shared implementation. The SQL menu's CTCONE13 relation uses the
[ctcone13.rs](../src/contabilidad/conciliacion/ctcone13.rs) alias.
The SQL menu's CTCONE12 query uses the
[ctcone12.rs](../src/contabilidad/conciliacion/ctcone12.rs) alias for the
recovered CTMENUW CTCONE22 `frmCTCONE02` lookup and search behavior.
[ctconc10.rs](../src/contabilidad/conciliacion/ctconc10.rs) exposes the SQL
menu's BBVA statement import through the normalized CSV importer in
[ctfoes02.rs](../src/contabilidad/conciliacion/ctfoes02.rs). The module keeps
CTCONC10's ITF consolidation choice. Its raw BBVA file mapping and SQL
persistence remain unverified.
[ctbcp10.rs](../src/contabilidad/conciliacion/ctbcp10.rs) exposes the SQL
menu's BCP statement import through the same typed normalized-CSV contract and
shared CTFOES02 importer. The recovered form also offers ITF consolidation;
its raw BCP file mapping and SQL persistence remain unverified.
[ctcibk10.rs](../src/contabilidad/conciliacion/ctcibk10.rs) exposes the SQL
menu's Citibank statement import through the same CTFOES02 normalized-CSV
contract. Its recovered form offers ITF consolidation, but its raw Citibank
file mapping and SQL persistence remain unverified.
[ctconp02.rs](../src/contabilidad/conciliacion/ctconp02.rs) maps the control
inquiry's `CL_CONNRO` next number and seven `CO_*` history fields from separate
normalized CSV inputs. The generic reconciliation-history query remains in
[estado.rs](../src/contabilidad/conciliacion/estado.rs) for its other caller.
Native DBF import, search semantics, ordering, and populated-result parity
remain unverified.
[ctconp03.rs](../src/contabilidad/conciliacion/ctconp03.rs) exposes the SQL
movement-correction name through the shared accumulated-movement correction
logic in [movimientos_contables.rs](../src/contabilidad/conciliacion/movimientos_contables.rs).
Its recovered form has consultation, search, and modify controls over a grid;
the grid's SQL binding remains unverified.
[ctfoes01.rs](../src/contabilidad/conciliacion/ctfoes01.rs) lists bank
statement import models by joining `CTFOES.csv` with Table S3 in `CTTABL.csv`.
Its create command adds a model and the default C/D format rows; its modify
command updates model metadata while preserving the mapping rows. Copy, delete,
create, modify, mapping, and SQL-template import write `CTFOES.csv`,
`CTFESC.csv`, and `CTFESD.csv` together in a new output directory. The SQL
importer parses data inserts for those tables. The mapping and condition
workflow accepts full-schema CTFESC/CTFESD CSV drafts and validates the selected
model's rows before replacing them. Its readiness check mirrors the recovered
preliminary-screen rule that every D row has a source column. It does not
reproduce the legacy grid interaction or preview screen.
[ctfoes02.rs](../src/contabilidad/conciliacion/ctfoes02.rs) imports a normalized
bank CSV into that model after checking its bank account number, Table 15
document type and movement side. It requires a document number for cheques and
allows it to be blank for other types, matching the recovered SQL import rule.
It creates the statement header and movement rows as separate CSV outputs,
including the opening balance and source totals. When native cheque matching
normalizes a full number to four digits, the movement CSV preserves the source
number for the SQL projection. A field-to-header map accepts reordered bank
CSV columns without Excel, optional 1-based character slices, and the recovered
legacy text and number extraction rules. It applies the recovered absolute
amount transform and preserves a mapped source running balance for review. Its
validator reports all supported row issues to CSV for Typst output.
The [CTFOES02 source reader](../src/contabilidad/conciliacion/ctfoes02/fuente.rs)
opens worksheet CSV and spreadsheet files in Rust, without Microsoft Excel. It
preserves absolute worksheet row and column coordinates, selects the first
sheet by default, and accepts a named sheet.
`extraer-parametros` reads fixed account and opening-balance cells from the
selected CTFESC C block. `extraer-mapeo` converts fixed D-block coordinates into
the bank importer's field-to-header map. `extraer-movimientos` applies recovered
CTFESC defaults and CTFESD condition matches, then emits the standard movement
CSV. It maps shared signed sequence 05/06 amounts and the selected condition's
ITF consolidation flag. The row-stop count can come from Table 93 `CNTLINEA`.
For M03 and M04, it also reads column H as an ITF amount. Consolidation emits
an ND/0909 movement; `--sin-consolidar-itf` adds the amount to the mapped charge.
`importar-workbook` combines the C-block account and opening-balance extraction
with D-block movement extraction, then sends those rows through the same Table
15 validation and native statement importer. It writes statement and movement
CSV outputs without an intermediate source file. `validar-workbook` runs the
same extraction without writing imported files and reports V002–V006 against
their CTFESC account, date, and document-type cells.
Locale-specific number display, the interactive 30-row initial search,
template-specific source-balance extraction, and populated legacy-output
comparison remain partial; the caller can pass the row-stop count as an option.
Its `proyectar-sql` command
emits the 16 CTESTC and 22 CTESTD fields passed to the recovered insert
routine. The normalized inputs do not retain audit user/date values, so the
command requires those explicitly. It assigns the next global statement number
when the selected number already exists and requires an explicit option to
continue after the recovered duplicate-period prompt. Template-specific detail
transformations, legacy source-balance display, complete physical CTESTC schema,
runtime field encoding, and populated SQL comparison remain unported. The
[CTFOES03 workbook preview](../src/contabilidad/conciliacion/ctfoes03.rs)
extracts the configured C block and D-block movements from a workbook, checks
the bank account and Table 15 document sides, and emits workbook row numbers
with preview balances. It reuses CTFOES02's source mapping and ITF
consolidation. The [Typst report](../reports/ctfoes03.typ) keeps the output
portable. The M03/M04 I26 fallback and the other formats' first-row balance
calculation follow the recovered implementation; exact display parity remains
unverified. Its `validar` action reuses CTFOES02's workbook validator and issue
report because the recovered CTFOES03 button calls `frmCTFOES02.fValidaTemporal`.
[CTFOES04 preview](../src/contabilidad/conciliacion/ctfoes04.rs) reuses source
validation and ITF grouping, filters a selected accounting year, and computes
each visible balance from opening balance minus charges plus credits. It writes a
CSV workpaper for the [Typst report](../reports/ctfoes04.typ). The recovered
print layout and exact legacy row selection remain unverified.
The [CTFOES041 list](../src/contabilidad/conciliacion/ctfoes041.rs) reuses
the statement CSV model, selects a bank account and end-date year/month, orders
by statement number and dates, and applies the recovered
`opening - charges + credits` grid expression. It writes a CSV workpaper for
the [Typst report](../reports/ctfoes041.typ). Recovered SQL at
`unpacked_E-CONCAR.NET.decompiled.cs:70656` specifies the period filter, order,
and formula. The released e-CONCAR PRO form at
`frmCTFOES041.cs:693-709` instead loads by bank without a period filter and
computes `opening + charges + credits`. No populated result resolves the source
conflict. Status mapping and comparison with populated legacy results remain
open.
The [CTFOES042 detail](../src/contabilidad/conciliacion/ctfoes042.rs) reads
one statement's normalized movement rows, uses stored legacy sides when present
and Table 15 otherwise, and calculates each running balance. It emits a CSV
workpaper for the [Typst report](../reports/ctfoes042.typ).
The statement CSV can retain
`legacy_ec_user`, `legacy_ec_date`, and `legacy_ec_tipori` from CTESTC exports;
statement rewrites preserve those columns, and the detail report maps origin A
to AUTOMATICO and other present values to MANUAL. New native statements leave
legacy metadata absent. The movement CSV can retain `legacy_ed_ca` from CTESTD.
When present, its stored D/H side drives movement totals, running balances, and
CTESTD projection instead of the current Table 15 catalog. Movement edits keep
the stored side when the document type is unchanged; native rows without it use
Table 15.
The [CTFOES043 validator](../src/contabilidad/conciliacion/ctfoes043.rs)
projects the legacy row-level date and document checks into CSV. The batch
validator retains account, amount-side, and ITF checks.
The [CTFOES044 rule editor](../src/contabilidad/conciliacion/ctfoes044.rs)
maintains CTFESD document-type and optional document-number rules as CSV.
[CTFOES045](../src/contabilidad/conciliacion/ctfoes045.rs) lists the selected
format's sequence 03 rules in correlation order. Workbook header selection and
the recovered update prompts remain unverified against populated legacy
results.

[conciliacion/ctconp01.rs](../src/contabilidad/conciliacion/ctconp01.rs)
through [ctconp10.rs](../src/contabilidad/conciliacion/ctconp10.rs) expose the
menu-named reconciliation process paths. They delegate accumulation, control
lookup, movement correction, comparison, undo, manual matching, initial-entry
maintenance, and document reports to the modules that own those workflows.
CTCONP09 and CTCONP10 route their document reports through the same
implementation.

[conciliacion/ctconr01.rs](../src/contabilidad/conciliacion/ctconr01.rs)
through [ctconr05.rs](../src/contabilidad/conciliacion/ctconr05.rs) expose the
reconciliation reports; `ctconc01` and `ctconc02` expose its bank queries, and
`ctconm01` exposes the year-transfer workflow. Each path delegates to the
report or query implementation in the same subsystem.

[comprobantes_bancos.rs](../src/contabilidad/comprobantes_bancos.rs) imports
legacy CBC movement setup and CBD account lines to separate CSV files. It
maintains the native rows, validates Table 15 types, detail sequences, chart
accounts, payment-method chart settings, E/S debit-credit sides, and S/V line
cardinality. Its bank-voucher generator maps receipt concepts to those
configured lines, converts MN amounts using the shared rate engine, and emits a
bimonetary registration template. Its CTUTIL50 adapter applies
`bank_movements` account updates by movement type, code, and detail sequence,
then validates the resulting detail accounts against the target chart.
Table 02 and Table 42 must both contain the selected bank subjournal. The
supplied CBC/CBD tables contain no active rows, and the manual does not
establish generation order, rounding, or aggregation behavior.
[ctmanb01.rs](../src/contabilidad/ctmanb01.rs) and
[ctmanb04.rs](../src/contabilidad/ctmanb04.rs) expose the recovered bank-setup
and voucher-generation workflows under their legacy menu names; both route to
the shared implementation above.

[ctcheq01.rs](../src/contabilidad/ctcheq01.rs) builds a manual cheque-voucher
registration template through `ctcheq01 generar` and the grouped
`comprobantes cheques generar` alias. It creates the bank credit line and
configured counter-account lines, checks cheque uniqueness in the journal,
validates payment-method chart settings per line, converts the selected bank
currency, and checks both currency balances before emitting the template. Payee
names require a matching `payee_name` journal column; the manual cheque format
and legacy output parity remain unverified.
[ctcheq08.rs](../src/contabilidad/ctcheq08.rs) imports and maintains Table 60
cheque concepts as account, debit/credit side, and name rows. It validates the
manual-registration account setting and maps selected concepts into the shared
cheque-voucher path through `ctcheq08`; `comprobantes cheques-auto` remains an
alias. The supplied Table 60 sample uses key `CON01`, while
recovered help strings describe `CTAxx`; imported codes are preserved. Automatic
voucher and cheque-print parity remain open. Its CTUTIL50 adapter applies
`automatic_cheques_60` rows by concept code, checks the source account and
validated CTUTIL22 map, and revalidates all resulting concepts against the target
chart's manual-registration constraints. Legacy Table 60 field mapping remains
unverified.
[ctcheq02.rs](../src/contabilidad/ctcheq02.rs) reads exported PCH01/PCH02 cheque
rows with the bank registry, filters cheque date and bank-account ranges, and
emits cheque details and currency totals to CSV. Its
[Typst report](../reports/ctcheq02.typ) keeps legacy parity partial because
the state-code behavior and exact layout are unverified.
[ctcheq09.rs](../src/contabilidad/ctcheq09.rs) joins exported PCH rows with the
native annex list and writes the creditor report CSV. Its
[Typst report](../reports/ctcheq09.typ) renders those records and marks parity
partial. The recovered routine excludes states E and A; their meaning and the
exact report layout remain unverified.
[ctcheq10.rs](../src/contabilidad/ctcheq10.rs) filters exported PCH rows by one
bank-account code and writes the six recovered grid fields to CSV. Its Typst
report preserves their field order; legacy row ordering and visual formatting
remain unverified.
[ctcheq04.rs](../src/contabilidad/ctcheq04.rs) imports and maintains the
`FORMATC` cheque-voucher field layout as native CSV. The original field codes
remain intact where their runtime meaning is not recovered.
[ctcheq05.rs](../src/contabilidad/ctcheq05.rs) applies supported `FORMATC`
controls to the selected cheque and journal rows; [ctcheq05.typ](../reports/ctcheq05.typ)
renders the positioned text as a Typst document. `ctcheq05 texto` exports the
positioned CSV lines as UTF-8 plain text. Unsupported controls are listed in the
CSV metadata; printer control sequences and exact layout parity remain open.
[ctcheq06.rs](../src/contabilidad/ctcheq06.rs) selects an inclusive cheque range,
joins each PCH row to its journal voucher, and emits voucher details and
currency totals. [ctcheq06.typ](../reports/ctcheq06.typ) renders the selected
manual cheque vouchers; field mapping and print layout remain partial.

[periodos.rs](../src/contabilidad/periodos.rs) owns the monthly consolidation
CSV. It accepts legacy `month,status` files and writes
`month,status,date,time,user,type,snapshot_sha256` after a period operation.
It also reads the earlier audited `month,status,date,time,user,type` schema.
It parses `YYYY-MM` values into `MesContable` for period ordering and emits the
same month code when writing CSV. Consolidation cutoffs, exchange-rate month
selection, CTMOVI25 opening checks, and CTMOVI99 closing checks use the same
type, so they share its calendar validation.
Public period checks accept `YYYY-MM` strings. In-crate accounting workflows
parse those values at their inputs and pass `MesContable` through period
validation, prior-month checks, automatic-posting selection, balance snapshots,
and period-state writes. Period checks therefore receive validated months
rather than string values passed between accounting modules. Report callers not
yet migrated keep the string wrapper.
The fingerprint covers the states, journal, chart, rates, and optional
cost-center, annex, and document-type catalogs used by consolidation. `P`
records a preview and leaves the month open; `D` records a definitive close
and closes that month and earlier months. The file has at most one `D` row,
which marks the latest closed month.
Consolidation commands pass a typed `EstadoPeriodo`; `periodos.rs` serializes it
as the stored `P` or `D` code.
Reopening a month moves that boundary to the previous month, records the reopen
time and user, and drops preview rows.
`consolidacion::previo` records `P`; `definitivo` validates vouchers and advances
the `D` boundary; `reabrir` moves the boundary back. `consolidacion::ejecutar`
creates a new journal, status, period, and balance CSV bundle, and applies
configured fixed destinations to the selected month.
`ejecutar_con_transferencias` also applies configured cost-center transfer
rows when the caller supplies the transfer table. It emits one pair per source
detail and transfer row, applies the factor to MN, US, and populated
`te_amount` values, and rounds each to cents. Blank `te_amount` values stay
blank. A nonblank `TT_COSDIS` value assigns its configured
distribution center to the generated pair only when Table 93 `PUDISCOS` is
enabled. Legacy aggregation, rounding, line order, and generated fields remain
unverified.
Consolidation parity is partial. The command contract and limits are in
[Run monthly consolidation](workflows.md#run-monthly-consolidation).
`periodos::validar_abierto` blocks voucher changes through the close boundary.
`periodos::consultar` reports a month's P/D state and persisted audit fields.
Dates and times use UTC. The user comes from `USER` or `USERNAME`, falling back
to `unknown`; exact legacy audit semantics remain unverified. The consolidation
path checks the rate table through
[tipo_cambio.rs](../src/contabilidad/tipo_cambio.rs) before it writes period
state. That module owns rate lookup and daily rate reporting.
[ctcamb01.rs](../src/contabilidad/ctcamb01.rs) maps active CTCAMB CSV exports
into the shared rate catalog using an explicit two-digit century prefix and
exposes maintenance under the legacy module name. The normalized catalog omits
the source's `XMNIMP`, `XMNIMP2`, and `XDATE` fields; optional `--legacy-out`
preserves the source fields in a separate CSV without assigning behavior to
them. SQL storage remains unported.
[ctcamb02.rs](../src/contabilidad/ctcamb02.rs) applies a selected currency's
effective rate across an inclusive one-month date range in the shared catalog. It uses
the latest rate on or before each date, matching the recovered helper's
previous-rate fallback for days without a published rate. It does not contact
SUNAT; live service requests and SQL persistence remain unported.
[ctcamb03.rs](../src/contabilidad/ctcamb03.rs) exposes date-specific rate
emission with an optional currency filter under the legacy report name. Its
CSV output uses
[ctcamb03.typ](../reports/ctcamb03.typ) for a printable PDF. Legacy column and
sort-order parity remain unverified.
[ctpdb04.rs](../src/contabilidad/ctpdb04.rs) selects monthly US rates through
that module and writes a partial PDB review workpaper. The
[CTPDB04 Typst report](../reports/ctpdb04.typ) renders the rates and records
the expected `{RUC}.tc` name. The same module writes a `.tc` text file for the
selected month; its exact record layout and PDB importer acceptance remain
unverified.
[balance_comprobacion.rs](../src/contabilidad/balance_comprobacion.rs) verifies
the contributing months and derives account balances from finalized journal
rows on demand. It reads journal amounts from either the single-currency or
MN/US columns. It parses the inclusive cutoff and journal month prefixes as
`MesContable`, then writes a cumulative CSV for the requested month. The
consolidation bundle also stores an account-and-annex balance snapshot.
The legacy `ctbala09` route selects the MN/US pivot and optional exchange-rate
column through this shared calculation; its legacy signs and report layout
remain unverified.
CTCOBR80, CTDOCU09, CTDOCU10, CTDOCU19, and CTANAC04 accept that native
snapshot or an exported CTANAR CSV; other workflows that need legacy
accumulators still require their exported input.
Account range and currency filters narrow the emitted rows. `emitir_monedas`
pivots cumulative balances into MN and US columns per account and renders them
through
[balance-comprobacion-monedas.typ](../reports/balance-comprobacion-monedas.typ).
The optional exchange-rate column is computed from MN and US ending balances in
[balance_comprobacion.rs](../src/contabilidad/balance_comprobacion.rs). Fixed
destination rows enter the journal through `consolidacion::ejecutar`.
`consolidacion::ejecutar_con_transferencias` also applies the optional Table
4.5 rows; its contract and parity limits are in
[Run monthly consolidation](workflows.md#run-monthly-consolidation). The
`nivel` inquiry groups cumulative totals by two, three, or four leading account
digits, requires the matching `X` title account, and renders through
[balance-comprobacion-nivel.typ](../reports/balance-comprobacion-nivel.typ).
The template accepts the manual's one- or two-line spacing setting. Its
grouping and exact layout have no verified legacy output comparison.
[ctbala02.rs](../src/contabilidad/ctbala02.rs) owns the menu-mapped CTBALA02
entry for the 2/3/4-digit title-account report. Both `ctbala02` and
`balance-comprobacion nivel` route through it to the shared balance calculation.
[balance_comprobacion_ocho.rs](../src/contabilidad/balance_comprobacion_ocho.rs)
reuses the analytical balances for the eight-digit report's account range and
currency selection. Its Typst report groups detail rows by the first two
account digits and accepts an optional extended company name. The manual's
exact grouping layout remains unverified.
[ctbala18.rs](../src/contabilidad/ctbala18.rs) routes the SQL menu's eight-digit
balance name to this shared report. The SQL filter contract and printed layout
remain unverified.
[ctbala08.rs](../src/contabilidad/ctbala08.rs) reuses the same consolidated
balances for the manual's `none`, two-digit, three-digit, combined two/three,
and four-digit subtotal choices. Its CSV and
[Typst report](../reports/ctbala08.typ) carry the currency, account range, and
line spacing, and can include an extended company name. Its `explorar` query
emits a hierarchy through up to six account levels, deriving parents from the
nearest shorter title-account code prefix. The legacy query tree and
exact calculation and layout parity remain open. Its `movimientos` query finds
vouchers with selected-currency lines for an account or title-account prefix,
then emits the active lines of each voucher from the journal CSV. Legacy
selection and ordering remain open. Its `consulta` route lets a user open a
listed account, return to its parent, or exit while writing each view to one
CSV stream; it reuses the same six-level tree and consolidated totals.
[ctdocu11.rs](../src/contabilidad/ctdocu11.rs) exposes the recovered CTDOCU11
menu name by routing to the CTBALA08 CSV report. The recovered form has a
balance-month field, `Buscar`, `Consulta`, and `Generar Balance` actions, and a
grid. Its query fields and result contract remain unknown, so the route does
not claim grid or calculation parity.
[ctbaex08.rs](../src/contabilidad/ctbaex08.rs) groups consolidated account
balances by each chart row's imported `legacy_PCTAEXT` code and external-chart
description. It derives selected-month movements from active journal rows and
uses the shared consolidated trial balance for ending balances. This is a
native adaptation of recovered CTBAEX08; month-net calculations and legacy
layout parity remain unverified.
[ctcobr80.rs](../src/contabilidad/ctcobr80.rs) reads current account and annex
balances from either the native consolidation snapshot or exported CTANAR
rows, then emits a CSV workpaper and dedicated Typst report. Native snapshots
must match the selected month; CTANAR does not store a month field. Prefix
subtotals are native interim behavior; exact legacy subtotal semantics,
printed layout, and the undocumented Cobra TXT record layout remain open.
[sumas_saldos.rs](../src/contabilidad/sumas_saldos.rs) joins register-level
balances with each account's Balance, P&L function, P&L nature, and cost-format
assignments. It can omit off-balance accounts. Title-level aggregation and the
subtitle aggregation use matching `X` title accounts. Inventory-book
calculations and the legacy worksheet formulas remain open. The Typst report
supports an 80-column layout that separates movement and balance fields from
format assignments and a 132-column layout that shows all fields horizontally.
The manual does not specify its 80-column split, so report parity is unverified.
Deleted chart rows do not participate in account labels or format assignments.
[ctvari06.rs](../src/contabilidad/ctvari06.rs) verifies a consolidated month,
then groups each selected voucher's currency totals into chart types A/P/G and
the remaining chart types. It marks rows whose other-account credit is zero for
review, following the manual's stated diagnostic. The
[CTVARI06 Typst report](../reports/ctvari06.typ) renders that CSV; legacy order
and exact layout remain unverified. Its account-type map excludes deleted chart
rows.
[documentos_pendientes.rs](../src/contabilidad/documentos_pendientes.rs)
derives document and annex balances from finalized journal CSV through a cutoff
date. It verifies voucher hashes and reference catalogs without requiring a
month-close run. `pendientes` reports balance-level-3 accounts. `saldo-anexo`
aggregates balance levels 2 and 3 by annex and journal currency. Neither report
converts amounts or matches foreign-exchange regularizations.
The same module builds the debt-aging workpaper from finalized document
balances and Table 94's account and day-range settings. It keeps the journal's
signed balances and reports documents without due dates separately when the
selection includes both overdue and upcoming documents.
It also builds a due-date portfolio workpaper from finalized document
balances, with an explicit accounting cutoff and filters for portfolio, annex
type, annex range, and due-date range. The account mapping reuses Table 94's
receivable/payable lists.
[estado_cuenta_documento.rs](../src/contabilidad/estado_cuenta_documento.rs)
builds the §8.4.6 statement from finalized voucher rows. It validates hashes
against raw finalized rows, then filters by document, account, annex, and
voucher-date ranges. It omits `_deleted=true` rows from report details and
totals and keeps debit and credit amounts separate by currency. The glosa comes
from voucher descriptions or movement memos. It can emit per-document totals
and does not convert currencies. Its account map uses active chart rows. The
date field and report layout remain unverified against legacy output.
[ctanac03.rs](../src/contabilidad/ctanac03.rs) builds the §8.4.5 bimonetary
account statement by annex. It filters finalized voucher rows by annex type,
annex-code range, and voucher-date range, then groups movements and native
currency totals by annex and account. It selects either the voucher description
or movement memo as glosa; report parity remains unverified against legacy
output.

[plan_de_cuentas.rs](../src/contabilidad/plan_de_cuentas.rs) imports account
codes, names and types from an exported Concar chart, then owns chart lookup,
edits, and setup commands. It maps the corresponding `CPL` fields to native
columns, including `PESTADO`. The `configurar-estado` command maintains `A` and
`V`; new voucher lines reject annulled accounts while historical rows remain
readable. Unmapped fields keep a `legacy_*` prefix.
[plan_de_cuentas/configuracion.rs](../src/contabilidad/plan_de_cuentas/configuracion.rs)
parses native chart settings for balance levels, annex types, document
references, due dates, reference currency, cost-center and area requirements,
inflation-adjustment flags, manual or automatic registration, payment-method
and tax-rate settings, account status, and fixed debit and credit destinations.
It exposes shared account-name, setting, area, and honorarios catalog maps.
Their CSV contract is documented in [workflows.md](workflows.md).
The `PVAREA` flag is shared by area and result-account cost workflows. The
inflation-adjustment flag records the account setting; its workflow remains
unimplemented. Payment-method and tax reporting are also not implemented.
`configurar-control` checks annex type
codes against the catalog owned by [anexos.rs](../src/contabilidad/anexos.rs).
[plan_de_cuentas_reportes.rs](../src/contabilidad/plan_de_cuentas_reportes.rs)
emits the manual's section 4.1.4 format-assigned account lists and section
4.1.5 automatic-account list. [plan-de-cuentas.typ](../reports/plan-de-cuentas.typ)
renders the section 4.1.3 range, field-name legend, and spacing options. The
[format report](../reports/plan-cuentas-por-formato.typ)
and [automatic-account report](../reports/plan-cuentas-automaticas.typ) render
each workflow separately.
[ctplan01.rs](../src/contabilidad/ctplan01.rs) and
[ctplan05.rs](../src/contabilidad/ctplan05.rs) route chart maintenance and
account lookup to [plan_de_cuentas.rs](../src/contabilidad/plan_de_cuentas.rs).
CTPLAN01 maps its `Consultar` and `Buscar` actions to the portable code/name
lookup; its limited fields and unresolved form parity are documented in the
[chart workflow](workflows.md).
[ctplan02.rs](../src/contabilidad/ctplan02.rs) and
[ctplan07.rs](../src/contabilidad/ctplan07.rs) select automatic and
format-assigned listings from
[plan_de_cuentas_reportes.rs](../src/contabilidad/plan_de_cuentas_reportes.rs).
[ctplan06.rs](../src/contabilidad/ctplan06.rs) selects active accounts by an
inclusive account range for the section 4.1.3 report. The [CTPLAN06 Typst
entry](../reports/ctplan06.typ) includes the shared
[chart report](../reports/plan-de-cuentas.typ).
[ctplex01.rs](../src/contabilidad/ctplex01.rs) imports and maintains the
external-account catalog in `code,description,account_type` CSV files. The
`ctplan01 configurar-externa` command edits the separate
`legacy_PCTAEXT` reference on a company chart account against this catalog.
Exact form validation and save behavior remain unverified.
[ctplex03.rs](../src/contabilidad/ctplex03.rs) lists that catalog by external
account range or groups active, non-title company accounts by their imported
`legacy_PCTAEXT` value. It marks the report as partial because its filters and
layout have not been compared with populated legacy output.
[plan_cuentas_sunat.rs](../src/contabilidad/plan_cuentas_sunat.rs) maintains
the independent SUNAT chart used by PDT Renta Anual §11.5.1. It validates the
native code, description, and indicator fields and provides CSV import,
maintenance, lookup, and alphabetical ordering. It also maintains a separate
CSV that assigns each company account to one SUNAT account and resolves the
names for listing. [ctplab01.rs](../src/contabilidad/ctplab01.rs) maps the
SQL menu command to these shared chart operations. SQL persistence and screen
behavior remain unverified.
[plan_cuentas_sunat/previo.rs](../src/contabilidad/plan_cuentas_sunat/previo.rs)
verifies the selected December consolidation, lists used accounts without a
mapping, and aggregates mapped opening and current-year values by SUNAT account
and currency. [ctbals02.rs](../src/contabilidad/ctbals02.rs) maintains that
workpaper by account and currency, renders the review through
[ctbals02.typ](../reports/ctbals02.typ), and writes the SUNAT text import for
whole-sol MN rows. It refuses USD conversion, fractional amounts, and nonzero
NIIF adjustments because the corresponding legacy rules are not established.
The review workpaper retains zero-value accounts, while the PDT export omits
rows without information and skips SUNAT account `89`, matching its import
instructions and the recovered handler at `decompiled.vb:521877–521959`.
[ctbals01.rs](../src/contabilidad/ctbals01.rs) exposes the SQL menu's §11.5.3
balance preview under its legacy name and delegates to the same CSV preview
workflow. SQL persistence and legacy output-file parity remain unverified.
[ctbals03.rs](../src/contabilidad/ctbals03.rs) exposes the SQL menu's §11.5.2
SUNAT account assignment under its legacy module name and delegates to the
same CSV mapping implementation.
[formatos_cuenta.rs](../src/contabilidad/formatos_cuenta.rs)
imports active Table 10–13 and 20, 21, 23, 71, and 72 account-format codes. The
primary and alternate format commands check each code against its table and
the account eligibility required by the manual. `PFORRE1` to Table 12,
`PFOR01` to Table 71, and `PFOR02` to Table 72 follow matching codes in the
supplied chart. `PFOR03`–`PFOR05` map to alternate balance, function, and nature
formats from Tables 20, 21, and 23. The supplied chart has no assignments for
these fields and their catalogs are empty, so no populated runtime example is
available. Legacy runtime behavior remains unverified.
[ctlibr101.rs](../src/contabilidad/ctlibr101.rs) maintains the native CSV
configuration for cost-register rubrics. It stores filter rubrics with
subjournal and account code lists, or formula rubrics as supplied text. The
[ctlibr1013.rs](../src/contabilidad/ctlibr1013.rs) applies monthly journal
filters to `FIL` rubrics and evaluates `FOR` formulas in configuration order.
The report marks its legacy calculation and presentation as partial.
[ctlibr102.rs](../src/contabilidad/ctlibr102.rs) applies the same rubric
configuration and formula engine to a twelve-month year view. Recovered CTLIB102
code exposes twelve monthly accumulators and a currency selection, but the
supplied manual does not document Format 10.2. Cost-center filtering and exact
legacy calculation and presentation remain unverified; the Typst report marks
the implementation partial.
[ctlibr103.rs](../src/contabilidad/ctlibr103.rs) adds the recovered annual
production-cost formula rows and uses the same monthly journal accumulator for
the six FIL categories. Opening and closing work-in-progress amounts come from a
year-and-currency CSV. The recovered setup gives formulas for indirect costs,
total consumption, and production cost. Its rubric-template command emits the
six required Format 10.1 filter rows. See [workflows.md](workflows.md) for its
CSV contract and remaining parity limits.
[subdiarios.rs](../src/contabilidad/subdiarios.rs) imports active Table 02 and
Table 42 rows to separate `code,name` catalogs. It owns the Table 02 catalog
and protects the six manual-listed system codes from maintenance, checks
journal and numbering references before deletion, and validates voucher
subjournals. If an export omits a manual-listed code, voucher validation still
accepts it without adding a synthetic catalog row. Automatic numbering reuses
the catalog's code validator.
[ctcias.rs](../src/contabilidad/ctcias.rs) maintains native company profiles
from the fields and chart-plan choices in manual §12.5. It supports create,
modify, search, lookup, current-exercise updates, empty-chart setup, chart
copy, PCGE 2011 chart import, native PCGE 2020 chart CSV import, optional annex
provisioning, and workspace path resolution. Copy resolves the configured
source company through the profile catalog and reads the source dataset under
the workspace root. In `shared` chart mode, only accounts and general tables
resolve through the final common company; the linked companies must use the
same exercise. Other datasets, including annexes, resolve through the selected
company. Exercise-specific files take precedence for the resolved owner when
present; catalogs not copied by the selected creation option continue to
resolve through the company profile.
PCGE 2011 setup imports active account rows from the exported `CPL01.csv` through
[plan_de_cuentas.rs](../src/contabilidad/plan_de_cuentas.rs). In the base
workspace layout, `shared` routes accounts and general tables to the common
company's directory; new or copied datasets resolve to the selected company.
Exercise files under the resolved owner's current exercise override the base
route for datasets other than annexes.
`migrar-tabla-general` copies the configured source's raw CTG export to
the target dataset. The `pcge2020_csv` mode accepts
a native account chart and `preparar-pcge2020` validates and copies a supplied
five-file package: accounts, annexes, closing rules, general tables, and
transfers. It does not generate official vendor template values. The CSV uses
full-year dates and does not initialize exercise data.
The legacy data file is named CTCIAS, but the menu module identifier was not
recovered.
[ctutil05.rs](../src/contabilidad/ctutil05.rs) implements PCGE 2020 new-exercise
options 1, 2, and 3, plus company-creation option 4. Option 1 copies five
validated company catalogs. Option 2 loads a supplied native PCGE 2020 chart
and general-table template, replaces Tables 02, 06, 07, 26, 42, 55, 58, and 93
with the target company's current rows, and copies its transfer and
bank-account catalogs. A supplied account CSV can replace the template chart,
which is the CSV path for the manual's custom Excel chart. Option 2 also copies
the bundle's closing rules; the manual does not explicitly list them for this
option. Option 3 copies seven catalogs from a model company whose current
exercise matches the requested year. Option 4 provisions the PCGE 2020 model
bundle, overlays recovered general tables, optionally copies annexes, copies
available purchase, sales, and honorarios parameter CSVs, and creates an empty
bank-account catalog. It does not infer whether option 4 copies model bank
records. Options 1–3 update the exercise profile and use year-specific
directories; option 4 writes under the configured company data route. When
present on the company's current route, option 2 copies the native
purchase, sales, and honorarios parameter CSVs after structural validation. It
preserves their account codes; CTUTIL50 equivalence adapters handle account
remapping separately. Annex identities outside option 4, journal movements,
opening balances, exact legacy naming, complete SQL table creation, and runtime
parity remain open.
[usuarios.rs](../src/contabilidad/usuarios.rs) stores user profiles with
Argon2id password hashes, operator grants by program code, and company
assignments. Its authorization command checks a user's password, program grant,
and company assignment. Accounting commands do not yet load these grants during
dispatch.
[ut0060.rs](../src/contabilidad/ut0060.rs) exposes the SQL menu's user-company
maintenance name and routes it to the CSV access workflow.
[ut1030.rs](../src/contabilidad/ut1030.rs) exposes the SQL menu's user-profile
name and routes it to the same CSV workflow.
[ut1060.rs](../src/contabilidad/ut1060.rs) exposes the SQL menu's
user-program maintenance name and routes it to the CSV program-access workflow.
[ctcomp01.rs](../src/contabilidad/ctcomp01.rs) models CTCOMP01 purchase
parameters as nine CSV catalogs: purchase accounts, purchase document types,
purchase subjournals, cash-purchase subjournals, cash-purchase accounts,
cash-purchase document types, general purchase settings, unaffected expense
accounts, and other-tax accounts.
Its validator joins these settings to the chart, Table 06 document types, Table
02 subjournals, and provider annexes. The settings
importers read detraction account, document type, minimum, and side from active
Table 53 rows; the generic supplier and IGV rate from Table 53 keys `XGEN` and
`TIGV`; purchase IGV and optional ISC accounts from Table 53 keys `IGV` and
`ISC`; the perception account from Table P1 key `CTAPCO`; the cash-purchase IGV
account from Table 59 key `CTAIGV`; and provider annex type `P` from Table 59
key `ANEC`. Account imports use the first eight description characters. The
`reference_annex_type` setting stores `ANEC`; `reference_annex` remains a
provider identity. Cash-purchase validation uses the configured annex type,
defaulting to `P` for older settings. Other purchase-table imports remain open.
The cash-purchase subjournal catalog validates against Table 02. When supplied
to CTMOVI45, it requires the voucher subjournal to appear in that catalog.
The cash-purchase account catalog validates against the chart. When supplied
to CTMOVI45, it requires each cash-purchase expense line to use a listed
account; the provision catalog's currency setting does not apply to that mode.
The cash-purchase document catalog validates against Table 06. When supplied
to CTREGC27, it filters cash-purchase rows by document type and leaves provision
rows unchanged. CTCOMP01 also stores the Format 8.1 column selector consumed by
CTREGC23; the [purchase-register workflow](workflows.md) documents its command
and source-field limits.
Its CTUTIL50 adapter applies keyed equivalence-plan rows to the normalized
purchase settings fields, checks the source value and active non-title target
account against CTUTIL22's validated equivalence map, and writes a replacement
CSV. It only handles the `purchases_53` and `cash_purchases_59` groups; their
mapping to normalized settings is a native contract, not verified legacy-table
parity.
[ctcond01.rs](../src/contabilidad/ctcond01.rs) maintains the non-domiciled
purchase parameter catalogs. It stores Table 06 document types and debit or
credit sides, Table 02 purchase subjournals, the income-tax account and
beneficiary annex type, other-tax accounts, reference currencies, and expense
accounts. Its validator joins those rows to the chart, document-type,
subjournal, and annex-type catalogs. Its account-role reader supplies the
acquisition, other-concept, and service income-tax checks used by CTGND entry.
The recovered form also opens CTA/RTA/BIEN-tagged tables and contains PDB
controls that the PLE manual does not map to these six catalogs; their
relationships and persistence remain unresolved. See the partial CTCOND01 row
in [SQL coverage](sql-coverage.md).
The recovered VB6 menu identifies CTMOVI09 as
Comprobantes de Compras and CTMOVI12 as Comprobantes de Ventas; recovered form
strings identify CTMOVF09 for §5.5; see
[legacy-binary-analysis.md](legacy-binary-analysis.md). The manual's §5.3
purchase-provision workflow is implemented in
[ctmovi09.rs](../src/contabilidad/ctmovi09.rs). The generator joins purchase
settings to the chart, annex, Table 06, Table 02, cost-center, area, and
general-table catalogs.
It prepares one purchase voucher with generated IGV, optional ISC, payable, and
configured detraction rows, plus user-supplied asset or expense rows. It stores
purchase-register metadata in purchase-prefixed journal columns. It carries
per-line Tasa codes, rates, and bases into the journal; the input fields and
Table 29 rate source are documented in [workflows.md](workflows.md). Its
header `memo` becomes the voucher description. Optional `detail_memo` supplies
the movement glosa, with a detail `memo` overriding it. Both purchase
generators accept the manual's M/V/C/F conversion inputs and use the shared
converter to emit a bimonetary voucher. The native mapping selects daily buy
for M and daily sell for V. The purchase generators pass the general-table
catalog to their shared line validator. Entering detraction data requires
Table 93 `PUDETRA=S` from the raw CTG export; an absent or disabled setting
blocks the entry. Table 53 provides the detraction account, document, minimum,
and side; invoice types `NA` and `PA` override the detraction side to debit.
The payable offset uses the side opposite the invoice document side. The
shared generator applies the configured 4 UIT minimum to
the document total, converts that minimum from MN for US vouchers using the
voucher rate, and posts the entered detraction amount separately. Recovered
`frmCTMOVI09` source supports this rule, while manual §4.11 describes a
different threshold operand; the workflow documentation records this parity
conflict and the remaining gaps.
The SQL `crear-cartera` command in
[`cartera.rs`](../src/contabilidad/ctmovi09/cartera.rs) ports
`frmCTMOVI09.GrabaCartera` from `CTCOMC`, `CTCOMD`, `CTTABL`, and `CPCARX`
CSVs. It emits a copy-on-write `CPCARX` file and leaves the SQL database
unchanged. Unordered source rows must agree on the values the recovered
handler reads; otherwise it stops with an ambiguity error.
[ctmovf09.rs](../src/contabilidad/ctmovf09.rs)
implements the partial §5.5 no-credit purchase flow. It folds IGV into
user-entered cost or expense details and omits a separate IGV posting. It
requires a purchase subjournal on register column 4. ISC handling and legacy
output parity remain unverified. [ctmovi45.rs](../src/contabilidad/ctmovi45.rs)
implements a partial §5.4 cash-purchase flow: purchase-register documents,
separate unaffected-account postings, cash IGV and perception postings,
cancellation and extra journal lines. It converts each purchase document's
taxable, unaffected, IGV, perception, ICBPER, and other-tax amounts from its
document currency to the voucher currency using the shared M/V/C/F converter.
The journal extension retains supplier, source currency, and applied conversion
metadata; register amounts use voucher currency. Extra detail rows retain
manual-supplied tax rate and base in purchase metadata, while their rate code
uses the shared Table 28/29 and purchase-line validators. Cash ICBPER and
other-tax amounts post to selected accounts and CTREGC27 reports their sum as
`other_taxes_amount`. The recovered form has no cash-purchase
detraction fields. Mixed document sides, exact tax and conversion parity, and
legacy output remain unverified.

The sample menu entry is CTMOVI43. The recovered parent form uses the CTMOVI45
detail form for the purchase register. [ctmovi43.rs](../src/contabilidad/ctmovi43.rs)
exposes the menu-level entry over the shared generator, while
[ctmovi45.rs](../src/contabilidad/ctmovi45.rs) retains the detail-module name.
SQL distribution module CTMOVI70 reaches the same generator through
[ctmovi70.rs](../src/contabilidad/ctmovi70.rs).
[ctmovi07.rs](../src/contabilidad/ctmovi07.rs) accepts a selected purchase
order, its warehouse receipts, and valued item lines as CSV. It checks the
order status, provider, and currency, rejects receipts from other orders, and
passes detail rows through the purchase generator in
[ctmovi09.rs](../src/contabilidad/ctmovi09.rs). The journal records order,
receipt, and item keys to prevent reposting and stores the source item values
for traceability. The legacy manual marks §5.10.1 as out of use; warehouse
DBF mapping, item-account selection, and populated voucher parity remain
unverified. [ctmovi41.rs](../src/contabilidad/ctmovi41.rs) exposes the SQL
menu's order-purchase name over this CSV generator. SQL field mapping and the
extra tax/detraction controls remain unverified.
[ctmovi31.rs](../src/contabilidad/ctmovi31.rs) adds the SISPAG order-purchase
path. Its native input contract requires the Table 93 `SISPAG` switch and a
normalized supplier-code CSV, then uses CTMOVI07's order, receipt, and
purchase-line flow. The recovered form contains a `93SISPAG` key and an S-mode
branch, plus SISPAG-specific supplier and account checks. It does not establish
the source supplier field or the Table 93 account mapping. The shared path
therefore provides partial coverage; SISPAG payment output and legacy voucher
parity remain open.
[ctmovi38.rs](../src/contabilidad/ctmovi38.rs) ports the active §5.10.3
warehouse-entry accounting path. It filters selected warehouse PE item rows by
supplier and inclusive PE-date range, then delegates purchase, tax, account,
and voucher validation to CTMOVI09. Its journal extension records each source
PE, date, and item to prevent reposting and preserve line provenance. Warehouse
data enters through CSV. Optional M/V/C/F exchange conversion reuses the shared
voucher converter and emits its standard bimonetary voucher shape. It reads the
same Table 93 `PUDETRA` setting for detraction postings. The external
SISALM/MODCOM DBF layout, item valuation, and exact legacy output remain
unverified. [ctmovc81.rs](../src/contabilidad/ctmovc81.rs) exposes the recovered
SQL menu's “Comprobante Compras - Parte de Entrada” name over this CSV workflow.
Its SQL selection and source-field mapping remain unverified.
[ctmovi48.rs](../src/contabilidad/ctmovi48.rs) exposes the recovered SQL menu's
warehouse-entry accounting form with document-date selection. It reuses the
CTMOVI38 CSV and CTMOVI09 purchase validation path while preserving PE
references in journal rows. The SQL query, source-field mapping, selection
details, and exact legacy output remain unverified.
[ctmovi36.rs](../src/contabilidad/ctmovi36.rs) exposes the recovered import
purchase form as CSV input and delegates purchase lines, account settings,
taxes, and conversion to CTMOVI09. It retains customs declaration, liquidation,
order, and shipment references on generated journal rows. It resolves the
liquidation type and destination description through Table 86, matching the
recovered form. It preserves each source detail amount in `legacy_dimport`
before conversion. The 2015 manual marks §5.10.4 out of use; the current menu
and form strings identify CTMOVI36 as Comprobante de Importación. Direct
ALMOVC/ALIMPCI/ALIMPDI input and exact legacy posting behavior remain
unverified.
[ctregc27.rs](../src/contabilidad/ctregc27.rs) builds a selected month's
purchase-register workpaper from the provision and cash-purchase metadata in
the journal and omits rows marked `_deleted=true`. It keeps journal currency
and uses the configured unaffected accounts when separating provision bases.
It supports no-recalc, the manual's normal S/ 10.00 cap, and adjusted modes.
The cap modes transfer capped amounts from unaffected to taxable base and keep
totals unchanged. Applying either cap per purchase is a native interpretation
pending legacy comparison. The complete legacy register schema, PDB/COA text
generation, source currency pairing, and legacy calculation parity remain
open. It adds an initially blank service-document field for non-domiciled
suppliers and preserves the configured PDB destination and external-purchase
flag.
[ctcomc01.rs](../src/contabilidad/ctcomc01.rs) selects cash-purchase records
from the journal by stored document or voucher date, applies the recovered
supplier/type/date/subjournal ordering choices, and writes CSV detail with
separate MN and US sums. It reuses CTREGC27's cash-purchase parser and stored
amounts. SQL selection and printed-layout parity remain unverified.
[ctregc22.rs](../src/contabilidad/ctregc22.rs) lists, searches, consults, and
modifies the generated archive by voucher/document identity. It supports IGV
and the non-domiciled service-document number, writes a replacement CSV, and
leaves the document total unchanged because the manual does not specify its
recalculation. The remaining legacy fields, selection details, and archive
parity are unverified.
[ctpdb01.rs](../src/contabilidad/ctpdb01.rs) prepares a partial PDB Compras
review from the purchase archive, active Table 06 codes, and supplier annexes.
It excludes SUNAT document type 02, groups other documents by provider,
currency, PDB destination, and external-purchase flag, and emits provider
consistency flags from optional CAO data. It flags each missing required name
field and keeps MN and US totals separate.
The workpaper includes taxable base, unaffected base, IGV, ISC, perception,
other taxes, and total as distinct amounts in detail and supplier summaries.
Recovered `FRefresca` builds the purchase grid from RUC, subjournal, voucher,
voucher date, document, document date, currency, taxable base, and unaffected
base fields (`decompiled.vb:544045–544090`). `FREPPDT01` checks the person
classes and stored consistency flags (`decompiled.vb:541050–541252`); the manual
also defines PNSDOC. The CLI supports exact RUC or identity-document lookup,
alphabetical ordering, and a consistency-only view with one row per summarized
supplier that has missing identity data. The text writer's field mapping was
not recovered.
The legacy PDB field mapping, destination-specific values, conversion date and
rate selection, and printed parity remain open. `ctpdb01 plantilla-pdb` emits
the 30-column input schema for `ctpdb01 exportar-pdb`, which passes caller
values through to the `C###########aaaamm.txt` filename. It does not derive PDB
rows from the review workpaper or validate SUNAT field codes. The row layout
and importer acceptance remain unverified. [ctpdb01.typ](../reports/ctpdb01.typ)
marks the review workpaper's limits.
`ctpdb01 soles` converts a generated review workpaper with the exact document
date's sale rate from `RATES.csv`, preserves source amounts, and writes a
separate partial workpaper rendered by
[ctpdb01-soles.typ](../reports/ctpdb01-soles.typ).
[ctpdb02.rs](../src/contabilidad/ctpdb02.rs) prepares the corresponding partial
PDB Ventas review from a CTREGV12 archive, current customer annexes, Table 06,
and sales-subjournal PDB settings. It selects voucher month, excludes zero
total documents from customer summaries while preserving those rows as
excluded details, and reports MN and US archive fields separately. It applies
the same customer consistency checks as CTPDB01. The recovered CTPDB02
generator reads `VT_MNIMPOR`, customer RUC, stored consistency flags, and the
sales currency/subjournal fields (`decompiled.vb:546339–546916`), but its text
serialization remains unclear. Its CLI supports exact customer RUC or
identity-document lookup, alphabetical ordering, and a consistency-only view
with one row per summarized customer that has missing identity data. The
official PDB text file, mapping of stored MN/US values to PDB fields, exact
grouping/order, external-sale archive generation, and legacy print parity
remain open. `ctpdb02 soles` projects the stored MN fields into a soles-focused
CSV and Typst review; it does not calculate an exchange conversion.
[ctpdb02.typ](../reports/ctpdb02.typ) marks that boundary.
[ctregc23.rs](../src/contabilidad/ctregc23.rs) filters that archive by month and
currency, applies the six recovered register orders, and writes a partial CSV
for [ctregc23.typ](../reports/ctregc23.typ). Its total row sums stored amount
fields, including ICBPER. [ctcomp01.rs](../src/contabilidad/ctcomp01.rs)
stores the nine recovered Format 8.1 column flags; CTREGC23 can pass them to
Typst to select the available report columns. The archive stores one aggregate
taxable base; its external service-document field starts blank and can be
reviewed through CTREGC22. It has no separate RETIR15 amount, so the report
marks that limit. Exact sorting, totals, group breaks, and report layout remain
unverified.
[ctregc34.rs](../src/contabilidad/ctregc34.rs) applies the recovered compact
purchase-register orders to the same archive and emits a partial workpaper for
[ctregc34.typ](../reports/ctregc34.typ). The archive does not store the
exchange-rate field shown by the recovered form, so the workpaper leaves it
blank. Report calculations and layout remain unverified.
[ctregc35.rs](../src/contabilidad/ctregc35.rs) exposes the non-Peru Libro de
Compras IVA route. It reuses CTREGC23's stored purchase fields and totals, and
restricts ordering to the five choices shown by the recovered form. Manual
§12.14 says the Reportes Varios module is not for use in Peru; CTREGC35-specific
columns, calculations, and printed layout remain unverified.
[ctregc10.rs](../src/contabilidad/ctregc10.rs) emits a partial workpaper for
the recovered CTREGC10 project, cost-center, and month selectors. It keeps
finalized, hash-verified journal details and calculates separate MN/US debit
and credit totals by reference-annex type and code, center, regular annex type
and code, and account. The mapping from the
project selector to the chart's reference annex is a native interpretation.
The Table 93 `TANEP` purchase-selection rule, legacy amount formulas, group
breaks, and printed layout remain unverified; [ctregc10.typ](../reports/ctregc10.typ)
states those limits in Spanish or English.
[ctregc36.rs](../src/contabilidad/ctregc36.rs) filters normalized PRA purchase
rows by register month and sorts them by rubric, document date, subjournal,
and voucher. It preserves the recovered purchase and cost-center fields for
[ctregc36.typ](../reports/ctregc36.typ). The source prints grouped subtotals,
but its account filters and amount allocation are not fully recovered, so this
workpaper does not calculate them.
[ctregc37.rs](../src/contabilidad/ctregc37.rs) selects normalized journal rows
by DFECCOM2 month and account, then preserves their annex, document, cheque,
currency, and account fields for [ctregc37.typ](../reports/ctregc37.typ).
Subjournal selection, conversion, grouping, and report totals remain partial.
[ctregc38.rs](../src/contabilidad/ctregc38.rs) selects purchase journal details
with area-enabled asset or expense accounts by voucher month, currency, and
area range. It preserves debit and credit separately and reports the document
IGV without allocating it to areas. The allocation formula, exact account
selection, and printed layout remain unverified;
[ctregc38.typ](../reports/ctregc38.typ) marks the report partial.
[ctregc44.rs](../src/contabilidad/ctregc44.rs) emits the recovered purchase
report with deduction details from that archive. It includes the stored
deduction number and date and writes a partial CSV for
[ctregc44.typ](../reports/ctregc44.typ). Provider-annex ordering, cross-currency
conversion, COA-SUNAT files, report calculations, and printed layout remain
unverified or unsupported.
[ctregc45.rs](../src/contabilidad/ctregc45.rs) prepares a CSV keyed by archive
record and purchase identity for manual reintegro amounts, then joins those
values to selected purchase rows. It preserves stored amounts and shows their
totals only when every selected row has a value; it totals only entered
reintegro amounts. The reintegro calculation, eligibility rule, and legacy
layout remain unknown.
[ctregc45.typ](../reports/ctregc45.typ) marks the workpaper partial.
[ctregc04.rs](../src/contabilidad/ctregc04.rs) emits the small bimonetary
purchase-register workpaper from a monthly archive and keyed annotations. The
[ctregc04.typ](../reports/ctregc04.typ) template renders its partial report.
[ctcoa02.rs](../src/contabilidad/ctcoa02.rs) and
[ctcoa03.rs](../src/contabilidad/ctcoa03.rs) maintain the legacy X58 invoice
and X68 credit/debit note archives as CSV. Their shared schema and CRUD operations
live in [ctcoa_archive.rs](../src/contabilidad/ctcoa_archive.rs). The import
path accepts `_deleted` markers from DBF export and emits only active records.
[ctcoa01.rs](../src/contabilidad/ctcoa01.rs) selects CTREGC22 purchases by month,
maps Table 06 document codes, and emits a partial CSV preview with generic
purchase-document rows, distinct credit/debit-note rows for SUNAT types 07/08,
and unclassified rows for missing mappings. It preserves source purchase
amounts and identifiers; it does not generate legacy X58/X68 archives or ASC
files because several legacy field mappings and selection rules remain
unresolved.
[ctcoa04.rs](../src/contabilidad/ctcoa04.rs) reads the X58 archive and writes a
CSV workpaper for [ctcoa04.typ](../reports/ctcoa04.typ). It preserves source
rows and marks the report partial. The X58/X68 archive generator, SUNAT text
output, legacy report grouping, and validation parity remain open.
[ctcoa06.rs](../src/contabilidad/ctcoa06.rs) maintains the five-field X61
supplier archive through the shared CSV archive operations. The monthly
supplier generator [ctcoa05.rs](../src/contabilidad/ctcoa05.rs) groups the
selected month of CTREGC27 purchase rows by RUC and writes X61 supplier CSV.
It preserves the provider name and leaves `X61CINTER` and `X61ESTADO` blank;
their recovered values are unknown. Review the generated archive with CTCOA06.
Legacy selection and validation parity remain unverified.
[ctlist14.rs](../src/contabilidad/ctlist14.rs) groups stored purchase totals by
provider and archive month for the [ctlist14.typ](../reports/ctlist14.typ)
comparison report.
[ctregc28.rs](../src/contabilidad/ctregc28.rs) builds a keyed DUA
reclassification worksheet from the same archive and joins entered MN/US
amounts into the additional report column for [ctregc28.typ](../reports/ctregc28.typ).
The worksheet preserves missing values as blank and totals only supplied
amounts; the legacy amount mapping, selection behavior, and printed layout
remain unverified.
[daot_compras.rs](../src/contabilidad/daot_compras.rs) aggregates the twelve
CTREGC22 purchase archives by provider and currency for a partial §11.2 review.
It omits `RL` and `RH` document types and preserves stored base, IGV, and total
amounts. An optional native annex CSV supplies provider person type; with it,
the workflow requires a status-`V` type-P annex and excludes person type `D`
(non-domiciled). Without that CSV the workpaper marks the filter unavailable.
Currency conversion, full DAOT selection, interactive provider correction,
PDTCOMP, COSTOS.TXT, and PDT 3500 export remain unsupported.
The same module searches a generated workpaper by exact RUC or document number;
RUC search includes that supplier's stored details, while document search needs
detail mode and returns the matching document with its supplier total.
[ctpdt01.rs](../src/contabilidad/ctpdt01.rs) builds the recovered §11.2 annex
consistency view from those twelve purchase archives and the current annex CSV.
It applies the manual's PJSR, PNSN, and PNSDOC checks using complementary
annex identity fields. Foreign-provider selection and the legacy PDTCOMP,
COSTOS.TXT, and PDT 3500 outputs remain unsupported.
[daot_ventas.rs](../src/contabilidad/daot_ventas.rs) aggregates the twelve
CTREGV12 sales archives by customer in soles using stored MN amounts, selecting
documents issued in the requested exercise. Detailed rows retain invoice
currency; the report does not recalculate exchange rates. An optional native
annex CSV supplies customer person type; with it, the workflow requires a
status-`V` type-C annex and excludes person type `D` (non-domiciled). Without
that CSV the workpaper marks the filter unavailable. Customer maintenance,
PDTVENT, and INGRESOS.TXT generation remain unsupported.
[ctpdt02.rs](../src/contabilidad/ctpdt02.rs) reuses the annual sales selection
to build the §11.3 annex consistency view. The shared DAOT identity checks
apply PJSR, PNSN, and PNSDOC to the current customer annex CSV. Foreign-customer
selection and the legacy PDTVENT, INGRESOS.TXT, and PDT 3500 outputs remain
unsupported.
[ctcomco1.rs](../src/contabilidad/ctcomco1.rs) reads the register columns
written by that generator, uses the provider name and RUC snapshots in the
journal, and renders the monthly purchase report with four manual sort keys
through [ctcomco1.typ](../reports/ctcomco1.typ).
The report collapses matching register markers on taxable and unaffected
detail rows. It derives IGV from the stored subtotal and bases. Per-document
exchange rates and exact legacy layout remain unavailable.
[numeracion_comprobantes.rs](../src/contabilidad/numeracion_comprobantes.rs)
validates maintained and existing counters against that catalog, and
[comprobantes.rs](../src/contabilidad/comprobantes.rs) passes the same catalog
when it assigns numbers during automatic registration. The CTNUME01
`ultimo-real` command reads a CTCOMC export and emits the selected month's
greatest voucher code for one subjournal as a partial result.
[ctnume01.rs](../src/contabilidad/ctnume01.rs) exposes the SQL edition's
CTNUME01 module name over that CSV counter workflow. SQL table storage and exact
real-last-voucher query behavior remain unverified.
[parametros_ventas.rs](../src/contabilidad/parametros_ventas.rs) maintains
manual §7.6.1 sales catalogs as CSV, including receivable accounts, document
types, subjournals, sales accounts, tax settings, and IGV/ISC rates. The manual's
format 14.1 column controls and legacy module mapping remain unresolved. Its
CTUTIL50 adapter applies `sales_56` equivalence-plan rows to normalized account
fields in the settings CSV after validating the source value and CTUTIL22 map;
the normalized field mapping is not verified against legacy Table 56.
[ctmovi12.rs](../src/contabilidad/ctmovi12.rs) implements the initial §5.6
sales-voucher generator under the recovered CTMOVI12 name. It builds receivable,
revenue, discount, ISC, IGV, and other-non-base rows and stores sales document
metadata in `sales_*` journal columns. The generator handles named and generic
customers, document-side configuration, multi-line tax-inclusive Boletas, and
manual ICBPER amount/account/annex inputs. ICBPER is persisted in
`sales_icbper_amount` and posted as a separate line.
When the sales header selects M, V, F, or C conversion, CTMOVI12 passes its
single-currency voucher through the shared converter. The output carries both
currency amounts and voucher-level rate metadata for normal registration.
Payment-method values follow each account's chart setting; the header value
supplies configured accounts, and detail values on unconfigured accounts fail.
For Boletas, it splits each taxable account line separately and leaves exempt
sales types untaxed. Per-line allocation and rounding are native choices; ICBPER
calculation and account-selection rules are not specified by the manual. The
legacy result remains unverified. The generator checks account-specific tax
codes against Table 28 or 29 in the shared general-table catalog and stores the
selected rate and base in journal rows. An omitted Table 29 rate comes from
TDESCRI characters 56–60; Table 28 needs an explicit rate. The separate IGV/ISC
calculation rates still come from sales rate CSVs. The default glosa follows
the manual's customer and referenced-document pattern. The sign
convention for discounts, note reference tax effects, rate calculations,
sales-register output, PDB export, and legacy output parity remain open.
Referenced-document IGV and taxable base values are preserved in journal
metadata but do not affect the interim posting calculation; see
[workflows.md](workflows.md).
[comprobantes.rs](../src/contabilidad/comprobantes.rs) enforces cost-center and
manual-registration settings when users add or edit vouchers. Registration
expands manual MN/US amounts into native currency rows. Its status inquiry
selects vouchers by year, month, and optional exact key from the state
and journal CSVs, verifies finalized hashes and currency balances, and reports
the optional description, conversion type, rate, rate date, rate selection, and
source currency stored in the state CSV. A missing or blank conversion flag
displays as `N`; other missing metadata stays blank.
Registration accepts an optional `voucher_description` template column and
copies it to the new state's `description` field. Conversion commands add a
`voucher_conversion` flag, which registration stores in the new state's
`conversion` field. Whole-voucher conversion also stores its type, resolved
rate, rate date, and selection in the state CSV. Per-line conversion type, rate
date, selection, and applied rate remain on journal detail rows. The shared
voucher report exposes those saved values in its CSV and a separate Typst table.
Its `eliminar` command checks the open month, then
writes the remaining journal and status rows to separate new files. It verifies
finalized details before removing them. Its `registrar` and `registrar-auto`
commands validate a new voucher and add its pending status row while writing
the merged journal and updated statuses to separate new files. The automatic
command also advances the numbering CSV. The
[carga_csv.rs](../src/contabilidad/comprobantes/carga_csv.rs) child replaces
the manual's Excel batch loader with a CSV template for its B–AK fields. It
validates a complete voucher batch in memory before writing new journal, state,
and optional numbering files. It supports retained or generated voucher
numbers and the existing M/V/C/F rate conversion path. The legacy sheet omits
the buy/sell side for F conversion, so the CSV adds an explicit selection field;
when an area is supplied, its account setting and Table 26 code are validated
against the optional area catalog. A required general-table catalog validates
voucher currencies against Table 03, payment methods against Table S1, and
tax-rate fields against the account's Tasa 1 or Tasa 2 setting and Table 28 or
29. Numeric rates are range-checked but not matched to the catalog description.
Secondary document references are limited to NA/ND documents, and cash-register
references require TK and MQ. The native ledger currently supports MN and US.
Exact import parity remains partial. The recovered `frmCTMOVI49` form has
CTMOVI35-prefixed validation strings. [ctmovi49.rs](../src/contabilidad/ctmovi49.rs)
exposes the CSV batch workflow under the form/menu name, while
[ctmovi35.rs](../src/contabilidad/ctmovi35.rs) remains a compatibility route.
Both use the shared loader.
[ctmovi47.rs](../src/contabilidad/ctmovi47.rs) also routes its legacy menu
name to the shared CSV batch loader. It provides the generic native voucher
template; the CTMOVI47 Excel workbook fields and mapping remain unrecovered.
[ctmovi94.rs](../src/contabilidad/ctmovi94.rs) routes the cheque-voucher import
menu to the same loader with retained or automatic numbering. Its workbook
fields and cheque-specific validation remain unrecovered.
[ctmovi32.rs](../src/contabilidad/ctmovi32.rs) adapts the manual's normalized
15-field CC and 17-field CD interface CSVs into the voucher batch importer. It
validates voucher keys and detail sequence, normalizes AAMMDD dates with an
explicit exercise year, and preserves P/F status; F vouchers pass the native
finalization checks and receive a native hash. It preserves raw CORIG, CFORM,
CTIPCOM, and non-extorned CEXTOR values in `legacy_*` journal columns without
assigning behavior to them. Extorned input records remain unsupported. The
[ctmovi40.rs](../src/contabilidad/ctmovi40.rs) SQL-interface adapter requires
a DDMMYY century map, preserves SQL's stored MN/US amounts and source
conversion fields plus per-line `DCODMON`, and passes each voucher through the
shared registrar. When the CD input contains `DTEIMPOR`, the adapter preserves
it as journal `te_amount`; `DFECCOM2` becomes journal `dfeccom2` for recovered
CTANAC cutoff selection. It retains `DFECDOC2` and `DFECVEN2` as raw
`legacy_dfecdoc2` and `legacy_dfecven2` metadata. Recovered
`RSLIB07.CreaCTDOCU` maps these fields to CTANAC `A1FECDOC` and `A1FECVEN`, and
falls back from blank `DFECVEN2` to `DFECDOC2`. This importer does not yet
apply that CTANAC mapping; SQL date serialization and populated-result parity
remain open. The importer accepts any subset of those four optional columns in
the 41- through 45-column CD layout. `--subjournal` limits the batch to one
exact subjournal and
its detail rows. `previsualizar` emits the same normalized batch as CSV before
catalog validation or writes. [ctmovi40.typ](../reports/ctmovi40.typ) formats
that preview as a Typst voucher report with a visible partial-parity notice. Its
optional CAN path maps the seven base annex fields and the CAN person/contact
fields with native mappings, preserves source values as `legacy_*`, merges
missing `(type,code)` keys into the current annex CSV, and passes that merged
data to validation and finalization before writing it in the same output batch
as journal and state. It preserves the 15 SQL detail columns without native
accounting mappings in `legacy_*` fields. For finalized imports, it compares
`CTOTAL` with the sum of debit `DIMPORT` amounts. The recovered
`RSLIB06.fCalculaDH3` query sums `DIMPORT` where `DDH='D'`, and
`fGrabaTotal` stores that value in `CTOTAL` when finalizing (decompiled source
lines 235132–235141 and 235493–235507). Pending vouchers keep the source total
without this comparison. Duplicate-key updates, legacy conversion behavior,
and populated-result parity remain open.
[ctmovi54.rs](../src/contabilidad/ctmovi54.rs) replaces the SQL FAQ's Excel
cash-purchase loader with a 42-column CSV template. It maps voucher rows through
the shared registrar, verifies included supplier codes against type-P annexes,
and stores purchase-register choices and the three source amount fields as
detail metadata. Converted rows use the shared rate engine; nonconverted rows
retain MN and US amounts. `Tipo Cambio para F` selects the buy rate with `M` or
the sell rate with `V` for each detail row, following the recovered CTMOVI61
mass-import validator. A file-level `buy` or `sell` value is a fallback for
blank fields. The FAQ does not define amount formulas, conversion calculations,
or import finalization, so those rules remain partial.
[ctmovi60.rs](../src/contabilidad/ctmovi60.rs) owns voucher-detail document
reference maintenance. The shared
[ctdocf.rs](../src/contabilidad/comprobantes/ctdocf.rs) module owns its CSV
schema and row mutations; changes require an open month, a pending voucher, and
an existing journal detail. [ctmovi60c.rs](../src/contabilidad/ctmovi60c.rs)
exposes the recovered read-only reference view through the same CTDOCF reader.
[ctmovi61.rs](../src/contabilidad/ctmovi61.rs) exports and validates the
recovered 36-column mass-purchase sheet and reads the previous 35-column
Contable template for compatibility. It maps Table 53 and Table 59 settings to
payable, tax, detracción, cost, and expense lines, then sends those lines
through the shared CSV voucher importer. For the recovered inaffected fields,
it validates the selected account and cost center. The no-credit flag requires
Table 53 subjournal description character 60 to be `4`; the generated expense
line includes IGV and omits the separate IGV line. The importer validates
periods and catalogs, writes new journal and state files, and finalizes the
generated vouchers. Its optional CTDOCF sidecar stores modified-document
references for purchase types 07 and 08 in the same output batch. Registration
can emit the recovered COM01/COM02/COM03 defaults into a new general-table CSV
and their legacy audit fields into a separate CSV sidecar. Exact posting and
populated legacy output parity remain partial.
[ctmovi62.rs](../src/contabilidad/ctmovi62.rs) exports and validates the 31
recovered mass-sales columns, then maps Table 56 account settings and chart
requirements into receivable, revenue, and tax detail rows. Its registration
path sends those rows through the shared CSV voucher importer, which checks
periods, catalogs, balances, and existing voucher keys before finalizing them.
[ctdocf.rs](../src/contabilidad/comprobantes/ctdocf.rs) writes the CTDOCF
sidecar for both imports and owns the shared reference key and edit contract.
Both import workflows call
[tablas_generales.rs](../src/contabilidad/tablas_generales.rs) to write the
legacy audit fields for inserted defaults.
CTMOVI62 records Table 56 XANUL sales in a separate
audit CSV and emits a zero-value receivable detail, keeping the voucher balanced
without posting the legacy one-sided amount. The sidecar records the recovered
legacy status, conversion type and flag, debit/credit totals, and the one-sided
receivable detail mapping. Its registration can emit a new general-table CSV
with recovered VEN01/VEN02/VEN03 defaults, preserving the source catalog. The
[ctmovi621.rs](../src/contabilidad/ctmovi621.rs) reads and updates the separate
Table 56 VEN01, VEN02, and VEN03 account settings used by the e-CONCAR PRO
`frmCTMOVI621` form. It validates the three accounts against the chart and
preserves unrelated and deleted rows when it emits an updated CSV. The mass
sales importer remains in CTMOVI62.
[transferencia_csv.rs](../src/contabilidad/comprobantes/transferencia_csv.rs)
child exports selected month or subjournal voucher ranges as separate journal
and state CSVs, preserving source schemas and validating finalized hashes and
currency balances. Its receiving command requires matching source and target
schemas, validates each voucher against destination catalogs and open periods,
then preserves the transferred status and metadata. Status preservation is a
native choice because the manual does not specify it. Voucher add, modification,
and registration commands require the
Table 02 catalog and reject unknown subjournal codes. Its `copiar` command
selects source detail by date, subjournal, and voucher, then emits a bimonetary
registration template with the same currency amounts and a new date. An
optional header description is carried as voucher metadata for registration.
Copying does not apply currency conversion. Its `reporte_totales` command
counts active status rows and journal lines by subjournal, including pending
vouchers. Deleted detail rows are omitted from counts but remain in finalized
hash checks. The
[reporte-totales-comprobantes.typ](../reports/reporte-totales-comprobantes.typ)
template renders these counts with per-subjournal and overall totals. Its
visual parity with a legacy report has not been checked. The
[ctmovi26.rs](../src/contabilidad/ctmovi26.rs) module exposes the SQL menu name
for the shared count workflow. Its annual month columns and separate totals
and records modes remain unported. The
[faltantes.rs](../src/contabilidad/comprobantes/faltantes.rs) child reports
missing native voucher numbers between active endpoints and enforces the
manual's first-number condition. Its Typst template renders the selected range;
native status data cannot prove that a gap was caused by deletion. The
[ctmovi14.rs](../src/contabilidad/ctmovi14.rs) module exposes this report under
the recovered legacy module name. SQL selection and deletion history remain
unverified.
[relacion.rs](../src/contabilidad/comprobantes/relacion.rs) child filters the
manual's voucher relationship report by month or subjournal, inclusive voucher
range, and status. It reports debit and credit totals by currency and checks
finalized hashes. It reads either `currency,amount` or `mn_amount,us_amount`
and omits deleted rows from totals while retaining them for hash checks. The
[relacion-comprobantes.typ](../reports/relacion-comprobantes.typ) template
renders the derived CSV; its layout has no verified legacy comparison. Its
[ctmovi04.rs](../src/contabilidad/ctmovi04.rs) module exposes the recovered SQL
menu name for this workflow. Its database query and printed layout remain
unverified. The
[bimoneda.rs](../src/contabilidad/comprobantes/bimoneda.rs) sibling reuses that
voucher selection and integrity validation, then emits journal details grouped
under their persisted MN and US currencies. The
[comprobantes-bimoneda.typ](../reports/comprobantes-bimoneda.typ) report supports
complete and two-page modes with one to three signature lines. The native
journal has no required source-currency marker or detail sequence, so the
bimonetary report prints persisted MN and US rows without pairing them. It reads
either `currency,amount` or `mn_amount,us_amount` and omits deleted detail rows.
The sample menu names this workflow `CTMOVI28`; [ctmovi28.rs](../src/contabilidad/ctmovi28.rs)
exposes that legacy module path for the same report.
Whole-voucher and per-line conversion metadata preserve source currency in
voucher state for [ctmovi08.rs](../src/contabilidad/ctmovi08.rs), the manual's
conditional report. It uses that marker or infers currency when the journal
contains only one. It reads either `currency,amount` or `mn_amount,us_amount`
journal columns. Older multi-currency vouchers without a marker remain
unreportable. Its [Typst report](../reports/ctmovi08.typ) supports the manual's
one- or two-voucher page modes, signature counts, and optional detail glosas;
exact legacy layout remains unverified. The
[reporte.rs](../src/contabilidad/comprobantes/reporte.rs) sibling reuses the
same voucher selection and integrity checks, then adds state metadata, native
journal detail fields, and per-currency totals. It expands each populated
currency in a bimonetary source row into a detail projection and omits deleted
rows from report details. The
[reporte-comprobantes.typ](../reports/reporte-comprobantes.typ) template renders
the voucher summaries and details with one- or two-line spacing. It uses a
stored sequence when available and otherwise numbers lines in journal order.
The report reads stored source currency and rate selection from voucher state
when available, and does not infer missing values. Exact legacy layout remains
unverified. The
[ctmovi06.rs](../src/contabilidad/ctmovi06.rs) module exposes this report under
the recovered SQL menu name. SQL selection and printed layout remain
unverified. The
[ctvari04.rs](../src/contabilidad/ctvari04.rs) module filters the shared report
by an inclusive month range, subjournal, and voucher range. It uses the same
CSV builder and Typst template; the legacy month-filter date basis remains
unverified. The
[detalle.rs](../src/contabilidad/comprobantes/detalle.rs) module validates
configured annexes and supplied document references against the native annex
and document type catalogs. Account settings make document references and due
dates mandatory when enabled; optional supplied references must still be
complete and catalog-valid, and optional dates must be valid. This preserves
references written by legacy posting flows even when the account does not
require them. The module maps the legacy detail field `DMEDPAG` to the native
`payment_method` column and requires it when `PVMEDPAG` is enabled in the chart.
It enforces the legacy field's eight-byte limit. The
[tipos_pago_programa.rs](../src/contabilidad/tipos_pago_programa.rs) module
imports Table 51, maintains the PGP program-to-method selections, and validates
payment methods for a newly added voucher when its PGP table, module, and
program are supplied. The submitted voucher is checked against Table 51 and
that selection; existing journal rows are not reinterpreted with the supplied
program context. Add, modify, register, and automatically numbered voucher
commands accept this context. It is not persisted in the journal, so callers
must supply it for every mutation.
[tipos_documento.rs](../src/contabilidad/tipos_documento.rs) imports active
Table 06 and Table 15 rows from the exported `CTG` table. It separates Table
15's debit/credit side from its fixed-width description. Chart loading checks
fixed destination references. `PVCONBAN` selects Table 15 for document type
validation; other accounts use Table 06. The same module creates and maintains
the native catalog, checking Table 06/15 code widths against
[cabeceras_tablas_generales.rs](../src/contabilidad/cabeceras_tablas_generales.rs).
[ctdocf01.rs](../src/contabilidad/ctdocf01.rs) imports and maintains the
separate DCR reference-document type catalog, preserving creation audit fields
when present. Add and modify update the matching Table 06 general-table row in
the same staged output directory: `CTIPDOR` maps to `TCLAVE`, while `CNOMDOR`
and `CCODSNT` form the 60-character `TDESCRI` value with the SUNAT code in
characters 59–60. Delete changes only DCR, matching the recovered delete
handler. Add accepts an audit user and stamps its creation date from the local
clock in the DBF date format (`YYYYMMDD`). Without an explicit user, both
creation audit fields stay blank. Other legacy validation, SQL persistence,
and populated SQL comparison remain open.
Reference currency is stored in the chart. The
[conversion.rs](../src/contabilidad/comprobantes/conversion.rs) child converts
a single-currency template into a bimonetary registration template with one
voucher rate, and converts 5.2 detail rows with per-line Table 17 M/V/C/F
selection or manual MN/US amounts. Both paths use the shared exchange-rate CSV
and fixed-point rate scale. Custom C rates share the recovered
`9999.999999` maximum across conversion paths. The 5.2 F input explicitly
selects buy or sell because the manual does not name a side. Whole-voucher
rates remain in voucher state; converted 5.2 rows retain resolved rate inputs
in journal detail columns, while voucher state keeps only the conversion flag
and source-currency marker when the source is known for that path. The
recovered `frmCTCOPI071.GrabaDetalle2` and `frmCTMOVI622` handlers divide MN
amounts by the rate, multiply US amounts by it, and round with
`Math.Round(..., 2)` (decompiled source lines 44574–44630 and 130604–130636).
The shared engine uses fixed-point midpoint-to-even rounding for those rules.
The manual's MN-to-US multiplication wording conflicts with the recovered
handlers; live legacy-result parity remains unverified.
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
15 side. It skips deleted rows and preserves physical row order for fallback
sequence numbers. It emits a CSV instead of persisting legacy reconciliation
state; currency conversion and ambiguous bank-to-ledger mappings remain
unsupported.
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
[ctconp04.rs](../src/contabilidad/conciliacion/ctconp04.rs) owns the
menu-mapped CTCONP04 process entry for manual §10.2.4. Its `comparar` and
`definitivo` functions delegate to the shared comparison and history workflows;
the generic `conciliacion` routes remain available.
[ctconp06.rs](../src/contabilidad/conciliacion/ctconp06.rs) owns CTCONP06's
manual-pair selection, deselection, listing, and comparison search. Pair
maintenance reads a one-statement CSV and writes a complete replacement to
standard output; the shared comparison validates movement references, amount,
side, and automatic-match status.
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
not establish legacy state parity. The `ctconr04` child groups latest pending
history rows by Table 16 category and bank, with debit and credit subtotals.
It derives common categories from the source side and document type because the
history does not retain a rubric; canceled cheques (012) and manual
regularizations (092) cannot be distinguished. Its CSV preserves the stored
movement date, optional accounting document date, and statement situation.
Exceptional category rules and legacy layout remain unverified. Its
[carga_inicial](../src/contabilidad/conciliacion/carga_inicial.rs) child owns
the native CSV of pending entries from the month before reconciliation starts,
keyed by bank, voucher and sequence. It copies each entry's ledger account and
currency from the bank account registry and its side from Table 15, and assigns
subjournal `90` and status `P`. It validates every stored row on each read. The
`ctconp08 imprimir` route writes all validated entries for the manual's
maintenance-screen print action. The
[reporte_documentos.rs](../src/contabilidad/conciliacion/reporte_documentos.rs)
child filters validated initial entries by inclusive bank and accounting-date
ranges and returns their CSV; the
[carga-inicial-conciliacion.typ](../reports/carga-inicial-conciliacion.typ)
template renders filtered or complete data as a landscape report. The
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
chart. Its CTUTIL50 adapter applies `bank_accounts` plan rows to `ledger_account`
by bank code after validating the source account and CTUTIL22 equivalence.
[ctcheq07.rs](../src/contabilidad/ctcheq07.rs) exposes the same CSV operations
under the legacy bank-account module name. Its `sincronizar` path updates
type-0 annex codes, names, and currencies from the bank registry.
`importar-sincronizado`, `agregar-sincronizado`, and
`modificar-sincronizado` publish the bank-account and annex CSVs together in a
new directory. `eliminar-sincronizado` removes a bank account and its type-0
annex together.
[anexos.rs](../src/contabilidad/anexos.rs) imports Table 07 and the `CAN`
annex table from exported CSV, owns the native annex-type and identity files,
and preserves unmapped legacy columns. It maps `CAO` person type, surnames,
given names, identity-document fields, and available contact/address fields to
native columns while keeping the source fields for review. `personas modificar`
maintains identity data and applies the manual's required names for natural
C/P/H annexes; `contacto modificar` maintains phone, address, province,
department, country, and postal code. The manual describes additional provider
fields that are absent from the supplied CAO schema. Voucher details carry
annex codes and validate them against the catalog when supplied; deletion does
not scan every historical journal. `prestadores modificar` enforces the
manual's required road type, road name, number, interior, zone type, zone name,
and reference when an H annex is marked non-domiciled. Those address fields
remain optional for a domiciled H annex. Stored code meanings and legacy screen
parity remain unverified.
[ctanex03.rs](../src/contabilidad/ctanex03.rs) creates a new annex and its
person profile in one native CSV row from a single-entry CSV. The source's
person-type choices and identity-document codes are supported; creation audit
metadata and exact RUC validation parity remain unverified.
[ctanex07.rs](../src/contabilidad/ctanex07.rs) reads a source `CANxx.DBF`,
decodes its configured code page, and imports active annex rows through the
annex type catalog. It appends only missing `(type, code)` keys into a new
`ANEXOS.csv` directory and unions source and destination columns. Existing
destination rows win. The prior normalized-CSV form remains under
`cargar-csv`. The decompiled handler's companion CAO profile writes, source
pairing, and populated-result parity remain unverified.
[ctanex08.rs](../src/contabilidad/ctanex08.rs) replaces the SQL menu's Excel
annex load with a CSV-native import. It validates source and current native
annex files against the type catalog, then appends only missing keys to a new
output directory. The recovered form does not establish workbook columns or
SQL update behavior, so legacy parity remains partial.
[ctcier01.rs](../src/contabilidad/ctcier01.rs) imports legacy CCI/CID closing
tables and owns the native year-end closing-rule CSV, checking its account
references against the chart. It preserves CCI headers without active CID
details as rule `00`. CTMOVI25 treats these rows as configured sequences when
checking that their manual vouchers exist. The public `ctcier01` CLI route
exposes this maintenance path under the recovered menu name; `asientos-cierre`
remains the shared year-end workflow route.
[ctcier02.rs](../src/contabilidad/ctcier02.rs) emits the selected closing
sequence for the report. The public `ctcier02` CLI route exposes emission under
the recovered menu name; `asientos-cierre` remains the shared workflow route.
[tabla-cierre.typ](../reports/tabla-cierre.typ) renders the sequence and maps
the manual's 1/2 spacing choice to compact or expanded row padding; exact legacy
selection, spacing, and layout remain unverified.
[ctmovi99.rs](../src/contabilidad/ctmovi99.rs) implements CTMOVI99's year-end
closing workflow. The public `ctmovi99 generar` route exposes sequence
generation under the recovered menu ID. It prepares one December closing
voucher at a time from consolidated, finalized annual journal balances. It
accepts `currency,amount` and `mn_amount,us_amount` journal layouts and emits a
bimonetary template. It validates
the December month and monthly consolidation cutoffs with `MesContable`. It
reverses source balances for `S` and offsets them to configured targets for
`T`, preserving detail fields and balancing MN and US separately. It requires
earlier non-omitted configured sequences' December subjournal `99` vouchers to
be present before generating a later one, and rejects backfilling when a later
configured voucher already exists. Sequences 001–012 also require the December
preview fingerprint to match the current states, journal, chart, rates, and
optional cost-center, annex, and document-type catalogs. Registering another
voucher changes the journal or states and makes that fingerprint stale until a
new preview consolidation runs. The generic voucher-registration path cannot
enforce the final preview after sequence 012 before manual entries 013 and 014.
Sequences 015 and 016 require December to remain in preview status but do not
check its fingerprint. The manual places these generated entries after manual
entries 013 and 014 and before definitive consolidation, without specifying a
new preview between them. This is a native calculation; the manual and empty
sample journal do not establish exact legacy aggregation or line ordering. The
generator reserves sequences 013 and 014 for manual entries and rejects
requests to generate them, per §5.14.4.
`X` operation sequences are not generated. Sequence 017 follows the manual's
reopen step: it
requires the November `REAPERTURA` boundary, validates earlier months through
November, and checks December's finalized vouchers and references without
requiring December to remain consolidated. Other generated sequences require
December to be consolidated. The closing command does not receive the next
year's journal, so it cannot verify that the opening voucher was registered
before the reopening. Its `verificar-saldos` command checks for nonzero MN or
US balances from account code `60` onward after definitive December
consolidation, as required by manual §5.14.4 step 7. Its `generar-registrar`
command passes one in-memory generated sequence through the closing-specific
voucher writer. It applies the same period, preview, and sequence checks as
generation and writes pending journal and state outputs. Users must consolidate
each registered voucher before generating the next one. Separate generation
and registration commands remain available for reviewable CSV templates.
[asientos_apertura.rs](../src/contabilidad/asientos_apertura.rs) implements the
manual-driven opening-entry workflow.
It validates the documented prerequisites, requires prior-year journal data,
and checks prior December's
definitive consolidation, repeats consolidation checks for every month with
records through December, checks configured closing vouchers before sequence
017, rejects sequence 017 if it is already posted, checks account-code
continuity, and requires an open target month. It rejects nonzero closing
balances on accounts outside the balance types `A` and `P`. Its `generar`
command reads single-currency and bimonetary journal rows, then emits
registration templates from finalized balance-account rows
grouped by configured balance level: account, account plus annex, or account
plus annex and document identity. Required posting controls remain grouping
dimensions. Conflicting optional journal fields are blanked within a group.
Separate MN and US templates and one combined bimonetary template are
supported; the currencies balance independently. `generar-por-moneda` writes
one template for each currency and resolves optional fields within each
currency. `generar-registrar-por-moneda` numbers and validates each nonempty
template with the shared voucher sequence writer, then writes journal, pending
state, and numbering files together. It parses journal month prefixes as
`MesContable` before comparing them with the prior-year cutoff. It accepts
source-year and target-year catalogs separately. It accumulates `te_amount`
with the journal debit/credit side by opening group, including TE-only rows.
It rejects nonzero TE balances because CTMOVI25 only exposes MN and US opening
amounts and the terminal currency identity is unavailable.
[ctmovi25.rs](../src/cli/ctmovi25.rs) routes the legacy CTMOVI25 opening-entry
commands to `asientos_apertura.rs`; its accounting rules stay in
[contabilidad/ctmovi25.rs](../src/contabilidad/ctmovi25.rs). The CLI adapter also
retains `ctmovi25 reconstruir-saldos` as a native balance-snapshot rebuild
command. The rebuild validates consolidated history through a cutoff and writes
account and document balance snapshots for each recorded month from the
journal. Root `balances.csv` and `document-balances.csv` contain the cutoff
snapshots. The opening generator reuses consolidation's account and document
balance calculations for matching account, annex, and document groups while
retaining journal details for posting metadata. The legacy CBA0213, CCT0213,
CCA0213, and CCM0213 accumulator-file behavior remains unported.
[balance_dimensions.rs](../src/contabilidad/balance_dimensions.rs) owns the
shared balance-level enum and the annex/document fields used to group journal
rows. `asientos_apertura` uses the enum for opening-entry grouping. Table 55
and Table 58 adjustment workflows use the shared dimensions builder.
[ctutil22.rs](../src/contabilidad/ctutil22.rs) maintains account equivalences
in the `source_account,target_account` CSV used by `asientos_apertura` and
CTUTIL30. It validates both charts, excludes title accounts, and requires
matching account type, annex type, and reference currency, with a target
balance level no lower than the source. Its list and lookup commands include
active source accounts, chart names, and settings; updates write a complete CSV
to standard output.
Direct legacy table import and the original account-maintenance screen remain
unimplemented.

[ctutil10.rs](../src/contabilidad/ctutil10.rs) applies those equivalences to
account fields selected by an explicit table manifest. It validates the source
and target charts, emits a partial migration plan, and can publish a copy of the
company dataset with the mapped tables and target chart. The manifest names the
account fields because the complete legacy DBF field set is not recovered.
[ctutil30.rs](../src/contabilidad/ctutil30.rs) exposes the recovered 2027
opening-entry path for a new chart. It accepts an explicit CSV equivalence map,
checks the recovered account-type, annex, currency, and balance-level
constraints, then groups prior balances by the mapped account's controls before
writing the opening template. Its registration commands use the voucher
numbering and registration functions in `comprobantes.rs` to write new journal,
pending-state, and numbering CSVs for the combined or per-currency entry mode.
It reuses CTMOVI25's consolidation, closing-order, and voucher-balance checks.
The legacy equivalence DBF is not imported, and exact grouping and output
parity remain unverified.

[ctutil50.rs](../src/contabilidad/ctutil50.rs) audits normalized account
references from the thirteen parameter groups named by the recovered CTUTIL50
form against the shared CTUTIL22 equivalence map. It emits only references
without mappings for [ctutil50.typ](../reports/ctutil50.typ). Its `extraer-csv`
command reads named account fields from a normalized CSV into that reference
schema. The supplied materials do not recover all thirteen table schemas or
prove their account field mappings. Its `actualizar` command emits complete,
keyed source/target account updates for normalized references and fails if any
mapping is missing. Its `aplicar-csv` command applies one group's updates to a
normalized CSV when the caller supplies the key column and the update field
matches a CSV column. The command writes a new CSV to standard output and does
not modify input files. These commands do not infer the legacy table or field
mapping.
[ctutil60.rs](../src/contabilidad/ctutil60.rs) extracts account references from
normalized CSV exports and compares them with the supplied PCGE account CSV.
It writes only references whose account code is absent from the chart, with a
partial parity marker, for [ctutil60.typ](../reports/ctutil60.typ). Source
table, record key, and account field remain attached to each finding. Its
`homologar` command applies explicit source/target mappings to account fields
listed in a table manifest, copies the supplied target chart into the chosen
dataset path, and publishes a copied dataset with an auditable change report.
Inputs stay unchanged. The legacy form's account creation,
complete DBF field discovery, title-account rules, target chart version, and
runtime behavior remain unverified; the normalized adapter does not claim those
semantics.
[asientos_diferencia_cambio.rs](../src/contabilidad/asientos_diferencia_cambio.rs)
imports and maintains Table 55 settings, then derives the manual's first-stage
exchange-regularization candidates from finalized, consolidated journal rows.
It accepts either the `currency,amount` journal columns or the
`mn_amount,us_amount` columns. It groups balances by the account's configured
balance level and selects rows where the reference currency is zero and the
other currency is nonzero. It emits CSV work files. The
[ctregu04.rs](../src/contabilidad/ctregu04.rs)
entry creates one registration file per candidate currency or a template for
one explicitly selected currency. The batch command omits currencies with no
candidates. Each file reverses its candidate balances and offsets the total to
the configured XGA or XGP account. Monthly consolidation adds configured fixed
destinations to source and counter-account postings after registration. Those
signs and counterline aggregation are native rules; exact legacy account
selection and line details remain unverified. Using the chart reference
currency as the original currency also needs comparison with a populated
legacy result. Its CTUTIL50 adapter applies `exchange_regularization_55` account
updates by Table 55 key and revalidates all configured account roles against
the target chart. [ctregu01.rs](../src/contabilidad/ctregu01.rs) exposes the
candidate generator under its recovered module name.
[ctregu02.rs](../src/contabilidad/ctregu02.rs) owns the candidate consultation
and deletion route over the native CSV workpaper.
[ctregu03.rs](../src/contabilidad/ctregu03.rs) emits the optional print report
from the candidates and CTREGU04's generated voucher files. It applies the
recovered inclusive account range and line/detail options, matches generated
source details to candidate dimensions, and reports MN/US debit-credit totals.
Its [Typst template](../reports/ctregu03.typ) labels parity as partial while
SQL selection, exact layout, and populated legacy comparison remain open.
[asientos-diferencia-cambio.typ](../reports/asientos-diferencia-cambio.typ)
renders those candidates as a review report; it does not print a generated
voucher or claim parity with the legacy print action.
[asientos_fasb52.rs](../src/contabilidad/asientos_fasb52.rs) imports and
maintains Table 58 settings, then calculates month-end adjustment candidates
from finalized balances, the configured reference currency, and the UZ close
rate. Its `generar-asiento` path recalculates those candidates, checks Table 02
and unused voucher numbers, and writes a separate bimonetary registration CSV
for each currency with adjustments. `generar-registrar` uses the same generated
templates with the shared sequential voucher registrar, then writes the updated
journal and pending state files after all generated currencies validate. The
candidate's adjustment sign sets the account side; the configured XGA/XGP
counter account is selected by account type and signed reference balance.
Monthly consolidation applies fixed destinations to those source and
counter-account lines after registration. That account mapping and the
calculation's signed balances and cent rounding are native rules, not confirmed
legacy behavior. Drafts remain available for review before registration. Its
CTUTIL50 adapter applies
`fasb52_58` account entries by Table 58 key, preserves rate types, and
revalidates the full configuration against the target chart.
[ajuste-fasb52.typ](../reports/ajuste-fasb52.typ) renders the candidate CSV for
review; legacy calculation, posting, and print parity remain unverified.
[ctcuen05.rs](../src/contabilidad/ctcuen05.rs) exposes the Table 58
configuration commands under the SQL module name; the recovered VB6 form uses
the CTCUEP05 identifier for the same FASB 52 title.
The [ctfasb01.rs](../src/contabilidad/ctfasb01.rs) adapter exposes candidate
calculation. The [ctfasb04.rs](../src/contabilidad/ctfasb04.rs) adapter exposes
draft and registered voucher generation under the recovered SQL module name.
The related recovered CB screens use separate adapters:
The [ctfasb02.rs](../src/contabilidad/ctfasb02.rs) adapter lists, consults, and
removes rows from the generated FASB52 candidate CSV. Its compact listing maps
the recovered account, document, currency-balance, adjusted-balance, and
difference columns. Removing a candidate leaves registered vouchers intact.
The recovered detail screen uses fields beyond the candidate CSV, so exact
detail-screen parity remains unimplemented. [ctfasb03.rs](../src/contabilidad/ctfasb03.rs)
filters candidates by account range and prepares the account-and-annex report
for [ctfasb03.typ](../reports/ctfasb03.typ), including subtotals and spacing
selection. Spacing defaults to 1, matching the recovered form. The legacy
form's dynamic account-range defaults are not reproduced. The legacy output
layout and totals have not been compared with a populated Concar result.
[ctfasb05.rs](../src/contabilidad/ctfasb05.rs)
emits the selected candidate's detailed CSV fields and derives its monthly
voucher number from the manual's currency mapping. The source candidate does
not retain the legacy glosa, so that field remains blank.
[ctfact.rs](../src/contabilidad/ctfact.rs) imports and maintains CTFACT's year,
index_00 through index_12, and audit fields. [ctfact01.rs](../src/contabilidad/ctfact01.rs)
exposes the same behavior under the recovered CTFACT01 menu name for “Tabla
Índices Inflación”. The manual says this table and inflation adjustment are
out of use; no adjustment calculation is implemented.
[ctind01.rs](../src/contabilidad/ctind01.rs) imports and maintains recovered
CTIND01 adjusted-account/month rows as CSV. It preserves the legacy field
values, keys rows by account type, account, and month, and allows the approved
variation and audit fields to be changed. Inflation calculations and posting
remain outside this route.
[ctaju01.rs](../src/contabilidad/ctaju01.rs) imports and maintains the recovered
CAJ01 adjustment-account rows as CSV, keyed by account type and account to
adjust. It checks both accounts against the active chart and stamps changes
with the supplied user code and local date. The recovered form offers B, N, and
F categories; category-specific account rules, user authentication, the CAJ02
table relationship, and CTAJU03/04 calculations remain unverified.
[comprobantes.rs](../src/contabilidad/comprobantes.rs) assigns the number and
writes the pending state and journal rows.
The native inputs cannot prove that the legacy final closing voucher was left
unprocessed.
[centros_costo.rs](../src/contabilidad/centros_costo.rs) owns the `code,name`
cost-center CSV and checks journal and transfer-table references before deletion.
CTCOST report modules omit journal rows marked `_deleted=true` from workpaper
aggregation. Their account metadata loaders also skip deleted chart rows before
validating cost-format and cost-center settings.
[ctcost05.rs](../src/contabilidad/ctcost05.rs) validates a consolidated month,
currency, and inclusive center range, then separates prior movement in the
selected year, selected-month movement, and current-year movement by center.
The workpaper marks its scope as partial, and
[ctcost05.typ](../reports/ctcost05.typ) shows that legacy calculation and layout
parity is unverified.
[ctcost07.rs](../src/contabilidad/ctcost07.rs) validates a consolidated month,
selects an inclusive center range, and aggregates finalized journal debit and
credit by center and Table 12 cost format. The [Typst report](../reports/ctcost07.typ)
renders the monthly rubric workpaper and marks unresolved CONCAR rules. Its
output keeps debit and credit separate; exact legacy subtotals and sign
presentation remain unverified.
[ctcost08.rs](../src/contabilidad/ctcost08.rs) validates a consolidated month,
selects a currency and inclusive center range, and builds a partial workpaper
from finalized costed journal rows. It groups by Table 12 format, two-digit
account title, and register account. It retains debit and credit separately.
The [Typst report](../reports/ctcost08.typ) renders rubric and account subtotal
views and marks unresolved CONCAR rules. Expense filtering, legacy signs,
subtotal semantics, and line order are not established by the available sources.
[ctcost09.rs](../src/contabilidad/ctcost09.rs) selects the month or an
implementation-defined January-through-month accumulation and emits a
columnar workpaper by center and Table 12 rubric. It keeps debit and credit in
separate columns because the recovered code does not establish the net formula.
The [Typst report](../reports/ctcost09.typ) marks this output partial; its
formula and layout have not been compared with a legacy result.
[ctcost30.rs](../src/contabilidad/ctcost30.rs) validates the consolidated
months through the selected month and groups monthly debit and credit by cost
center, Table 12 rubric, and account. It supports rubric or account subtotals
and optional pagination by center. The [Typst report](../reports/ctcost30.typ)
renders this annual workpaper and marks its CONCAR parity as unverified. Legacy
sign and subtotal formulas remain unverified.

[ctcost31.rs](../src/contabilidad/ctcost31.rs) validates the consolidated months
through the selected month and emits monthly debit and credit columns by center
and Table 12 cost format. Its workpaper marks the scope as partial, and its
[Typst report](../reports/ctcost31.typ) warns that legacy parity remains
unverified. The report can start each center on a new page. It keeps debit and
credit separate because legacy net-sign and subtotal rules remain unknown.
[ctcost32.rs](../src/contabilidad/ctcost32.rs) validates one consolidated month
and emits document-level center and account movements for the selected ranges.
It supports principal, movement, or both glosas and the manual's opposite-sign
option. The [Typst report](../reports/ctcost32.typ) groups the rows by center
and account and marks the workpaper as partial. Exact legacy text selection,
amount signs, and report layout remain unverified.
[ctcost33.rs](../src/contabilidad/ctcost33.rs) validates the months through the
selected month and consolidates debit and credit by Table 12 cost rubric for
the selected currency. It skips January's opening subjournal `00`. The
[Typst report](../reports/ctcost33.typ) marks legacy calculation and layout
parity as unverified; exact rubric ordering and subtotal behavior remain open.
[ctcost34.rs](../src/contabilidad/ctcost34.rs) validates the months through the
selected month and emits monthly debit and credit by cost-center code prefix,
Table 12 rubric, and account. The manual exposes center levels of one through
five characters; grouping by prefix is a native interpretation because the
available source does not show the report algorithm. Its
[Typst report](../reports/ctcost34.typ) renders center groups, rubric subtotals,
and account activity, and marks its CONCAR parity as unverified. Exact legacy
grouping, signs, and subtotal behavior remain unverified.
[ctcost35.rs](../src/contabilidad/ctcost35.rs) validates the months through the
selected month and emits monthly debit and credit by center and alternate cost
format from Table 72. It rejects missing or unnamed alternate formats. The
[Typst report](../reports/ctcost35.typ) warns that calculation and presentation
parity are unverified.
[ctcost13.rs](../src/contabilidad/ctcost13.rs) maps the SQL menu's single-month
cost-element report to journal CSV rows. It groups destination center accounts
(`DCUENTA`) with their source cost accounts (`DCTAORI`) and keeps MN and US
debit, credit, and net amounts separate. It interprets the account range as
destination center accounts and groups them by a two- or three-digit prefix.
The voucher-date period, range target, prefix grouping, net formula, opening
balance, consolidation, and exact legacy report behavior remain unverified.
[ctcost14.rs](../src/contabilidad/ctcost14.rs) adds the period form of the
cost-element workpaper. It validates the complete journal and chart through the
shared adapters, then selects cost-center accounts by the chosen currency,
inclusive month and account ranges, and 2-, 3-, or combined account prefixes.
It orders accounts by configured debit and credit destinations. Class-6
consolidation is rejected while its calculation is unknown. The report shows
movement net for the selected range; it has no recovered opening-balance rule.
Its [Typst report](../reports/ctcost14.typ) marks calculation and layout parity
partial.
[elementos_costo.rs](../src/contabilidad/elementos_costo.rs) reads the supplied
journal rows and emits movement and debit/credit balance totals by account and
cost center for accounts marked as requiring a center. It orders rows by the
configured debit destination, credit destination, and account code. The
[Typst report](../reports/elementos-costo.typ) supports page breaks by account
and marks the output partial; period scope, legacy ordering, and balance
presentation remain unverified. Its account settings map excludes deleted chart
rows.
[ctpvc01.rs](../src/contabilidad/ctpvc01.rs) emits cost-center activity by
account, annex, and Table 12 rubric for an inclusive document-date range. It
supports the manual's account, annex, and center ranges, summarized output,
reference-annex display, and account-annex-center or center-account-annex
ordering. Recovered code filters on `DFECCOM2`, which the legacy report labels
as document date. The [Typst report](../reports/ctpvc01.typ) marks the
workpaper partial; legacy summary grouping, amount presentation, and layout
parity remain unverified. Its account map excludes deleted chart rows.
[ctcost28.rs](../src/contabilidad/ctcost28.rs) exposes the SQL menu's monthly
annex-rubric-account report. Its form metadata supplies month, currency, center
range, optional annex range, and detail or rubric-summary mode. The command
requires an explicit voucher-date or document-date basis because the recovered
form does not establish which one the legacy query uses. It validates the
selected consolidated month and writes a CSV workpaper for
[ctcost28.typ](../reports/ctcost28.typ). SQL selection, aggregation, signs,
ordering, and layout remain unverified.
[areas.rs](../src/contabilidad/areas.rs) imports the Table 91 area-group catalog
and Table 26 areas, keeps the sample's group key as `group_code`, and maintains
the native area catalog. Cost-area reports load area names through the same
module, and deletion checks supplied journal references. CTAREA reports ignore
journal rows marked `_deleted=true`.
[ctarea01.rs](../src/contabilidad/ctarea01.rs) aggregates selected journal
rows by `document_date`, area, and currency. It requires the chart and selects
accounts with `requires_area=S`, matching the recovered handler's `PVAREA=S`
filter. It classifies debit as income and credit as expense, then calculates
net as income minus expense, following the recovered CTAREA05 area-report
mapping. The CSV retains debit and credit totals and adds the income, expense,
and net columns consumed by
[ctarea01.typ](../reports/ctarea01.typ). Exact CTAREA01 totals and legacy
presentation remain unverified without a populated comparison.
[ctarea08.rs](../src/contabilidad/ctarea08.rs) selects account movements by
inclusive `document_date` range (recovered `DFECCOM2`), area range, and
currency, then emits account/area, area, and grand totals for
[ctarea08.typ](../reports/ctarea08.typ). The 2023 sample menu labels this
area-account workflow CTAREA04; the recovered 2027 menu uses CTAREA08.
[ctarea06.rs](../src/contabilidad/ctarea06.rs) emits area-assigned account
movements for an inclusive `document_date` range (recovered `DFECCOM2`),
currency, and area selection. It supports three subtotal groups and three
glosa selections in the [ctarea06.typ](../reports/ctarea06.typ) report. It
starts its running balance at zero for the selected range because the manual
does not define opening balance, sign, or balance carry rules. Legacy ordering
and layout remain unverified.
[ctarea07.rs](../src/contabilidad/ctarea07.rs) lists pending balance-level-3
documents by area and supports the manual's three subtotal groups and three
glosa selections. The report filters by annex type and inclusive account-code
range, carries opening balances and voucher movements through an inclusive
date range, and writes CSV for [ctarea07.typ](../reports/ctarea07.typ). The
recovered 2027 form also asks for exercise; the CLI constrains selected dates
to that year and retains earlier entries in opening balances. This is a native
interpretation because the field's legacy effect is unknown. The manual does
not define the report's date field or balance rule; parity remains partial.
[ctarea05.rs](../src/contabilidad/ctarea05.rs) accumulates annual journal
debits and credits by `document_date` (recovered `DFECCOM2`) through the
selected month and currency. It requires the chart's `requires_area` control
and filters to `S`, matching the recovered `PVAREA=S` selection. It includes
journal rows without a status filter and labels unknown area codes
`NO DEFINIDA EN TABLA 26`. The recovered routine maps debit amounts to ingresos,
credit
amounts to egresos, and calculates net as ingresos minus egresos. The
[ctarea05.typ](../reports/ctarea05.typ) report renders those columns in a CSV
workpaper; printed layout and voucher-state filtering remain unverified.
[ctarea02.rs](../src/contabilidad/ctarea02.rs) selects journal movements by
inclusive `document_date` range (recovered `DFECCOM2`) and currency, then groups
them by assigned area. Its CSV and Typst report retain voucher and document
dates separately. It supports the manual's principal, movement, and combined
glosa options and writes debit/credit totals. Legacy ordering and sign
presentation remain unverified. CTAREA02, CTAREA06, CTAREA07, and CTAREA08 share
active chart-account name loading; rows marked `_deleted=true` do not enter
their account lookups. CTAREA03 and CTAREA04 also omit deleted chart rows from
their account settings and cash-account lookup.
[ctarea03.rs](../src/contabilidad/ctarea03.rs) accumulates by `document_date`
(recovered `DFECCOM2`) from January through the selected month and currency,
requires the chart's `requires_area=S` filter, groups assigned-area journal
rows by account, and writes gross debit/credit totals to
[ctarea03.typ](../reports/ctarea03.typ). It also totals assigned Table
91 group codes; an optional group catalog supplies names and validates the
assignments.
Table 71 classification, group subtotal behavior, sign rules, and legacy
presentation remain unverified. Its current scope and limitations are
documented in
[workflows.md](workflows.md#prepare-the-monthly-area-income-and-expense-workpaper).
[ctarea04.rs](../src/contabilidad/ctarea04.rs) reads account 104 movements from
the native journal, filters by document month and currency, and writes monthly
debit, credit, net movement, and selected-range running net to CSV.
[ctarea04.typ](../reports/ctarea04.typ) renders the workpaper and marks it
partial because its projected quota and ordinary/extraordinary categories are
not recovered. The recovered 2027 menu uses CTAREA04 for this cash-flow report;
the 2023 sample menu uses CTAREA04 for the area-account summary now exposed by
CTAREA08. The `ctarea04 resumen` CLI form routes that older menu entry to
CTAREA08 without changing the current cash-flow command.
[ctfluj01.rs](../src/contabilidad/ctfluj01.rs) maintains CTFLUJ01 cash-flow
rubrics and imports active Table 27 activities. [ctfluj02.rs](../src/contabilidad/ctfluj02.rs)
maintains the areas assigned to each rubric. Their single CSV workpaper keeps
rubrics and area assignments together so deleting a rubric also removes its
areas. [ctfluj03.rs](../src/contabilidad/ctfluj03.rs) validates finalized
vouchers through the selected month and groups gross debit/credit by configured
rubric and activity; [ctfluj03.typ](../reports/ctfluj03.typ) renders the
workpaper. Rubric `2001` combines gross P/V/F activity totals. The
[workflow page](workflows.md#emit-the-cash-flow-report) describes the Table 10
opening-cash and Table 11 inflation mappings. Net cash signs, the recovered
`2201G` alias, and printed layouts remain unverified.
The account settings map uses only active chart rows.
[ctpatn01.rs](../src/contabilidad/ctpatn01.rs) maintains equity statement
rubrics keyed by rubric and chart account, imports the recovered CTPATN01
fields, and writes the native CSV configuration. It validates mapped accounts
against the eligibility rule used by the equity movement report. Its audit
fields are preserved on import but not refreshed by native edits.
[ctpatn03.rs](../src/contabilidad/ctpatn03.rs) emits gross debit and credit
movements for those rubric/account mappings by active type N annex through the
selected month, in MN or US, including zero rows for the active-annex and
mapping cross-product. It checks the Table 93 prerequisite documented in the
[equity statement workflow](workflows.md#report-equity-statement-movements)
through [parametros_generales.rs](../src/contabilidad/parametros_generales.rs).
[ctpatn03.typ](../reports/ctpatn03.typ) renders the rows. The report requires
element-5 accounts configured with annex type N. The calendar-year
accumulation start is a documented assumption; net changes, opening/closing
balances, annex selection, and the CONASEV/3.19 layouts remain unimplemented or
unverified.
[ctcost41.rs](../src/contabilidad/ctcost41.rs) filters
document-level journal rows by voucher date, center, and area, then groups
details and totals by area and center. It reads an optional `area` journal
column and renders through [ctcost41.typ](../reports/ctcost41.typ). The shared
`PVAREA` chart flag enables the area check for cash-flow accounts and for result
accounts used in the special area-cost reports.
[tablas_generales.rs](../src/contabilidad/tablas_generales.rs) emits a selected
catalog and lists, looks up, adds, modifies, or removes raw CTG rows while
preserving source order and unknown fields. Add and modify stamp `TDATE` and
`THORA` from the local system clock when both columns exist. The CSV uses ISO
dates and 24-hour times; locale-specific formatting and table-specific defaults
remain outside the raw-row commands. It enforces the manual's fixed-table rules
for Tables 08, 09, 15–19, 27, 90, and 91; reserves Table 59 for purchase
parameters and Table 93 for supported parameter workflows; restricts Table 00
additions to setup; and prevents adding Table 03 currencies or deleting its
predefined MN, ME, and UZ codes. Supported special editors such as
`parametros-generales` retain their narrower update paths.
[tablas-generales.typ](../reports/tablas-generales.typ) renders the selected
catalog as a readable PDF; print, screen, and text layout parity remain
unverified. The sample menu names this workflow `CTTABL03`;
[cttabl03.rs](../src/contabilidad/cttabl03.rs) and its CLI alias use that name.
[cttabl01.rs](../src/contabilidad/cttabl01.rs) exposes the recovered two-level
general-table editor under its legacy module name. It uses Table 00 rows to
validate selected table codes and delegates raw CSV maintenance to
`tablas_generales.rs`; listing sorts active rows by `TCLAVE` per the recovered
SQL queries. SQL collation, locale-specific timestamp formatting, SQL-specific
defaults, and remaining table-level validation remain partial.
[ctmedi01.rs](../src/contabilidad/ctmedi01.rs) restricts the shared table
editor to Table 51, preserving the SQL menu's payment-method module name.
CPPAGP01 imports these entries for its program selections, and voucher
registration validates against the same catalog.
[ctregu10.rs](../src/contabilidad/ctregu10.rs) applies the same fixed-table
route to Table 55, whose exchange-adjustment settings feed
[asientos_diferencia_cambio.rs](../src/contabilidad/asientos_diferencia_cambio.rs).
[cabeceras_tablas_generales.rs](../src/contabilidad/cabeceras_tablas_generales.rs)
imports CTTABE headers, supports lookup and description changes, and preserves
unmapped legacy fields. [cttabe01.rs](../src/contabilidad/cttabe01.rs) exposes
that CSV workflow under the SQL edition's legacy module name. Its create
command adds a missing Table 00 name row; delete removes that row when present.
Both commands update the header catalog in a new output directory. SQL storage
and effects on rows in the user table remain unverified.
[parametros_generales.rs](../src/contabilidad/parametros_generales.rs) reads,
lists, and changes active Table 93 settings in the exported general-table CSV.
Boolean switches use `S` or `N`; `MONPRE` stores the budget currency as `MN` or
`US`. Consolidation uses `PUDISCOS` to gate the legacy `TT_COSDIS` distribution
center; the other switches and the all-accounts cost-center key remain open.
[ctpara01.rs](../src/contabilidad/ctpara01.rs) exposes the seven recovered
CTPARA01 Table 93 keys under the legacy CLI name. It filters listing to those
keys and rejects configuration keys without a recovered mapping. `PUMONPRE`
and the `MONPRE` key read by other budget workflows remain separate until
their mapping is established.
[ctcost42.rs](../src/contabilidad/ctcost42.rs) aggregates signed US and MN
journal amounts by center and area and renders through
[ctcost42.typ](../reports/ctcost42.typ). The area reports mark their scope
partial because the legacy sign formula and print layout remain unverified.
[ctcost43.rs](../src/contabilidad/ctcost43.rs) filters document-level rows by
date, center, and account ranges, then groups debit and credit totals by center
and account. It accepts principal or movement glosas and writes a CSV workpaper
for [ctcost43.typ](../reports/ctcost43.typ). The CSV takes the legacy spreadsheet
output's place; sign, subtotal, and layout parity remain unverified.
[ctcost44.rs](../src/contabilidad/ctcost44.rs) emits journal rows for a selected
month, cost center, and optional annex lower bound. Its Typst report preserves
the recovered cheque-reference field and labels the workflow obsolete and
partial. It does not calculate legacy income, expense, or balance columns, and
its selection and layout have not been compared with a populated CONCAR result.
[ctcost12.rs](../src/contabilidad/ctcost12.rs) groups selected-month class-6 to
class-9 destination rows by source and destination account, then
emits debit, credit, net, source subtotal, and grand total rows for MN or US.
Fixed-destination rows retain `automatic_source_account` provenance;
[ctmovi32.rs](../src/contabilidad/ctmovi32.rs) preserves imported `DCTAORI` as
`legacy_dctaori`. Exact eligibility, ordering, and printed parity remain
unverified. The separate
[cuentas_origen_destino.rs](../src/contabilidad/cuentas_origen_destino.rs)
workpaper lists configured destinations without calculating movement amounts.
[transferencias.rs](../src/contabilidad/transferencias.rs) imports exported
`CTRUTR` rows, preserves the optional `TT_COSDIS` value in native CSV, owns
transfer-table CSV maintenance, validates center and account references, and
prepares cost-center posting rows for consolidation. It handles element-6
source lines outside the 9X subjournal series and copies source dimensions to
paired element-9 and account-79 details, using `TT_COSDIS` as the pair's cost
center only when Table 93 `PUDISCOS` is enabled. Grouping and rounding parity
remain unverified. Its CTUTIL50 adapter applies `transfers` plan rows by
one-based row number to the debit or credit account after validating the source
value and target account prefix.
[cttran01.rs](../src/contabilidad/cttran01.rs) exposes this CSV maintenance
under the legacy SQL menu name. SQL table storage and exact form behavior remain
unported.
[consolidacion::ejecutar](../src/contabilidad/consolidacion.rs)
applies fixed destinations configured on chart accounts and can apply transfer
table postings when supplied. It reads Table 93 when transfer distribution is
requested. [ctcons01.rs](../src/contabilidad/ctcons01.rs) maps the
CTCONS01 operations to this workflow.
[ctcons02.rs](../src/contabilidad/ctcons02.rs) maps CTCONS02 reopening.
[export.rs](../src/export.rs) exports legacy tables and
[raw.rs](../src/raw.rs) preserves their original bytes.
[plan-de-cuentas.typ](../reports/plan-de-cuentas.typ) renders a native or
exported chart as a PDF. [ctdiar02.rs](../src/contabilidad/ctdiar02.rs) filters
journal rows to the selected currency from either single-currency or
bimonetary amount columns, then applies the inclusive subjournal range. It
selects the glosa from the stored voucher description or movement memo. It can
include voucher, subjournal, and general totals. It omits `_deleted=true` rows
from movements and totals. Before filtering, it validates journal structure,
chart references, and voucher balance. [ctdiar02.typ](../reports/ctdiar02.typ)
groups the report by subjournal and accepts company-name inputs. Legacy layout
parity is unverified.
[ctdiar01.rs](../src/contabilidad/ctdiar01.rs)
emits each selected voucher line with MN and US debit and credit columns and
optional voucher totals. It reads either single-currency or bimonetary amount
columns and omits rows marked `_deleted=true`.
[ctdiar01.typ](../reports/ctdiar01.typ) renders that
workpaper; legacy order and layout remain unverified. Its account labels come
from active chart rows.
[ctdiar03.rs](../src/contabilidad/ctdiar03.rs) groups journal debit and credit
amounts by the selected account-code prefix and currency. It accepts either
single-currency or bimonetary amount columns and omits rows marked
`_deleted=true`. Its
[Typst report](../reports/ctdiar03.typ) is a partial replacement for the
manual's Libro Diario a 2/3 dígitos report; currency selection, group-name
fallback, order, and page layout remain unverified.
[ctdiar04.rs](../src/contabilidad/ctdiar04.rs) adds an inclusive subjournal
range and groups the same selected-currency amounts by subjournal and account
prefix. It accepts single-currency or bimonetary amount columns, supports an
optional explicit report date, and omits rows marked
`_deleted=true`.
[Typst report](../reports/ctdiar04.typ) marks the output partial; currency
conversion, grouping labels, ordering, and page layout remain unverified.
[ctdiar05.rs](../src/contabilidad/ctdiar05.rs) maps the SQL menu's Reporte
Diario Resumen form to a monthly journal summary grouped by subjournal and
account prefix. It uses the selected currency, inclusive subjournal range,
account digits, heading mode, and split-by-subjournal option. It reads either
single-currency or bimonetary amount columns, then emits CSV and a
[Typst report](../reports/ctdiar05.typ). The SQL query, accumulator,
date field, heading fields, SQL collation, output ordering, and printed layout
remain unverified. The legacy split-by-subjournal option is screen-only; the
Typst report adapts it to page breaks.
[ctlibr51.rs](../src/contabilidad/ctlibr51.rs) emits the selected voucher
fields, annex, document references, glosa, and debit/credit amounts to a CSV
workpaper. It reads either `currency,amount` or `mn_amount,us_amount` journal
columns for the selected currency. [ctlibr51.typ](../reports/ctlibr51.typ)
renders it with the manual's currency, subjournal, glosa, totals, company-name,
and print-date options.
The official PLE 5.1 text file is generated through
[ctple51.rs](../src/contabilidad/ctple51.rs). The SQL menu's CTPLE551 command
exposes the same exporter through [ctple551.rs](../src/contabilidad/ctple551.rs).
The CTPLE553 route in [ctple553.rs](../src/contabilidad/ctple553.rs) filters
those movements to ledger accounts configured in the bank-account CSV.
Its exact legacy selection rule remains unverified.
The PLE 4.0 SQL menu route uses [ctplec51.rs](../src/contabilidad/ctplec51.rs),
which rejects voucher maps with `structured_cuo`.
[ctlibr52.rs](../src/contabilidad/ctlibr52.rs) selects consolidated journal
movements by month, currency, and subjournal range. It accepts either
`currency,amount` or `mn_amount,us_amount` journal columns.
[ctlibr52.typ](../reports/ctlibr52.typ) renders a readable workpaper
separate from the official PLE 5.2 text generated through
[ctple52.rs](../src/contabilidad/ctple52.rs). The SQL menu's CTPLE552 command
exposes the same exporter through [ctple552.rs](../src/contabilidad/ctple552.rs).
The PLE 4.0 SQL menu route uses [ctplec52.rs](../src/contabilidad/ctplec52.rs),
which rejects voucher maps with `structured_cuo`.
Its grouping and legacy report parity remain unverified.
[ctple561.rs](../src/contabilidad/ctple561.rs) and
[ctplec61.rs](../src/contabilidad/ctplec61.rs) expose the SQL PLE 5.0 and 4.0
menu entries for the same 13-field Libro Mayor exporter.
[ctple562.rs](../src/contabilidad/ctple562.rs) filters PLE 6.1 rows to ledger
accounts configured in the bank-account CSV. Its exact legacy selection rule
remains unverified.
[ctlibr32.rs](../src/contabilidad/ctlibr32.rs) joins month-end account balances
from the consolidated trial balance to bank details from
[cuentas_bancos.rs](../src/contabilidad/cuentas_bancos.rs). It emits ledger
account totals and bank-detail balances in the selected currency. The detail
reader accepts either `currency,amount` or `mn_amount,us_amount` journal
columns.
[ctlibr32.typ](../reports/ctlibr32.typ) renders the Format 3.2 workpaper with
the extended-company-name option. Bank detail allocation and legacy layout
remain unverified.
[libro_inventarios_auxiliares.rs](../src/contabilidad/libro_inventarios_auxiliares.rs)
joins consolidated account balances to annex identities and emits the shared
CSV for Formats 3.3–3.5. [ctlibr33.rs](../src/contabilidad/ctlibr33.rs)
selects accounts configured with client annex type `C`; [ctlibr34.rs](../src/contabilidad/ctlibr34.rs)
selects accounts with configured annex types; [ctlibr35.rs](../src/contabilidad/ctlibr35.rs)
emits summary balances grouped by annex; [ctlibr36.rs](../src/contabilidad/ctlibr36.rs)
emits account summaries for Format 3.6. Formats 3.3 and 3.4 summary mode emits
account balances, while detailed mode accumulates journal balances by annex
type and code. Formats 3.5 and 3.6 expose detailed third-party balance rows;
Format 3.6 limits detail to accounts with annex types configured. It does not
calculate a provision.
[anexos.rs](../src/contabilidad/anexos.rs) supplies annex names and identity
numbers. The [Format 3.3](../reports/ctlibr33.typ) and
[Format 3.4](../reports/ctlibr34.typ) Typst reports mark grouping and document
identity mapping as partial. [Format 3.5](../reports/ctlibr35.typ) leaves the
exact detail grouping and payment-voucher date open.
[Format 3.6](../reports/ctlibr36.typ) labels both modes partial because account
selection, provision formula, detailed grouping, and identity mapping are not
fully recovered.
[ctlibr89.rs](../src/contabilidad/ctlibr89.rs)
maintains book-value and amortization account settings in CSV, validating each
against the chart, and loads intangible type names and annex metadata before
joining cumulative journal balances by annex.
[ctlibr89.typ](../reports/ctlibr89.typ) renders the Format 3.9 workpaper;
balance signs, net calculation, and legacy ordering remain unverified.
[ctlibr311.rs](../src/contabilidad/ctlibr311.rs) selects chart accounts with
worker annex type `T` and groups consolidated balances by account and worker.
[ctlibr311.typ](../reports/ctlibr311.typ) renders worker identity, account
subtotals, and the final balance. Identity mapping and legacy row order remain
unverified.
[ctlibr312.rs](../src/contabilidad/ctlibr312.rs) selects chart accounts with
provider annex type `P` and reuses the shared auxiliary-ledger calculation for
summary and provider-detail modes. It writes provider-specific CSV columns and
record names. [ctlibr312.typ](../reports/ctlibr312.typ) renders both modes;
identity mapping, sign, zero-balance selection, and legacy layout remain
unverified.
[ctlibr313.rs](../src/contabilidad/ctlibr313.rs) selects accounts with
configured annex types and reuses the same summary/detail engine for Format
3.13. It gives detailed rows generic annex names and keys. The
[Typst report](../reports/ctlibr313.typ) renders account summaries or annex
details; annex assignment, identity, signs, zero-balance selection, and legacy
layout remain unverified.
[ctlibr314.rs](../src/contabilidad/ctlibr314.rs) reuses the worker-balance
calculation for account 47 and labels its detail rows as worker benefits.
[ctlibr314.typ](../reports/ctlibr314.typ) renders worker identity and account
totals. Worker-annex assignment, signs, row order, and legacy layout remain
unverified.
[ctlibr315.rs](../src/contabilidad/ctlibr315.rs) maintains account/level settings
for Format 3.15 and emits account-level balances for Level 2 or annex/document
balances for Level 3. [ctlibr315.typ](../reports/ctlibr315.typ) renders the
configured workpaper; document grouping, signs, zero-balance selection, and
legacy layout remain unverified.
[ctlibr317.rs](../src/contabilidad/ctlibr317.rs) filters the consolidated
balance workpaper by currency and the manual's Include Order Accounts option.
[ctlibr317.typ](../reports/ctlibr317.typ) renders the Format 3.17 account
balances and totals; official grouping and layout parity remain unverified.
[ctlibr316.rs](../src/contabilidad/ctlibr316.rs) maintains yearly capital and
shareholder settings in CSV, then joins them to consolidated account 50
balances for annex type `A`. [ctlibr316.typ](../reports/ctlibr316.typ) shows the
configured share counts, share type, identity, and ledger balance; legacy
allocation and report composition remain unverified.
[ratios.rs](../src/contabilidad/ratios.rs) maintains user-defined ratio
formulas and evaluates them against account balances and Tables 10, 11, and 13.
Its operands use the shared consolidated-balance and profit/loss loaders. The
[Typst report](../reports/ratios.typ) includes the formula, each item's value,
and a partial-parity notice; legacy signs, accumulation, account selection,
and spreadsheet layout have not been compared.
[ctdiar06.rs](../src/contabilidad/ctdiar06.rs) groups one subjournal's entries
by account, optional annex, and optional cost center, with both currencies
split into debit and credit totals. It reads either single-currency or
bimonetary amount columns and omits `_deleted=true` rows from aggregation. The
[Typst report](../reports/ctdiar06.typ) keeps the output partial because the
legacy net formula and presentation are not established.
[ctple531.rs](../src/contabilidad/ctple531.rs) stores the correction month,
voucher key, real date, and real period for omissions from earlier Diario and
Mayor books. It validates that the correcting voucher exists in the selected
month and marks the CSV register partial; it does not generate a PLE file.
[ctplm531.rs](../src/contabilidad/ctplm531.rs) exposes the same omission store
under the recovered Libro Mayor SQL menu identifier; both routes share the
same native schema and validations.
[ctplea11.rs](../src/contabilidad/ctplea11.rs) exposes that common CSV contract
under the Caja y Bancos omission menu name. Keep its file separate from the
Diario/Mayor register; a distinct legacy schema and SQL persistence path are
not recovered.
[libro-diario.typ](../reports/libro-diario.typ) and
[libro-mayor.typ](../reports/libro-mayor.typ) render journal and ledger CSVs.
[libro_mayor_bimoneda.rs](../src/contabilidad/libro_mayor_bimoneda.rs) emits
the section 7.5.1 ledger across MN and US in one workpaper. It validates the
native journal, applies the account range and selected principal or movement
glosa, reads `currency,amount` or `mn_amount,us_amount` columns, and passes
through the detail exchange rate when present. The shared journal translator
expands populated currency amounts into currency-specific balance-check rows.
It falls back to the voucher state's rate when the detail value is blank. The
detail handler reads `DTIPCAM` (`decompiled.vb:91107–91230`). Its Typst report
marks legacy opening balances, signs, order, and remaining layout parity as
partial.
[ctmayo01.rs](../src/contabilidad/ctmayo01.rs) exposes this workflow under the
SQL menu's legacy command name.
[ctmayo02.rs](../src/contabilidad/ctmayo02.rs) adapts that validated ledger
selection to the section 7.5.2 single-currency report. It keeps the recovered
account/subjournal/voucher ordering, derives each opening row from the selected
year's subjournal `00` debit and credit rows, and keeps subjournal `92` as a
movement. It requires one accounting year per journal file and includes opening
amounts in account and general totals. The Typst report marks equivalence to
legacy account accumulators, signs, and layout as unverified.
[ctmayo07.rs](../src/contabilidad/ctmayo07.rs) filters the shared ledger to an
inclusive month range and derives opening balances from earlier rows in the
selected currency. The SQL form's opening rule and report ordering remain
unverified.
[ctmayo08.rs](../src/contabilidad/ctmayo08.rs) filters the same ledger by
currency and inclusive month range, keeps movement debit and credit separate,
and emits gross totals without a net-balance field or opening row.
[ctmayo08.typ](../reports/ctmayo08.typ) renders the range report and marks its
legacy query, opening treatment, accumulation, and layout as unverified.
CTMAYO06, CTMAYO07, CTMAYO08, and CTMAYO43 validate month selections through
the shared `MesContable` type in [periodos.rs](../src/contabilidad/periodos.rs).
[ctmayo43.rs](../src/contabilidad/ctmayo43.rs) filters the shared ledger by
currency and inclusive month range, then writes selected movement columns.
[ctmayo44.rs](../src/contabilidad/ctmayo44.rs) owns the field catalog and
copy-on-write CSV field ordering used by that report. The
[CTMAYO43 Typst report](../reports/ctmayo43.typ) renders the selected columns
and marks SQL field, query, and layout parity as unverified.

[ctmayo06.rs](../src/contabilidad/ctmayo06.rs) aggregates the shared validated
ledger by account through the selected year-month and currency. It can group
accounts by the chart's type value for separate report sheets. Its Typst report
applies the selected standard or 6.1 heading label and line spacing; SQL
accumulator, class, and print-layout parity remain partial.

[ctmayo40.rs](../src/contabilidad/ctmayo40.rs) emits the SQL distribution's
cost-center ledger from finalized journal rows. It preserves MN and US
movement totals, can sum the SQL `CTBALH` monthly accumulator export for opening
balances, and adds finalized January opening vouchers from subjournals `00` and
`0000`. Without an accumulator export, it derives opening balances from earlier
current-year entries. It carries available cost-center, annex, and document
labels into the workpaper. [ctmayo40.typ](../reports/ctmayo40.typ) renders its
report.

[ctmayo03.rs](../src/contabilidad/ctmayo03.rs) emits the section 7.5.4
December movement by account and annex. It groups each selected account-annex
pair, keeps MN and US balances separate, and includes journal document fields.
It reads both amounts from dual-currency journal rows into one movement record.
[ctmayo03.typ](../reports/ctmayo03.typ) marks opening balances, posting-state
selection, signs, and layout as unverified.
[ctmayo04.rs](../src/contabilidad/ctmayo04.rs) groups section 7.5.6 ledger
balances by 2-, 3-, or full-account digits across a selected month range and
currency. It reads selected native amounts from either journal schema. Its
Typst report marks period selection, balance treatment, and layout parity as
partial.
[ctmayo05.rs](../src/contabilidad/ctmayo05.rs) emits the section 7.5.5
single-currency large-format ledger. It reuses the validated CTMAYO01 journal
selection and supports principal, movement, or both glosas, plus an optional
report date.
[tabla-cierre.typ](../reports/tabla-cierre.typ) renders the configured closing
rules from the `asientos-cierre listar` output.
[anexos.rs](../src/contabilidad/anexos.rs) owns the native annex and Table 07
catalogs, with imports from CAN and CAO plus annex maintenance.
[ctanex01.rs](../src/contabilidad/ctanex01.rs) routes the legacy §4.2.1 name
to shared CSV annex maintenance and adapts the recovered e-CONCAR batch annex
sheet into the native annex dataset. Annex validation and persistence stay in
[anexos.rs](../src/contabilidad/anexos.rs).
[ctanex06.rs](../src/contabilidad/ctanex06.rs) implements the menu-mapped
§4.2.2 report's type filter, code/name ordering, spacing, and page-by-type
selection.
[ctanex06.typ](../reports/ctanex06.typ) renders the report; legacy page layout
remains unverified. [anexos.typ](../reports/anexos.typ) renders the native
annex list.
[balance-comprobacion.typ](../reports/balance-comprobacion.typ) renders
consolidated analytical balances.
[ctbala03.rs](../src/contabilidad/ctbala03.rs) validates the selected
consolidated month, joins account balances to standard Table 10, alternate
Table 20, or official format 3.1, and aggregates by account type and rubric. Its
[Typst report](../reports/ctbala03.typ) renders side-by-side or continuous
sections. Opening-only mode reads January subjournal 00 balances; its
interaction with order accounts remains unverified. The report accepts the
short or extended company name and marks rubric formulas and legacy layout as
partial. CTBALA04 is a separate
historical/adjusted report.
[ctbala04.rs](../src/contabilidad/ctbala04.rs) groups supplied historical and
ACM adjustment values by the selected Table 10 or Table 20 rubric. It computes
the adjusted column by adding the supplied values. The
[Typst report](../reports/ctbala04.typ) renders the two print modes and order
accounts and accepts the short or extended company name. CTFACT adjustment
calculation and legacy value parity remain open.
[ctbala10.rs](../src/contabilidad/ctbala10.rs) emits the annual net-account
balance workpaper for a currency, account range, month range, and account-prefix
break. It reads the selected currency from either `currency,amount` or
`mn_amount,us_amount` and carries signed amounts into month-end balances. It
supports the recovered decimal, spacing, and percentage controls. The
percentage formulas and opening-balance treatment remain native choices
pending comparison. [ctbala10.typ](../reports/ctbala10.typ) keeps that parity
status visible.
[ctbala35.rs](../src/contabilidad/ctbala35.rs) emits the legacy inventory and
balance report for periods through 2010. It reads the selected currency from
either `currency,amount` or `mn_amount,us_amount`. It lists account totals and
the selected highest-balance annexes, with optional document details and
opening amounts. [ctbala35.typ](../reports/ctbala35.typ) renders the CSV.
Opening-subjournal selection, annex ranking, conversion behavior, and printed
parity remain unverified.
[balance_general_analitico.rs](../src/contabilidad/balance_general_analitico.rs)
joins cumulative account balances to the selected Table 10 or Table 20 account
format and emits a CSV workpaper. Its Typst template
[balance-general-analitico.typ](../reports/balance-general-analitico.typ)
prints the assigned rubro, account balances, and selected company name without
inferred format totals. Legacy arithmetic, exact account selection, subtotals,
sign presentation, and print layout remain unverified.
[ctbala34.rs](../src/contabilidad/ctbala34.rs) routes the recovered SQL menu
name to this shared workpaper and requires an explicit account format table.
[balance_general_analisis.rs](../src/contabilidad/balance_general_analisis.rs)
emits prior balance, selected-month movement, and current balance by account,
with the manual's January opening and optional ACM rules. It accepts journal
rows with `currency,amount` or `mn_amount,us_amount` columns. Its Typst template
[balance-general-analisis.typ](../reports/balance-general-analisis.typ) renders
the workpaper and accepts the short or extended company name. Subtotals and
legacy presentation parity remain unverified.
[ctbala14.rs](../src/contabilidad/ctbala14.rs) routes the recovered SQL menu
name to this shared balance-analysis workpaper.
[balance_general_doce_meses.rs](../src/contabilidad/balance_general_doce_meses.rs)
uses `MesContable` for the selected month and journal period prefixes, then
builds an annual opening balance and monthly CSV workpaper from `currency,amount`
or `mn_amount,us_amount` journal columns. Its Typst template
[balance-general-doce-meses.typ](../reports/balance-general-doce-meses.typ)
renders the workpaper and accepts the short or extended company name. The
invocation and CSV behavior are in
[workflows](workflows.md#emit-the-general-balance-through-each-month-of-the-fiscal-year-up-to-the-selected-month).
[ctbala16.rs](../src/contabilidad/ctbala16.rs) routes the recovered SQL menu
name to this shared workflow.
[ctbala40.rs](../src/contabilidad/ctbala40.rs) maps the annual analysis form
to the same workpaper and defaults its omitted measure to “Saldos del Mes,”
the recovered `optTipo1` choice. Dynamic format values and the system-date
print option remain unrepresented.
[ctbala27.rs](../src/contabilidad/ctbala27.rs) compares analytical balances
for two or three selected periods, keeping debit and credit balances separate.
It supports an explicit no-percentage mode only. The recovered form defaults
to absolute and relative values, which this route does not yet implement. Its
[Typst report](../reports/ctbala27.typ) marks parity partial; base-100 and
absolute/relative percentage modes, legacy account selection, rubrics, formulas,
signs, and print layout remain unverified.
CTBALA03, CTBALA04, and the general-balance account loaders skip `_deleted=true`
chart rows before reading format or adjustment settings.
[ganancias_perdidas.rs](../src/contabilidad/ganancias_perdidas.rs) owns the
shared workpaper loader. It validates consolidation state, maps account
assignments to the selected standard or alternate format, and accumulates
debit/credit activity from single-currency or bimonetary journal columns.
Function tables select type `G`; Nature tables select
account codes starting with `6` through `9`; Tables 71 and 72 select accounts
with assigned income/expense and alternate-cost rubrics. The shared account map
excludes deleted chart rows.
[ctlist10.rs](../src/contabilidad/ctlist10.rs) groups Table 71 monthly and
year-to-date debit and credit activity by rubric. The year-to-date columns
preserve the recovered work table's `ACUMULADO` field as separate gross sides;
they do not infer its legacy net formula. The
[CTLIST10 Typst report](../reports/ctlist10.typ) marks the work partial because
the legacy net formula and January-opening treatment have not been compared.
[ctlist11.rs](../src/contabilidad/ctlist11.rs) emits the journal rows behind
the selected month's Table 71 report grouped by rubric and account, matching
the recovered `PFOR01+PCUENTA` account index. The movement order within each
account remains in source order until its legacy index is recovered. The
[CTLIST11 Typst report](../reports/ctlist11.typ) keeps debit and credit
separate and marks the output partial because legacy row selection, order, and
opening treatment remain unverified.
[ctlist12.rs](../src/contabilidad/ctlist12.rs) emits monthly debit and credit
totals for each Table 72 rubric between the selected initial and final months.
It checks consolidation month by month. The
[CTLIST12 Typst report](../reports/ctlist12.typ) marks legacy selection, net
calculation, and comparative layout as unverified.
[ctdocu13.rs](../src/contabilidad/ctdocu13.rs) checks the selected month through
the balance workpaper, then emits the chosen subjournal and voucher range with
account names, movement references, MN/US amounts, and voucher totals. It omits
`_deleted=true` rows from movement and voucher totals. Its
[Typst report](../reports/ctdocu13.typ) applies the selected line spacing and
marks the unverified currency and presentation choices as partial.
[ganancias_perdidas_mes_acumulado.rs](../src/contabilidad/ganancias_perdidas_mes_acumulado.rs)
emits the CTGYP01 selected-month and year-to-date report. Its shared Typst
template accepts the short or extended company name. The
[rubric Typst report](../reports/ganancias-perdidas-rubros.typ) also renders
official CTGYP01 Form 3.20 from the formula-based Function/Table 11 workpaper.
Its account selection, calculations, official header, and layout remain
unverified against CONCAR output.
[ganancias_perdidas_analisis.rs](../src/contabilidad/ganancias_perdidas_analisis.rs)
emits the CTGYP05 account analysis for one month and applies the ACM filter;
its shared Typst template accepts the short or extended company name.
[ctgyp01.rs](../src/contabilidad/ctgyp01.rs) and
[ctgyp05.rs](../src/contabilidad/ctgyp05.rs) expose those workpapers under the
recovered module names and reuse the shared calculations and Typst templates.
[ganancias_perdidas_historico_ajustado.rs](../src/contabilidad/ganancias_perdidas_historico_ajustado.rs)
groups historical activity and supplied ACM adjustment rows by the selected
Function or Nature rubric. Its
[Typst report](../reports/ganancias-perdidas-historico-ajustado.typ) renders
monthly and year-to-date sections and accepts the short or extended company
name. The adjustment calculation, net rubric formula, exact account selection,
and legacy layout remain unverified; the
workflow and CSV contract are in
[workflows](workflows.md#emit-the-historical-and-adjusted-profit-and-loss-report).
[ctgyp02.rs](../src/contabilidad/ctgyp02.rs) exposes the recovered SQL menu
name for that same workpaper and report contract.
[ctgyp07.rs](../src/contabilidad/ctgyp07.rs) implements the recovered CTGYP07
menu entry. It validates the selected month range, selects Function or Nature
account assignments, and emits monthly debit/credit columns. Its
[Typst report](../reports/ctgyp07.typ) groups months for the 80-column form and
shows the selected range together for 132 columns. Account assignments come
from active chart rows. The report accepts the short or extended company name.
The `ctgyp03` command and report path remain compatibility aliases.
The
[month/acumulado](../reports/ganancias-perdidas-mes-acumulado.typ) and
[analysis](../reports/ganancias-perdidas-analisis.typ) entrypoints use the
[shared Typst template](../reports/ganancias-perdidas-common.typ). Neither
renders the net rubric summary; both preserve account-level debit and credit.
[ganancias_perdidas_rubros.rs](../src/contabilidad/ganancias_perdidas_rubros.rs)
calculates net amounts by rubric from the shared P&L workpaper, applies the
`xx99` subtotal and `F` formula rows, and marks the CSV partial. The manual
defines `F` references, but subtotal grouping, sign handling, account
selection, and printed layout still need comparison with legacy output. Its
[Typst report](../reports/ganancias-perdidas-rubros.typ) renders the partial
rubric workpaper; its workflow and CSV contract are in
[workflows](workflows.md#emit-profit-and-loss-by-rubric).
[ctgyp13.rs](../src/contabilidad/ctgyp13.rs) validates the selected month and
finalized vouchers, maps the selected Table 04 sales line to Table 05 cost
centers, and writes the period, currency, account format, and movement totals
to CSV. Its Typst report
[ctgyp13.typ](../reports/ctgyp13.typ) renders each center's account movements.
The SQL menu path [ctgyp70.rs](../src/contabilidad/ctgyp70.rs) accepts a month
range and cost-center code range, then emits monthly or range-accumulated
account movements using the shared P&L workpaper. It supports standard and
alternate function or nature formats and two account/center sort orders. The
legacy title-of-center grouping and exact calculation and print rules remain
unverified in [ctgyp70.typ](../reports/ctgyp70.typ).
The recovered SQL form [ctgyp30.rs](../src/contabilidad/ctgyp30.rs) groups
CTCOST movements by month, cost center or Table 04 title prefix, P&L format,
and selected account digits. It applies the trailing sign marker from the
format description and writes subtotals to CSV for
[ctgyp30.typ](../reports/ctgyp30.typ). Its `TERMINAL` option reads CTCOST's
`CT_TEDEBE` and `CT_TEHABER` fields when present; the supplied DBF schema lacks
them. Exact currency labeling, SQL result comparison, and Excel layout parity
remain unverified.
The recovered CTGYP09 form's [movement workpaper](../src/contabilidad/ctgyp09.rs)
filters CTCOST by line and month, then writes monthly and January-to-month
debit/credit totals by account for the [Typst report](../reports/ctgyp09.typ).
Table 62/64 rubric mapping and report formulas remain outside this workpaper.
The [CTGYP10 module](../src/contabilidad/ctgyp10.rs) lists type-`L` annexes,
requires the selected line to exist in that catalog, and filters CTCOST
movements by line, same-year month range, and currency. The workpaper preserves
monthly debit and credit totals by account in CSV for
[Typst rendering](../reports/ctgyp10.typ). Its Table 62/64 mapping, summary and
consolidated modes, zero-rubro behavior, and exact layout remain unverified.
The SQL menu's [CTGYP11 adapter](../src/contabilidad/ctgyp11.rs) validates its
line against the type-`L` annex catalog, selects a cutoff month, then calls the
same CTCOST movement aggregator for January through that month. The adapter
keeps the recovered module name and produces a separate
[Typst report](../reports/ctgyp11.typ). Its CBA modes and Table 22/24
calculations remain unported.
The recovered SQL form [CTCOST90](../src/contabilidad/ctcost90.rs) joins
CTCOMD details to CTPLAN accounts and Table 05 plus Table 13/23 labels. It
filters inclusive voucher-date and cost-center ranges, applies the selected
currency and grouping order, and writes signed account and hierarchy totals
for [Typst rendering](../reports/ctcost90.typ). SQL persistence, SQL collation,
duplicate-join behavior, populated-result comparison, and the original print
and spreadsheet layouts remain unverified.
The menu-named [ctgyp08.rs](../src/contabilidad/ctgyp08.rs) command reuses this
engine and its one-line selection; legacy multi-line output and screen choices
remain unverified. The report preserves debit and credit and marks its
unverified rubric arithmetic and legacy layout as partial.
The menu-named [ctgyp15b.rs](../src/contabilidad/ctgyp15b.rs) uses account
Table 21 and the selected primary annex to emit monthly debit/credit activity
from the selected starting month through the latest processed month. It checks
the consolidated journal and omits deleted rows and January subjournal `00`.
The recovered form exposes currency, initial year/month, and delegation; range
end, `DVANEXO` eligibility, grouping, analysis formulas, and spreadsheet layout
remain unverified in the [Typst report](../reports/ctgyp15b.typ).
Optional cost-center and document-type catalogs let consolidation validation
check journal references when the source rows require them.
The CTGYP07 workflow and CSV contract are in
[workflows](workflows.md#compare-profit-and-loss-by-month).
[documentos-pendientes.typ](../reports/documentos-pendientes.typ),
[saldo-anexo.typ](../reports/saldo-anexo.typ), and
[documentos-antiguedad.typ](../reports/documentos-antiguedad.typ) render the
pending-document, annex-balance, and debt-aging CSVs. The generic pending
report aggregates each document's MN and US amounts into one row; annex
balances remain grouped by journal currency.
[documentos-vencimiento.typ](../reports/documentos-vencimiento.typ) renders
the due-date portfolio CSV.
[ctdocu08.rs](../src/contabilidad/ctdocu08.rs) routes the SQL menu's
`CTDOCU08` name to the §8.3.6 due-date report without duplicating its query.
[ctdocu19.rs](../src/contabilidad/ctdocu19.rs) lists annex identities and
browses current balances from the native consolidation snapshot or exported
CTANAR rows for accounts with balance level 3. The browse can sort by annex
type/code or type/name, then query one annex and return its rows with MN and US
balances. The query CSV includes a total row. These commands read stored
balances; they do not recalculate them.
Six-level navigation, screen layout, and comparison with a populated legacy
result remain open.
[ctdocu02.rs](../src/contabilidad/documentos_pendientes/ctdocu02.rs) implements
the CTDOCU02 analytical document selections, reference-annex toggle, and
document/annex/account totals. It sums stored MN and US amounts separately,
with separate provision and cancellation dates in the CSV. Its regularization
dates, cutoff semantics, and displayed layout remain unverified;
[ctdocu02.typ](../reports/ctdocu02.typ) marks parity as partial.
[ctdocu03.rs](../src/contabilidad/documentos_pendientes/ctdocu03.rs) applies
CTDOCU03 annex-type and inclusive annex-range filters through the shared
document report engine. [ctdocu03.typ](../reports/ctdocu03.typ) uses the shared
CSV contract and reports the selected scope.
[ctdocu16.rs](../src/contabilidad/documentos_pendientes/ctdocu16.rs) exposes
the recovered CTDOCU16 “Por Anexo - Documento” workflow over the shared
document report engine. Its pending selector includes a document when either
stored MN or US balance is nonzero. The report includes the reference annex
and shows both balances side by side. It does not use the voucher's
source-currency marker for converted documents, so original-currency selection,
cutoff semantics, and layout remain unverified.
[ctdocu16.typ](../reports/ctdocu16.typ) uses the shared Typst contract and
marks parity partial.
[ctdocu04.rs](../src/contabilidad/ctdocu04.rs) emits CTDOCU04 account and
account-annex statements from journal movements, with opening and running
balances by currency, date and annex filters, and the recovered glosa modes.
It omits `_deleted=true` rows from report balances and movements. Voucher date
and UTC print time are native choices; its
[Typst report](../reports/ctdocu04.typ) marks parity partial.
[ctdocu18.rs](../src/contabilidad/ctdocu18.rs) emits CTDOCU18 statements for
balance-level-2 or level-3 accounts. It filters an account and voucher-date
range, keeps MN and US amounts separate, and supports per-account pagination
and an optional UTC print timestamp. It omits `_deleted=true` rows from report
balances and movements. Voucher date, balance calculations, form size, and
exact layout remain unverified in the
[Typst report](../reports/ctdocu18.typ).
[ctdocu26.rs](../src/contabilidad/ctdocu26.rs) emits a native project-balance
workpaper grouped by the explicitly selected primary or reference annex,
account, and cost center. It reports opening, period, and ending debit/credit
amounts for one currency and date range. Recovered CTDOCU26 code uses a
secondary date field and does not establish the project key, status selection,
balance formula, or grouping; its
[Typst report](../reports/ctdocu26.typ) marks these choices partial.
[ctdocu30.rs](../src/contabilidad/ctdocu30.rs) ports the SQL build's account
analysis query to CSV and Typst. It preserves signed MN and US values, supports
annex, cost-center, and income-type grouping, and applies the recovered date,
account, annex, reference-annex, area, and income-format filters. The query
joins journal details to voucher headers and accounts, with optional annex and
general-table labels; it does not filter voucher status. Detail workpapers
carry group and account headers, movement rows, and signed account, group, and
grand totals. Summary workpapers carry group totals and a grand total. The
workpaper includes voucher status for review. SQL collation, exact printed
layout, and comparison with populated SQL results remain open.
[cttri01.rs](../src/contabilidad/cttri01.rs) lists the SQL distribution's
monthly tax periods, identifies months missing from an exported `CTLQIC.csv`,
and closes one registered period while preserving the table's SQL columns. It
resolves creator and closer aliases through an optional `UT0030.csv` export.
Its [ventas submodule](../src/contabilidad/cttri01/ventas.rs) maps the monthly
`CTVENT` export to sales casillas in the `CTLQID` shape. It reads referenced
document dates, Table 56/93 rates, and configured account/subjournal formulas
from CSV exports. Its [compras submodule](../src/contabilidad/cttri01/compras.rs)
maps the monthly `CTCOMP` export to purchase-base casillas, applies the Table 53
subjournal classification, and evaluates purchase formula casillas against
`CTCOMD`. Its `liquidar` workflow reads the current sales workpaper and the
previous 11 monthly `CTVENT` exports to calculate the rolling coefficient,
purchase tax casillas, and liquidation total. The module also provides a CSV
template/apply path for editing the 33 prior-month coefficient inputs; it keeps
the current month fixed, rounds edited values to whole units, and recalculates
the coefficient and purchase totals. The
[cttri02.rs](../src/contabilidad/cttri02.rs) route exposes that workflow under
the recovered CTTRI02 form name. The SQL dialog's display formatting and
populated-result parity remain unverified. Its
[percepciones submodule](../src/contabilidad/cttri01/percepciones.rs)
reconstructs both SQL query branches from `CTCOMD`, `CTANEX`, `CTTABL`, and
`CTPLAN`, emits the detail CSV and Casilla 900 workpaper, and provides a Typst
detail report. It also emits the two recovered pipe-delimited SUNAT perception
records from their respective query branches. Its
[retenciones submodule](../src/contabilidad/cttri01/retenciones.rs) rebuilds
the retention SQL grouping from `CTCOMC`, `CTCOMD`, `CTANEX`, `CTTABL`, and
`CTPLAN`, then emits detail and Casilla 901. SQL collation, result ordering,
and comparison with populated SQL results remain open. It also emits
the legacy PDT and Declara Fácil ten-field ASCII records. Both entry points use
the recovered shared SQL selection; the old Declara Fácil-specific query
builder is not called. Its [rentas submodule](../src/contabilidad/cttri01/rentas.rs)
reads sales casillas, Table LI values, and `CTFACR` factor rows to calculate
rental casillas 301, 315, 380, 902, 312, and 904; it also upserts the selected
company's monthly `CTFACR` row. Its [deuda submodule](../src/contabilidad/cttri01/deuda.rs)
combines monthly stage casillas with prior `CTLQID` values and the shared
`CTLQFC`/`CTLQFD` journal-formula evaluator to calculate debt casillas and
Casilla 905. Its [declaracion submodule](../src/contabilidad/cttri01/declaracion.rs)
combines the six monthly workpapers, applies optional value overrides to
generated casillas or adds custom casillas from an override CSV, and writes
replacement `CTLQIC` and `CTLQID` CSVs into a new directory. Custom casilla
addition is a CSV-native extension; arbitrary-code entry in the legacy form is
unverified. When given current and edited formula-table CSVs, it also replaces
matching `CTLQFC` header rows and clears their `CTLQFD` detail groups before
adding the edited detail rows. The
[formulas submodule](../src/contabilidad/cttri01/formulas.rs) stages CTTRI03
fixed-amount or journal-filter formulas from CSV settings. Its
[recalculation command](../src/contabilidad/cttri01/recalcular.rs) applies
optional formula drafts to the sales, purchases, perceptions, retentions, renta,
and debt workpapers in dependency order. These commands stage table updates as
CSV and do not update SQL Server. Populated-result comparison and legacy Excel
output remain open.
[cttri06.rs](../src/contabilidad/cttri01/cttri06.rs) emits the CTTRI06
calculation detail for casillas 100, 102, 105, 106, 107, 110, 113, 114, 116,
119, 120, and 122 from monthly CTVENT/CTCOMP exports, CTDOCF references, and
Table 53 subjournal settings. It preserves the selected grid fields and adds a
separate rounded total row. SQL collation, row order, date formatting, and
comparison with populated SQL results remain open.
[cttri04.rs](../src/contabilidad/cttri01/cttri04.rs) projects the seven
read-only CTTRI04 sales-parameter grids from Table 56 into their displayed
`TCLAVE` and `DATO` columns and emits the 16 read-only variable-panel values.
The recovered `txtCCTAIGVDes` key predicate is malformed; the projection uses
the canonical `IGV` key, pending runtime comparison.
[cttri05.rs](../src/contabilidad/cttri01/cttri05.rs) projects the ten
read-only CTTRI05 purchase-parameter grids from Tables 53, 59, and 28 and its
26 read-only variable/detail values from exact Table keys. Tab 09 excludes the
`CTAIGV` key. SQL collation/order and populated-result comparison remain open.
[cttri07.rs](../src/contabilidad/cttri01/cttri07.rs) emits detail and grouped
movement CSVs for formula-backed tax casillas from `CTLQFC`, `CTLQFD`, and
`CTCOMD`. When casilla 301 has no formula, it uses current-month account-7
movements. Formula behavior and populated SQL comparison remain open.
The `regimen guardar` command updates the selected company's `CT_REGSUN` value
in a staged `CTCIAS.csv` export, adding the column when the export predates the
legacy schema migration.
[cttri08.rs](../src/contabilidad/cttri01/cttri08.rs) lists and edits the two
CTTRI08 views over existing Table LI rows. It updates only `TDESCRI`, combining
the read-only 30-character description with the supplied rate or value. It
does not add or delete rows or change audit fields. The output is a staged
`CTTABL.csv`; it does not update SQL Server. Value formatting and comparison
with populated SQL results remain open. The top-level
[cttri08 route](../src/contabilidad/cttri08.rs) forwards the legacy command name
to that shared implementation.
[ctbalc01.rs](../src/contabilidad/ctbalc01.rs) reconstructs the SQL balance
consultation from journal and chart CSVs. It emits selected-month opening,
debit, credit, and closing amounts for posting accounts, title-account prefix
totals, and a grand total. The movement checkbox includes zero-ending movement
accounts. With a `CTBALH` export, the checkbox path carries monthly net movement
into the selected period and applies nonzero `BMNSALI` or `BUSSALI` opening
resets before using the selected month's debit and credit fields. Its account
detail command reads the journal and chart, filters one level-1 posting account
to the selected month and currency, and emits voucher lines with optional
annex and general-table descriptions. The CSV keeps the raw codes when lookup
files are absent. [The Typst report](../reports/ctbalc01-detalle.typ) renders
the detail CSV. When supplied, `dfeccom2` drives its month filter and displayed
voucher date; normalized `date` is the unverified fallback. Fiscal-period
mapping, populated SQL comparison, legacy ordering, and exact layout remain
unverified. Its annex command groups level-2/3 posting
account rows by annex, with signed opening balance and selected-month debit,
credit, and closing balance. [The annex Typst report](../reports/ctbalc01-anexos.typ)
renders those rows. It compares the first two `voucher` characters with the
selected month, matching the recovered `pDetCta` prefix predicate. The query
has no date or year predicate, so the intended dataset year scope remains open.
The deeper voucher views remain open.
[ctbalc13.rs](../src/contabilidad/ctbalc13.rs) emits the selected-month
voucher detail for one level-2 account and annex, including the
legacy debit/credit split, document fields, cost center, area, glosa, reference
annex, and monthly total. The balance and P&L routes render through Typst.
The P&L routes emit January-to-cutoff or selected-month workpapers; route 03
also filters an exact cost center. Both routes retain debit/credit totals and
the recovered no-status-filter behavior. The source query filters on
`DFECCOM2`. If a journal supplies `dfeccom2`, the report uses it directly;
otherwise it falls back to normalized `date`, whose mapping to `DFECCOM2`
remains unverified. SQL collation and populated result comparison remain open.
[ctbalc14.rs](../src/contabilidad/ctbalc14.rs) emits the account, annex, and
document detail for balance and P&L routes. It filters exact months for balance
and calendar-year-to-cutoff for P&L, then reports selected-currency debit and
credit with the recovered document fields and total row. Its Typst report
replaces the spreadsheet output. If a journal supplies `dfeccom2`, the report
uses it directly; otherwise it falls back to normalized `date`, whose mapping
to `DFECCOM2` remains unverified. SQL collation, join behavior, and populated
result comparison remain open. Journal amount columns use the shared
`JournalAmounts` schema and currency selector; CTBALC14 also rejects negative
selected-currency amounts.
[ctbalc16.rs](../src/contabilidad/ctbalc16.rs) reads one voucher header and its
detail rows from CTCOMC and CTCOMD CSV projections. It reports the recovered
header fields and separate MN/US debit and credit totals. Optional UTFREC input
adds XML/PDF attachment numbers and BLOB availability. The existing CTMOVI02
attachment command extracts those files. SQL collation, formatting, duplicate
header keys, and populated result comparison remain unverified.
[ctbalc17.rs](../src/contabilidad/ctbalc17.rs) reads the selected CTCOMD line
by subjournal, voucher, and sequence, then resolves account, annex, general
table, and exchange-rate labels from CSV projections. It emits the recovered
reference document and amount fields through Typst. Duplicate line keys are
rejected because the SQL query has no ordering. Label catalogs may be omitted;
missing account or annex names stay blank, and general-table labels fall back
to the raw code. SQL formatting, collation, layout, and populated result
comparison remain unverified.
[ctbalc18.rs](../src/contabilidad/ctbalc18.rs) emits level-3 annex document
balances for `sTrp=01` and P&L document balances for `sTrp=02/03`. The P&L
routes support accumulated totals through the selected month or a signed
pre-month opening with selected-month debit and credit; route 03 filters one
exact cost center. When supplied, raw `dfeccom` follows the recovered
`LEFT(DFECCOM,4)` period predicate; normalized `date` is the fallback. Both
reports render through Typst. The fallback mapping, unordered `TOP 1`
document-date lookup, SQL collation, populated result comparison, and exact
layouts remain unverified.
[ctbalh11.rs](../src/contabilidad/ctbalh11.rs) compares monthly CTBALH debit,
credit, and net amounts across up to three years. It emits a long-form CSV and
Typst report, records each year's opening balance, and can apply the recovered
December closing-voucher calculation from year-tagged CTCOMC/CTCOMD exports.
The source SQL sums `DMNIMPOR` for closing net in both currencies. Exact dynamic
columns, SQL collation, and populated result comparison remain open.
[ctbala07.rs](../src/contabilidad/ctbala07.rs) reconstructs the SQL sums-and-
balances report from finalized journal rows. It supports monthly and
accumulated modes, optional order accounts, account classification, and
investment, transfer, and result balances. Its optional SQL path reads monthly
movement accumulators from `CTBALH` and account prefixes from `CTTABL` Table CG.
Monthly rows preserve the prior-period net as a signed opening balance (debit
positive, credit negative) and keep selected-period debit and credit separate;
accumulated rows sum period movements through the selected cutoff and use a
zero opening balance. Nonzero `X` title accounts receive debit and credit
prefix subtotals from matching account rows, with the title balance netted after
aggregation. With the CTBALH input, it calculates the synthetic `X` result row
from Table 11 (Function) or Table 13 (Nature, the default), using the assigned
P&L rubrics and their formulas. Monthly mode carries the prior month's result
as the signed opening balance; accumulated mode starts at zero. The current US
result calculation is zero, so it emits no nonzero US result row. The selected
result format is recorded in the CSV and shown in the Typst heading. Legacy
output comparison, fiscal-period mapping, exact classification rules, and
output layout remain unverified. The report maps chart levels 2 and 3 to the
recovered `+` marker; other levels have no marker.
The [Typst report](../reports/ctbala07.typ) accepts an 80- or 132-column layout.
The 80-column view splits balance and movement fields from the complementary
transfer, asset, and result fields; the exact legacy split remains unverified.
[ctdocu21.rs](../src/contabilidad/ctdocu21.rs) emits the CTDOCU21 account,
annex, and document statement. It selects one account, optionally filters an
inclusive annex range, carries finalized balances before the date range into
each annex opening, and prints separate MN and US running balances while
omitting `_deleted=true` rows from openings and movements. The
[Typst report](../reports/ctdocu21.typ) marks the glosa mapping, balance signs,
legacy order, and layout partial.
[ctcuen01.rs](../src/contabilidad/ctcuen01.rs) emits the annual account
movement workpaper for an explicit year, currency, account range, and month
range. It uses journal entries in subjournals 00 and 92 as opening balances,
reports monthly debit and credit separately, and calculates net as debit minus
credit. The original UI does not ask for a year, and opening/month selection,
zero-month rows, and printed layout remain unverified in
[ctcuen01.typ](../reports/ctcuen01.typ).
[ctcuen02.rs](../src/contabilidad/ctcuen02.rs) emits the manual's §8.5.2
annual movement for one two- or three-digit account. It groups journal rows
with the selected account prefix, carries subjournals 00 and 92 as opening
balances, and writes monthly debit, credit, net, and current balance fields.
The CLI's explicit year and prefix grouping are native choices; opening
behavior and printed layout remain unverified in
[ctcuen02.typ](../reports/ctcuen02.typ).
[ctcuen04.rs](../src/contabilidad/ctcuen04.rs) emits monthly account rows
with an opening balance, debit, credit, net movement, and carried current
balance. Subjournal 00 is treated as opening; period selection uses the journal
date. Opening recognition, status filtering, signs, and exact presentation
remain partial in [ctcuen04.typ](../reports/ctcuen04.typ).
[ctgraf01.rs](../src/contabilidad/ctgraf01.rs) builds the manual's financial
graph workpaper from selected accounts or primary format rubrics. It accepts the
recovered chart-type choices and validates the selected closing month. It emits
cumulative signed Balance General values or signed period movements for P&L
function/nature. The Typst workpaper renders static line, bar, area, step, XY,
combination, and per-period pie views. The 2D bar view draws positive and
negative values from a zero baseline and includes a period/value table. Line
views overlay selected series on a shared period/value grid with a zero
baseline and labels for up to twelve periods and five amount levels. The 2D
combination view groups bars by period and overlays one line per series. Area,
step, and XY views include a period/value table; XY plots period against
amount. Pie slices use absolute amounts and retain signed values in the
legend. The 3D views use static oblique projections. Interactive simulation,
account-sign formulas, opening rules, and legacy presentation remain
unimplemented or unverified in [ctgraf01.typ](../reports/ctgraf01.typ).
Its account format map excludes deleted chart rows.
[ctdocu_saldos.rs](../src/contabilidad/ctdocu_saldos.rs) reads either the native
`balances.csv` snapshot from consolidation or exported `CTANAR` rows. It joins
each row to account and annex identities. The native snapshot carries its
month; CTANAR exports do not. When a row has `balance_level` or `AAVNIVEL`, the
reader checks it against the current account chart.
[ctdocu01.rs](../src/contabilidad/ctdocu01.rs) validates finalized vouchers
through an inclusive voucher-date cutoff, then emits a CSV snapshot grouped by
account, annex, and document. It preserves MN and US debit and credit amounts
separately. Its raw debit-minus-credit balances are a native choice; the legacy
accumulator formulas and the mapping to its generated tables remain
unverified.
[ctdocu09.rs](../src/contabilidad/ctdocu09.rs) renders a selected-currency
account-annex balance report. [ctdocu10.rs](../src/contabilidad/ctdocu10.rs)
renders both MN and USD balances. Both filter balance levels 2 or 3 and
account ranges, support per-account pagination and an optional UTC print
timestamp, and read the supplied native consolidation snapshot or CTANAR
export. Their [Typst
reports](../reports/ctdocu09.typ) and [CTDOCU10
report](../reports/ctdocu10.typ) mark legacy calculation and layout parity
partial.
[ctvenc02.rs](../src/contabilidad/documentos_pendientes/ctvenc02.rs) reads
finalized level-3 balances for Table 94 receivable accounts and supports overdue,
upcoming, or combined due-date scopes with separate day bands. Annual mode
groups by due-date month and overdue/upcoming status, following the recovered
twelve-period report path; its year anchor remains unverified.
[ctvenc02.typ](../reports/ctvenc02.typ) renders the CSV with a visible
partial-parity notice; its cutoff date and annual year anchor remain native
choices.
[estado-cuenta-documento.typ](../reports/estado-cuenta-documento.typ) renders
document movement details with optional annex columns and per-document totals.
[ctanac01.rs](../src/contabilidad/ctanac01.rs) maps the SQL menu's CTANAC01
module name to the same §8.4.6 document statement and CSV/Typst report. It
preserves the legacy module entry point without duplicating the report logic.
[ctanac03.rs](../src/contabilidad/ctanac03.rs) emits the §8.4.4
single-currency and §8.4.5 bimonetary account statements by annex and account.
It selects finalized journal detail, omits `_deleted=true` rows, and preserves
the requested native currency. The [Typst report](../reports/ctanac03.typ)
renders either currency mode; the date basis and legacy calculations remain
unverified.
[ctdocu05.rs](../src/contabilidad/ctdocu05.rs) routes the SQL menu's
`CTDOCU05` name to the §8.4.4 single-currency report without duplicating its
accounting logic.
[ctanac02.rs](../src/contabilidad/ctanac02.rs) builds the §8.4.7 statement for
one annex, a Table 04 cost title, cost-center and account ranges, and voucher
dates. It reads finalized journal rows, omits `_deleted=true` rows, selects
principal or movement glosa, prints signed MN and US amounts separately, and
totals by account and center. Matching uses date, subjournal, and voucher, but
one subjournal/voucher pair can have only one date within an accounting year.
The title-to-center-code rule, native amount mapping, subtotal behavior, and
printed layout remain unverified against a populated legacy result.
[ctanac02.typ](../reports/ctanac02.typ) renders the statement with its filters,
totals, and partial-parity notice.
[ctanac04.rs](../src/contabilidad/ctanac04.rs) reads current balances from the
native consolidation snapshot or exported CTANAR rows and pivots selected
annexes into account columns for MN, US, or both currencies. The accumulator
cut and legacy report layout remain unverified in
[ctanac04.typ](../reports/ctanac04.typ).
[ctanac05.rs](../src/contabilidad/ctanac05.rs) selects the chart's fixed debit
and credit destinations for an annex type, then filters finalized movements
through the shared annex statement reader. It adds signed running MN and US
balances by account and annex; [ctanac05.typ](../reports/ctanac05.typ) renders
the report.
[ctanac06.rs](../src/contabilidad/ctanac06.rs) builds the §8.4.14 general
annex-account statement. It filters finalized, hash-verified journal rows by
regular annex code and voucher-date ranges and omits `_deleted=true` rows. It
selects principal or movement glosa. Account annex type comes from the chart.
The workpaper groups by annex type, annex, and account; its MN and US running
balances start at zero within the selected range. The manual does not specify
opening balances, balance formulas, or printed layout. The
[Typst report](../reports/ctanac06.typ) marks those parts partial.
The CTANAC02/03/06 account maps exclude deleted chart rows.
[ctanre01.rs](../src/contabilidad/ctanre01.rs) builds the §8.4.11
statement by reference annex. It filters finalized, hash-verified rows by the
chart's reference-annex type and the selected annex, voucher-date, and account
ranges, omitting `_deleted=true` rows, then writes separate MN and US movements
and running balances. The [Typst report](../reports/ctanre01.typ) renders the
CSV and marks parity
partial.
[ctanre02.rs](../src/contabilidad/ctanre02.rs) builds the §8.4.12 annual
reference-annex, cost-center, and account workpaper. It filters by configured
reference-annex type, annex range, cost-center range, account range, date range,
and one currency, omitting `_deleted=true` rows from report totals. Annual mode
uses the selected date range and adds monthly
totals; accumulated mode starts on January 1 of the ending year. These mode
semantics are native interpretations: the manual specifies a month and annual
or accumulated output, while the recovered form exposes date and account
bounds. Detail rows retain both the reference annex used for grouping and the
regular annex written in the legacy workpaper. The report starts running
balances at zero and marks parity partial.
[ctanre03.rs](../src/contabilidad/ctanre03.rs) builds the manual's §8.4.16 wide
reference-annex statement. It filters by configured reference-annex type,
annex, voucher date, and account; selects principal or movement glosa; and
prints MN and US debit/credit columns without a net balance, omitting
`_deleted=true` rows. It groups by reference annex and account and includes
finalized, hash-verified vouchers.
Subtotals and row ordering are native choices. The
[Typst report](../reports/ctanre03.typ) marks parity partial until its totals
and printed layout can be compared with populated legacy output. The CTANRE01,
CTANRE02, and CTANRE03 account maps exclude deleted chart rows.
[conciliacion.typ](../reports/conciliacion.typ) renders a bank reconciliation
comparison CSV. All report templates use Typst to produce PDFs.

[ctcpl557.rs](../src/contabilidad/ctcpl557.rs) reads the latest processed month,
the journal, account chart, subjournals, and optional voucher descriptions. It
selects MN or US movements and emits a CSV workpaper for selected Diario,
Diario Simplificado, and Mayor formats, plus the 5.3/5.4 chart-file choices.
[ctcpl557.typ](../reports/ctcpl557.typ) renders that workpaper. The CSV is not
an official SUNAT PLE file; electronic field mapping and legacy parity remain
unverified. The account map excludes deleted chart rows.
[ctcpl510.rs](../src/contabilidad/ctcpl510.rs) maintains PLE 5.0 sales
omissions and corrections in CSV. It derives the rectified period, calculates
the total, and keeps status 8/9, voucher sequence, currency, and reference
fields for the separate 14.1 text generator. An optional customer identity
number supports additions without a matching monthly archive row; prior CSV
files remain readable. Exact legacy validation remains open.
[ctplec01.rs](../src/contabilidad/ctplec01.rs) and
[ctple501.rs](../src/contabilidad/ctple501.rs) expose that same canonical
sales-additional store under the recovered SQL menu names for PLE 4.0 and 5.2.
They do not claim version-specific SQL field parity.
[ctcpl530.rs](../src/contabilidad/ctcpl530.rs) maintains purchase PLE
corrections with CSV CRUD operations. It derives the rectified period from the
document date, accepts the reporting month explicitly, limits records to state
9, calculates a total from the stored purchase components, and carries the
customs-office code for a DUA/DSI reference into CTCPL533. It reads the previous
42-column CSV schema and writes the current schema with the added field.
Legacy rate selection and amount formula remain open.
[ctplec03.rs](../src/contabilidad/ctplec03.rs) and
[ctple503.rs](../src/contabilidad/ctple503.rs) expose that purchase-additional
store under the recovered SQL menu names for PLE 4.0 and 5.2. SQL persistence
and exact version-specific field parity remain unverified.
[ctcpl533.rs](../src/contabilidad/ctcpl533.rs)
emits a partial PLE 8.1 text file and same-field CSV review from the CTREGC22
archive plus CTCPL530 corrections. Archive rows require explicit PLE base
classification and state metadata. Optional journal and chart inputs derive a
blank goods/services type when all matching configured posting accounts yield
one unique value; explicit metadata takes precedence, and missing or conflicting
values fail. CONCAR's handling of mixed account classifications remains
unverified. DUA/DSI rows require an issue year in the metadata and a
customs-office series in the archive document number. Credit and debit note
rows require reference document fields in the metadata. Unsupported categories
fail before output. The Typst review is available, while exact CONCAR parity
remains open.
[ctlib581.rs](../src/contabilidad/ctlib581.rs) exposes that partial PLE 8.1
generator under the recovered SQL menu identifier. It shares its CSV inputs,
optional journal/account lookup, and output limits.
[ctplec33.rs](../src/contabilidad/ctplec33.rs) exposes the older PLE 4.0
purchase register under its recovered SQL menu name. It converts the shared
42-field records to the 41-field 2015 schema by combining ICBPER with other
taxes, then shifts later fields to their 2015 positions, with the payment-method
indicator at field 40. The 2015 field contract is documented in [SUNAT
Resolution 361-2015, Annex 2, section 8.1](https://www.sunat.gob.pe/legislacion/superin/2015/anexo2-361-2015.pdf).
SQL loading, legacy selection, and printed parity remain unverified.
[ctlibr82.rs](../src/contabilidad/ctlibr82.rs) pre-fills PLE 8.2 identity,
classification, period, and state fields from CTGND rows and optional CTLIBC82
corrections for the selected reporting month. It retains source keys in the
input and review CSV, maps CTGND `ND_APLIMP` to the PLE income-tax rule
indicator as the recovered handler does, validates the 36 PLE fields, and emits
SUNAT TXT. CUO, entry number, amount formulas, and the remaining legacy field
mapping are not recovered.
[ctrgnd03.rs](../src/contabilidad/ctrgnd03.rs) exposes the validated PLE 8.2
text writer under the recovered CTRGND03 menu name. It accepts a completed PLE
CSV and writes the text and partial-review outputs. The extracted CTRGND03
form's correlativo, currency control, spreadsheet output, and extended-company
option are not implemented because the handler was not recovered.
[ctlibc82.rs](../src/contabilidad/ctlibc82.rs) maintains PLE 8.2 additional
correction records in the recovered 73-field CTGND schema. It selects records
by reporting month and keys each original operation by period, voucher,
document type, and number. Corrections require state 9 and an earlier source
period. Its month reader supplies validated rows to the CTLIBR82 prefill.
[ctrgnd01.rs](../src/contabilidad/ctrgnd01.rs) stores the recovered 73-field
CTGND record as CSV. Its registration command links one entry row to the
generic voucher template by subjournal, number, and date, validates the
configured non-domiciled document, subjournal, and reference currency, and
checks the CTCOND01 account roles tagged in the voucher input. It accepts the
general `code,name` subjournal catalog separately from CTCOND01's one-column
`subjournal` catalog; the shared voucher registrar and purchase-parameter
validator consume different schemas. It removes the entry-only
`ctgnd_account_role` field before passing posting lines to `comprobantes`, so
the journal keeps its existing schema. It also checks that
the selected provider annex has matching identity-number and nationality
fields and requires `tax_residency_status=non_domiciled`. Annex import does not
map legacy residence fields to this status. The command stages the journal,
status, and CTGND outputs before publishing new files. The voucher template
supplies posting lines and amounts. The manual and recovered source do not
establish enough tax arithmetic to calculate them here. An untagged account
outside the CTCOND01 role catalogs cannot be identified as a purchase line.
Current-month record edits and automatic PLE 8.2 field mapping remain open.
`eliminar-comprobante` uses the shared voucher deletion validator to remove a
voucher and every CTGND row with the same subjournal and voucher number. It
writes new journal, status, and CTGND files together and leaves the inputs
unchanged. `documentos-igv` extracts active Table 06 documents whose
description characters 59–60 are `46` from normalized general-table CSV or raw
CTG exports; registration and validation check a populated `ND_DCBPIGV` against
that list.
[ctrgnd02.rs](../src/contabilidad/ctrgnd02.rs) returns shared journal detail
rows only when CTGND contains a matching subjournal and voucher number. Its
direct CLI test verifies exact voucher selection, missing-link rejection, and
source preservation. Recovered browse interaction, grid fields and order, and
legacy layout remain unverified.
[ctcpl534.rs](../src/contabilidad/ctcpl534.rs) shares the CTCPL533 archive,
voucher, and metadata readers for PLE 8.1 and 8.3 output. CTREGC27 now stores
ICBPER and other-tax amounts separately so the 8.3 fields do not infer their
split. Format 8.3 rejects older purchase rows with nonzero combined tax amounts.
It maps DUA/DSI customs-office codes and document numbers without requiring an
issue year because the format has no issue-year field. Unsupported document
categories and RER sequence mapping remain partial.
[ctlib582.rs](../src/contabilidad/ctlib582.rs) exposes the fixed 8.3 purchase
export under its recovered SQL menu name. The route requires an explicit tax
regime because its legacy default is not established.
[ctcpl535.rs](../src/contabilidad/ctcpl535.rs) combines monthly CTREGC22 rows
with CTCPL530 additions in a sortable CSV and Typst report. It keeps archive
and addition counts and totals separate. Additions retain their own amount and
reference fields; a missing linked voucher date is marked when the report uses
document date for sorting. The manual lists four sort choices and the recovered
interface exposes six; addition sort keys and printed layout remain partial.
[ctregv11.rs](../src/contabilidad/ctregv11.rs) generates a monthly 57-field
sales archive from CTMOVI12 journal metadata. It supports debit-side taxable,
`EXONERADA`, and `INAFECTA` sales, external-sale subjournals, and the recovered
debit/credit document sides. The archive combines `EXONERADA` and `INAFECTA` in
`VT_*INAF`; these values and exports map to `VT_*AFEC`, `VT_*INAF`, and
`VT_*EXPO`. It copies persisted ICBPER amounts to the journal currency's
`VT_MNICBPER` or `VT_USICBPER` field and validates them against the stored
total. Converted vouchers also map the persisted MN/US journal rows using
sales-settings accounts and copy the stored rate to `VT_TIPCAM`. It requires a
status CSV and includes only finalized vouchers. Hash validation uses every
raw voucher row; currency balance checks and archive generation omit
`_deleted=true` rows. Normal recalculation adds up to S/10 of unclassified base
when an inaffected sales line exists; adjusted recalculation supports a capped
inafecto-cent amount. Recalculated IGV, populated legacy comparisons, and exact
output parity remain open.
[ctregv12.rs](../src/contabilidad/ctregv12.rs) consults, searches, and modifies
this CSV archive. The recovered `VT_*` field declarations and document key are
type, series, and number; edit parity remains unverified.
[ctregv14.rs](../src/contabilidad/ctregv14.rs) maps the recovered consultation
and modification modes to the CTREGV12 archive functions under the legacy
module name.
[ctregv13.rs](../src/contabilidad/ctregv13.rs) prepares the 14.1 sales-register
workpaper from that monthly CSV and supports the recovered five sort keys,
document-date totals, subjournal summary, and selected currency.
[ctregv13.typ](../reports/ctregv13.typ) presents the selected raw currency
fields. Register generation, exact amount mapping, grouping, and printed parity
remain open.
[ctregv21.rs](../src/contabilidad/ctregv21.rs) exposes the §7.6.6.3 export
sales register by reusing CTREGV13's monthly archive, currency, five sort keys,
date totals, and extended-company handling. It leaves the unlisted subjournal
summary disabled and preserves the stored export amount field. The manual does
not describe CTREGV21-specific row selection or columns, so those and printed
parity remain unverified. [ctregv21.typ](../reports/ctregv21.typ) presents the
partial workpaper.
[ctregv15.rs](../src/contabilidad/ctregv15.rs) reuses the recovered monthly
archive, currency filter, and five sort keys for the §7.6.6.4 small-format
report. Its CSV and [Typst template](../reports/ctregv15.typ) include the
manual's optional voucher number, emission timestamp, and subjournal summary.
The smaller column set is a Contable choice because the recovered output layout
has not been compared with a populated legacy report.
[ctregv16.rs](../src/contabilidad/ctregv16.rs) exposes the §7.6.6.5 sales
register with IGV assumed by the State. It reuses CTREGV13's month, currency,
five sort keys, and optional document-date totals. It includes a fixed
subjournal summary, as described by an [earlier IGV-rate update note](https://ru.scribd.com/doc/251066128/Manual-IGV).
The monthly archive's stored IGV and recalculated IGV are available, but the
manual does not define how this report selects or calculates the IGV-assumed
amount or which columns it prints. The
[Typst template](../reports/ctregv16.typ) presents the shared workpaper and marks
that behavior partial.
[ctregv17.rs](../src/contabilidad/ctregv17.rs) exposes the §7.6.6.6 export
sales register. It reuses CTREGV13's month, currency, five sort keys, optional
document-date totals, and extended-company handling, with a fixed subjournal
summary described by an [earlier IGV-rate update note](https://ru.scribd.com/doc/251066128/Manual-IGV).
The manual identifies it as SUNAT's export register specification in effect
through June 2010, but does not define row selection or columns. The workpaper
preserves stored export amounts without inferring the legacy filter. Its
CSV/Typst output does not reproduce the legacy print, screen, text, or
spreadsheet options; [ctregv17.typ](../reports/ctregv17.typ) marks those gaps
partial.
[ctregv18.rs](../src/contabilidad/ctregv18.rs) emits the §7.6.6.8 bimonetary
sales report from the same monthly archive. It keeps stored MN and US amounts
separate, groups optional totals by document date, and leaves a currency total
blank when any row lacks that currency. Its CSV and
[Typst template](../reports/ctregv18.typ) implement the six manual sort keys,
including document type; equal document types retain archive order because the
manual gives no tie-break. Exact printed layout remains unverified.
[ctregv19.rs](../src/contabilidad/ctregv19.rs) exposes the recovered CTREGV19
Libro de Ventas IVA menu entry. It reuses CTREGV13's monthly archive, currency,
five sort keys, and optional document-date totals, and adds the form's optional
UTC timestamp. Order 5 includes subjournal totals from the recovered handler.
Manual §12.14 says this report group is not for use in Peru and does not
document CTREGV19's source columns or layout; its matching behavior remains
partial.
[ctregv20.rs](../src/contabilidad/ctregv20.rs) projects CTREGV13's monthly
sales workpaper into a compact §7.6.6.7 export-register view, with the five
sort keys and optional document-date totals. The Typst report includes the
subjournal column only for order 5, as the recovered handler does. It preserves
stored export and document totals, but keeps all source rows because the manual
does not define CTREGV20's export filter or exact columns. The CSV and
[Typst template](../reports/ctregv20.typ) mark this layout and selection as
partial; legacy print, screen, text, and spreadsheet outputs are not reproduced.
[ctregv33.rs](../src/contabilidad/ctregv33.rs) exposes the standard sales and
income register through its legacy module name and reuses the CTREGV13 archive,
sort, and total logic. [ctregv33.typ](../reports/ctregv33.typ) presents that
variant. The recovered form shares CTREGV13 handlers but changes its caption
and output-layout branch; exact printed parity remains unverified.
[ctpd3550.rs](../src/contabilidad/ctpd3550.rs) consumes twelve CTREGV12 monthly
archives for the §11.4 annual-sales workpaper. It groups stored total and
taxable-base values by document type, series, and document month, lists months
without included vouchers, and preserves the source month on each detail row.
The recovered CTPD3551/CTPD3550 handlers expose the source fields and summary
key, but not the complete accumulation formula or `3550<RUC>.TXT` layout.
The [Typst report](../reports/ctpd3550.typ) therefore marks this CSV/PDF as
partial and does not claim PDT import compatibility.
[ctlist13.rs](../src/contabilidad/ctlist13.rs) compares a selected month range
from ordered CTREGV12 archives by the recorded currency total. The `ctlist13`
command exposes the recovered module name; `ventas-por-cliente` remains an alias.
The report groups by annex type and code, then uses RUC, lowercased name, or the
document key when those fields are missing. Its dynamic-month CSV and
[Typst template](../reports/ctlist13.typ) are native workpapers; customer
grouping, totals selection, and legacy layout remain unverified.
[ctplec22.rs](../src/contabilidad/ctplec22.rs) combines the selected monthly
sales archive with CTCPL510 records for the declaration month. It preserves
source rows, recovered document sort keys, combined date/subjournal/grand totals,
and writes a CSV workpaper. Amount fields unavailable in either source stay
blank in combined totals. [ctplec22.typ](../reports/ctplec22.typ) renders a
readable review. Addition rows carry customer identity numbers when present in
the CTCPL510 input. Exact option labels, tax-field mapping, and printed parity
remain unverified.
[ctcpl514.rs](../src/contabilidad/ctcpl514.rs) maps supported CTREGV11 monthly
sales rows and CTCPL510 state-8/9 additions to the 35-field PLE 14.1 schema. It
joins CUO and entry numbers from the shared voucher map; additions use their
explicit customer identity number or fall back to an exact CTREGV11 sequence
and document match. It maps taxable, export, and unaffected bases plus a
taxable-base discount bounded by the taxable amount, and checks the stored
total against those bases and mapped taxes. Base archive rows retain `PEN`/`USD`,
use rate `1.000` for MN and the stored rate for US. CTCPL510 additions retain their
currency, with MN rates set to `1.000` and USD rates normalized from the stored
value. It emits the official text file and a CSV review copy. Base archive rows
support invoice type 01 and sales-receipt type 03 in MN or US when a DNI or RUC
and customer name are present. Type 07 credit notes require a reference to type
01, 03, or 12 and are limited to negative taxable-base and IGV adjustments.
Type 08 debit notes require the same reference types and map positive supported
bases and taxes through the invoice fields. Other base document types and exact
legacy field mapping remain partial.
The same module's `ctcpl514-simplificado` path projects supported rows to the
26-field PLE 14.2 schema and rejects amounts that have no corresponding field.
It supports MN/US values for taxable base, IGV, ICBPER, other taxes, and total;
export sales, discounts, exempt or unaffected sales, ISC, rice taxes, and
annulment detection and the payment-method indicator remain unsupported or
unmapped. Both commands accept `GENERAL` or `RER`; the [sales-book
workflow](workflows.md#generate-ple-141-and-142-sales-files) documents the RER
field mapping and its remaining parity gaps. Base archive rows are written
with state 1, so users must confirm that their source contains no annulled
documents before using the PLE file.
[ctple514.rs](../src/contabilidad/ctple514.rs) and
[ctple515.rs](../src/contabilidad/ctple515.rs) expose the SQL menu identifiers
for the full and simplified exporters through this implementation.
[ctplec11.rs](../src/contabilidad/ctplec11.rs) exposes the older SQL menu's
PLE 4.0 14.1 export. It converts the 35-field sales rows to the 34-field 2015
schema by combining ICBPER and other taxes in field 23. SQL loading, selection,
and legacy output parity remain unverified.
[ctple.rs](../src/contabilidad/ctple.rs) writes official pipe-delimited
Diario 5.1, Diario Simplificado 5.2, and Libro Mayor 6.1 records.
[ctple51.rs](../src/contabilidad/ctple51.rs),
[ctple52.rs](../src/contabilidad/ctple52.rs), and
[ctple61.rs](../src/contabilidad/ctple61.rs) expose the format-specific routes.
The shared writer checks finalized voucher hashes and balances and requires a
separate voucher map for CUO, entry-number, and cross-book references. It
aggregates repeated account lines within each 5.1/5.2 voucher and nets the
debit and credit sides; 6.1 preserves journal detail rows and supports the
manual's optional order-account selection. The voucher map may provide the
optional SUNAT structured CUO value for field 20 in 5.1/5.2; it accepts a CAR
or other structured reference without deriving it. The historical 2014 record
shape remains the default when that column is absent. Other current-schema
fields, legacy identifier mapping, prior-period 6.1 states, and exact output
parity remain open.

[ctlibr61.rs](../src/contabilidad/ctlibr61.rs) emits cumulative monthly ledger
movements through the latest processed month for a currency and inclusive
account range. It applies the glosa choice, running balances, and account
totals. [ctlibr61.typ](../reports/ctlibr61.typ) renders the CSV with company
name and print-date inputs. The official 6.1 PLE route is
[ctple61.rs](../src/contabilidad/ctple61.rs); legacy movement ordering and
printed parity remain unverified.

[ctlibr11.rs](../src/contabilidad/ctlibr11.rs) validates the selected
consolidated month, accumulates prior class-10 journal lines as each account's
opening balance, and emits current-month movements, running balances, and
account totals. It reads either `currency,amount` or `mn_amount,us_amount`
journal columns for the selected currency. It omits `_deleted=true` rows from
opening balances, movements, and its optional contra-account summary. That
summary groups non-class-10 lines from vouchers with selected cash movements.
[ctlibr11.typ](../reports/ctlibr11.typ) renders the partial workpaper.
[ctple11.rs](../src/contabilidad/ctple11.rs) converts its movements to the 19
required Format 1.1 fields. A row-numbered
CSV mapping supplies the CUO, entry number, cash account code, source currency,
document values, and statutory structured reference. The exporter validates
Table 04 currency and Table 10 document codes, writes current-period status
`1`, and omits optional free-use fields.

[ctlibr12.rs](../src/contabilidad/ctlibr12.rs) selects one bank account from
the bank-account catalog and reuses CTLIBR11's consolidated-month balances for
its linked class-10 ledger account. It adds the bank header, payment method,
bank reference, related accounts, and available counterparty identity from
the journal and annex catalog. It rejects bank-account records that share a
ledger account and currency because journal rows cannot distinguish them. It
omits `_deleted=true` rows from movement enrichment.
[ctlibr12.typ](../reports/ctlibr12.typ) renders the partial current-account
workpaper. [ctple12.rs](../src/contabilidad/ctple12.rs) converts its movements
to the 15 required Format 1.2 fields. A row-numbered CSV mapping supplies each
CUO, entry number, bank transaction number, and optional identity data. The
exporter validates financial-entity, payment-method, and identity document
codes against active Table 03, Table 01, and Table 02 rows.

[ctregb01.rs](../src/contabilidad/ctregb01.rs) implements the nonofficial
monthly Libro Caja query for one class-10 account and native currency. It
validates voucher hashes and balances through the selected month without
requiring consolidation, then emits the opening balance and selected-month
movements. Its three glosa choices select the voucher description, line memo,
or both; the recovered legacy fields and their native CSV mapping remain
unverified. [ctregb01.typ](../reports/ctregb01.typ) renders the partial report
and labels the system date as UTC.

[ctregb02.rs](../src/contabilidad/ctregb02.rs) implements the nonofficial
monthly Libro Bancos por Cuenta-Anexo report. It selects an inclusive account
range, groups by account and regular annex, and emits selected-month movements
with balances carried from earlier journal rows. It reads canonical native
currency journal rows and does not convert between currencies.
Document references and annex names are included when their CSV columns and
catalog are supplied. Voucher hashes and currency balances are checked through
the selected month without requiring consolidation. The recovered report
fields support the column selection; legacy balance formulas, account ordering,
and exact print layout remain unverified. [ctregb02.typ](../reports/ctregb02.typ)
renders the partial workpaper and labels an optional system date as UTC.

[ctregb03.rs](../src/contabilidad/ctregb03.rs) implements the legacy Libro Caja
General report with an inclusive account range, selected month, MN/US/both
currency output, three glosa choices, optional contra-account summary, and
optional date and extended company name. It reads canonical journal CSV rows,
validates finalized vouchers through the selected month, and emits account
balances and selected-month movements. The manual identifies this format as
current only through June 2010. The legacy balance calculation, contra-account
pairing, and printed layout remain unverified.

[ctregb04.rs](../src/contabilidad/ctregb04.rs) implements the Libro Bancos
con Voucher Referencial report with an inclusive account range, selected month,
MN/US/both currency output, three glosa choices, line spacing, and optional
system date. It carries earlier journal rows into opening balances and emits
selected-month movements. Optional reference-voucher and exchange-rate journal
columns are preserved when supplied; their mapping to legacy data remains
unverified. CTREGB01/02/03/04 use active chart rows for account labels and
settings; `_deleted=true` tombstones do not enter their account maps.

[cthonp01.rs](../src/contabilidad/cthonp01.rs) exposes the CTHONP01
settings route through [honorarios.rs](../src/contabilidad/honorarios.rs) and
pension tariff commands through
[honorarios_pensiones.rs](../src/contabilidad/honorarios_pensiones.rs). Receipts
may pass through the shared voucher conversion path to produce paired MN/US
amounts and conversion metadata. Both voucher generators build the manual's
default detail and header glosas from the H-annex name and `RH` receipt
reference when their corresponding fields are empty. They pass the header
glosa through the shared `voucher_description` metadata field for storage in
voucher state.
[honorarios_pensiones.rs](../src/contabilidad/honorarios_pensiones.rs) imports
active `CSISPEN` rates from exported CSV, maps the system, institution, and four
rate fields, and maintains the native rate table by system and institution.
It accepts four decimal places in rates, then uses the selected H annex profile
and rate data to calculate income-tax and AFP/ONP deductions, supports M/V/F/C
exchange conversion, and emits balanced voucher lines. The importer leaves the
source export untouched for legacy description, effective-date, and editability
fields whose runtime meaning remains unknown. [anexos.rs](../src/contabilidad/anexos.rs)
imports provider birth dates from CAO and affiliation, commission, and CUSPP
from the companion pension table. The standard registrar performs period,
balance, and catalog validation.
[ctmovi10.rs](../src/contabilidad/ctmovi10.rs) and
[ctmovi57.rs](../src/contabilidad/ctmovi57.rs) expose those shared generators
under the legacy module names from the menu; they keep the accounting rules in
their single owning implementations.
[ctmovi17.rs](../src/contabilidad/ctmovi17.rs) maps the SQL menu's honorarios
module name to the CTMOVI57 generator. The recovered SQL form has overlapping
receipt fields and the contribution-calculation control; its posting handler
is not recovered.
[cthono01.rs](../src/contabilidad/cthono01.rs) reads Table 54, active chart
accounts, provider annexes, and the native journal. It selects configured
subjournals for one month, maps CTP/CTR/CTS account roles to the 28-field
`HO_*` CSV archive, and carries provider identity from the annex catalog.
`HO_USIMPO` and `HO_MNIMPO` accumulate all selected CTP/CTR/CTS amounts. The
fourth-category and solidarity fields take their last matching row. A voucher
produces one archive row; multiple CTP rows can complete blank metadata but
must agree on nonempty document, currency, exchange-rate, and provider fields.
It uses stored MN/US amounts when the journal supplies both; otherwise it
places the native amount in its currency field. Series splitting, net and other
amounts, percentage mapping, row order, and exact archive parity remain
unverified. Its CTUTIL50 adapter applies `honorarios_54` account rows by Table
54 code, checks the existing source value and CTUTIL22 equivalence, and
revalidates the complete Table 54 against source and target charts.
[cthono02.rs](../src/contabilidad/cthono02.rs) lists and looks up archive rows
using the recovered document key and lets the user edit fields exposed by the
CTHONO03 form. It preserves voucher metadata, the unselected currency, and
unmodeled columns. Legacy validation and exact archive parity remain
unverified.
[cthono03.rs](../src/contabilidad/cthono03.rs) exposes that form's consultation
and modification modes under their legacy module name, using the shared
28-field archive implementation.
[ctrhon01.rs](../src/contabilidad/ctrhon01.rs) exposes the supplemental
CTRHON01 query over the generated honorarios archive. It applies the recovered
all-period, current-local-month, or `YYYY/MM` filter and exact annex-code
filter, ignores deleted archive rows, and exports the original 28 fields to
CSV for a Typst receipt report. The source archive does not include the linked
voucher status, origin, glosa, or the receipt's pension-profile detail; those
fields and the Excel report layout remain unported or unverified.
[honorarios_plame.rs](../src/contabilidad/honorarios_plame.rs) validates
monthly provider and receipt rows, supports CSV listing, lookup, add, modify,
and delete operations, then writes the PLAME `.ps4` and `.4ta` files. Provider
edits update each receipt row for that provider. It does not derive paid or
credited receipts from the journal or `PLANILLA.DBF`, calculate deductions, or
convert currencies.
[cthono04.rs](../src/contabilidad/cthono04.rs) exposes the recovered PLAME
generation workflow under the legacy module name and delegates file generation
to the shared `honorarios_plame` implementation. Its candidate report matches
the all-period honorarios archive to finalized journal rows by exact primary
document references, or by a unique second-document reference when the primary
reference does not match, and lists payable balances that reach zero in the
selected month. The matching posting may be a non-payment adjustment, so users
review the settlement voucher before preparing the PLAME input.
[ctcuafp01.rs](../src/contabilidad/ctcuafp01.rs) maintains independent-worker
AFP Net contributions by month and employee code. It emits the 137-byte
Windows-1252 text layout shown in the supplied 2015 manual, with a fixed `I`
worker marker and AFP code. It does not calculate contributions from
honorarios vouchers; legacy importer acceptance remains unverified. The
`ctcuafp01.typ` report renders the selected-period CSV for review and marks its
legacy workbook layout parity unverified.
[ctcuafp1.rs](../src/contabilidad/ctcuafp1.rs) exposes the SQL menu's legacy
module name and routes to the same CSV maintenance and text-export workflow.
[ctcuar06.rs](../src/contabilidad/ctcuar06.rs) imports the file's R2 and R6
rows into general-table CSV, decoding Windows-1252 text and preserving the date
field. It replaces active R2/R6 rows; the relation between those tables and
PLAME calculation inputs remains unverified. PLAME text import acceptance and
encoding, historical rounding, USD insurance-cap conversion, remaining header
metadata, and full legacy parity remain open.

The `ctpres30` route in [cli.rs](../src/cli.rs) passes CSV maintenance
operations to [ctpres30.rs](../src/contabilidad/ctpres30.rs), which owns the
§9.1 monthly budget rows keyed by period, currency, basis, center, statement
format, and account. Income rows may omit the format to represent one account
amount across its assigned P&L formats. It checks account eligibility against
active chart rows and the center catalog. CSV import supports overwrite and
add-new-only modes. The CLI can validate each output against Table 93 `MONPRE`
when the raw general-table CSV is supplied.
The new period representation and six-character `PR_MES2` mapping remain
unverified. [ctpres31.rs](../src/contabilidad/ctpres31.rs) registers the SQL
menu's legacy command name; its route uses the shared CTPRES30 budget API. The
CLI replaces its Excel import with the shared CSV import policies.
[ctpres11.rs](../src/contabilidad/ctpres11.rs) exposes the legacy
§9.2 single-currency maintenance name over the same CTPRES30 budget file. It
maps `XXXXXX` to a format-neutral income row and named centers to cost-center
rows; CTPRES30 owns storage and validation so there is one budget implementation.
Its use of `YYYY-MM` remains a native representation of the unrecovered legacy
`PR_MES2` field. [ctpres13.rs](../src/contabilidad/ctpres13.rs) reads those rows for
the §9.3 budget report, groups them by account or center/account, applies the
selected daily sale rate through the shared conversion routine, and emits a
CSV workpaper for [ctpres13.typ](../reports/ctpres13.typ). It also omits
deleted chart rows from account labels. Conversion rounding, period mapping,
account ordering, and legacy report layout remain unverified.
[ctpres12.rs](../src/contabilidad/ctpres12.rs) compares the selected month's
budget and journal execution with the year-to-date accumulation. A cost-center
break selects center budgets; otherwise it selects income-format budgets. It
reads the selected native journal amount from `currency,amount` or
`mn_amount,us_amount` columns. It uses the shared conversion routine for budget
amounts and emits a workpaper for
[ctpres12.typ](../reports/ctpres12.typ). Journal-date selection, normal-side
signs, opening treatment, voucher status selection, and legacy layout remain
unverified. Its account map uses active chart rows.
[ctpres40.rs](../src/contabilidad/ctpres40.rs) implements the recovered
month-by-month execution report over finalized vouchers and cost-center
budgets. It supports imported `PINGEGR` classification, SQL's prefix-7
fallback for unclassified accounts, an inclusive center range or checked
center CSV, and grouping by imported Table 12 or 72 account rubric. Its
long-form CSV feeds [ctpres40.typ](../reports/ctpres40.typ). It matches journal
and status rows by date, subjournal, and voucher so reused voucher numbers in
another year remain separate. SQL's simultaneous MN/US line amounts,
exchange-day mapping, annual scoping, and printed layout remain unverified.
[ctpres17.rs](../src/contabilidad/ctpres17.rs) shares that selection and
aggregation for §9.5, then reports execution minus budget as the signed
remaining balance. Its [Typst report](../reports/ctpres17.typ) marks parity
partial because the manual does not specify the percentage formula or exact
display signs.

[ctpres15.rs](../src/contabilidad/ctpres15.rs) joins account-based budgets to
the selected month's profit and loss workpaper by function or nature format.
Format-neutral income rows apply in each selected table assigned to the account.
It supports standard and alternate Tables 11, 13, 21, and 23, optional account
detail, and budget currency conversion. Its
[Typst report](../reports/ctpres15.typ) marks parity partial because account
signs, voucher selection, variance and conversion rules, and legacy layout
remain unverified.
[ctpres16.rs](../src/contabilidad/ctpres16.rs) builds the §9.7 analytical
budget workpaper through an inclusive month limit and account range. It groups
the results as summary, summary/detail, or account detail and emits prior,
current-month, and accumulated execution alongside budget and remaining
balance. Its [Typst report](../reports/ctpres16.typ) marks parity partial
because account signs, voucher selection, budget and conversion rules, and
legacy layout remain unverified. The native workpaper sums all income-budget
statement formats by account because the recovered form has no format
selector; the legacy behavior is unknown. Its account map uses active chart
rows.
[cpproa01.rs](../src/contabilidad/cpproa01.rs) owns the §9.8 project-budget
CSV keyed by project and partida annex types, codes, year, and month. It
preserves both currency amounts and enforces the manual's 0000/00 total against
all monthly allocations. Its [Typst report](../reports/cpproa01.typ) marks
parity partial because General Table 93 setup, report sorting, and the legacy
spreadsheet layout remain unverified. [ctproa05.rs](../src/contabilidad/ctproa05.rs)
reads that budget and finalized journal CSV to report monthly and year-to-date
execution by project partida for a selected month, currency, and cost-center
range. It requires a consolidation preview for the selected month or a
definitive close through that month. It marks the report partial because the
legacy signs, cost-center allocation, and layout are not verified.

[ctdetr01.rs](../src/contabilidad/ctdetr01.rs) migrates the recovered Table 28
detraction-code references in four legacy CSV exports. It rewrites each CSV
export under its original filename into a new directory. The source exports
remain available for review.
Its recovered mapping is limited to the 26 three-digit code pairs; the full
replacement catalog and native purchase-posting behavior remain outside this
utility. [ctdetra01.rs](../src/contabilidad/ctdetra01.rs) exposes the recovered
SQL menu module name for this migration.

[transferencia_configuracion.rs](../src/contabilidad/transferencia_configuracion.rs)
packages and loads the native chart, annexes, exchange rates, and general-table
CSV files between installations. Its manifest records each file's byte length
and SHA-256 digest; verification checks both before loading a package into a
new dataset directory. [ctmant02.rs](../src/contabilidad/ctmant02.rs) exposes
the recovered CTMANT02 command name and routes its bundle operations to this
shared implementation.

[ctback01.rs](../src/contabilidad/ctback01.rs) creates, verifies, and restores
compressed snapshots of CSV dataset directories. It checks ZIP members against
an embedded byte-length and SHA-256 manifest, rejects symbolic links, unsafe
archive paths, and case-colliding names, and writes restores only to a new
directory. A restore verifies every member before creating its destination and
checks each file again while writing. If a write fails, it removes the partial
destination. `crear-lote` reads company/year dataset selections from CSV and
writes one archive per selected dataset. Legacy DBF group selection and archive
naming remain unported.

[sunat_consulta_cpe.rs](../src/sunat_consulta_cpe.rs) handles the e-CONCAR
invoice viewer's OAuth-backed SUNAT REST query and the older SOAP
`validaCDPcriterios` checker. It reads either environment credentials or a
company-specific CTSEGS CSV selection, obtains a short-lived REST token or
sends a WS-Security username token, and writes SUNAT responses as CSV. Both
paths remain partial until their service behavior and output are compared
with a configured legacy installation. [ctprxm.rs](../src/contabilidad/ctprxm.rs)
creates and lists CTSEGS-shaped settings rows, stores secret environment
variable names rather than values, preserves creation and modification audit
fields, and validates the CONSUT OAuth credentials.
