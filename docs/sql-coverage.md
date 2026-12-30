# SQL distribution coverage

The post-login smoke sweep reached 12 representative SQL workflows. The index
in [`sql-coverage.csv`](sql-coverage.csv) contains 224 unique module IDs. Of the
402 unique IDs in the recovered SQL menu, 204 (50.7%) are indexed and 198 remain
unassessed; 20 other indexed IDs are absent from that menu snapshot.

CTDIAR01 maps to Libro Diario Bimoneda in the recovered SQL menu (row 132).
The Concar CB v2.2 manual shows voucher totals checked (§7.4.1, p.240), and
the recovered handler emits the totals when that checkbox is set
(`decompiled.vb:90086–90099`). The
[`ctdiar01` workpaper](workflows.md) defaults to voucher totals. Its
[CLI regression](../tests/ctdiar01.rs) checks the MN and US debit and credit
columns, range filtering, both totals selections, and the rendered workpaper.
Exact printed ordering, text, layout, and comparison with populated legacy
output remain unverified.

CTBALA02 emits the monthly trial balance at title levels 2, 3, and 4 from
journal CSV. Its comparison test uses reconstructed inputs for the January
2013 two-digit soles report on page 200 of the Concar CB v2.2 manual. The test
matches all 15 rows across six amount columns and the printed totals. The
recovered SQL menu has a generic `frmMENU` entry. SQL selection and exact
legacy pagination remain unverified.

CTBALA03 maps to General in the recovered SQL menu (row 96) and to manual
§7.1.2.1, which emits the cumulative general balance in official, standard, or
alternate formats. The recovered form caption and handler confirm the module
and show Table 10 selected by default (decompiled.vb:58900–58971). The exact
`ctbala03` route emits rubric-grouped balances from the selected month and
supports the recovered format, opening-only, ACM, order-account, print-mode,
and language choices. Its direct CLI regression checks Table 10, Table 20, and
official Table 31 output, opening-only balances, options, and Typst/PDF
rendering (tests/ctbala03.rs). The PDF honors the recovered date and time
switch with [caller-supplied text](workflows.md#emit-the-general-balance-by-rubric).
The Form 3.1 PDF matches eight January 2013 net rubric amounts from page 206
of the CB manual using the original Table 10 catalog and reconstructed
postings. The current-year result in rubric 3110, grand totals, SQL filters,
legacy layout, and exact timestamp format remain unverified.

CTBALA04 maps to General Historico/Ajustado in the recovered SQL menu (row 101)
and to manual §7.1.2.5, which emits historical, adjustment, and adjusted values
by rubric for a selected month. The recovered CONCAR CB `frmCTBALA04` loader
and form resource establish the [report defaults](workflows.md) for the CLI
and PDF. The exact `ctbala04` route groups supplied historical and adjustment
CSV amounts by account type and selected rubric. The recovered CB handler
reports unresolved rubrics (`decompiled.vb:271087–271101,271161–271169`). The
direct regression checks the defaults, overrides, invalid non-ACM adjustments,
and absent rubrics. It matches the ten rubric amounts, four section subtotals,
and both PDF grand totals in the May 2013 Table 10 printout (manual p. 211)
with reconstructed account balances ([tests/ctbala04.rs](../tests/ctbala04.rs)).
CTFACT calculations, SQL selection, subtotals for other formats, other equity
lines, and exact printed layout remain unverified.

CTMOVI25 is indexed as partial. The SQL menu maps it to Asiento de Apertura,
and the recovered form caption and process handler confirm the module. The
exact `ctmovi25` route delegates to the shared opening workflow. Direct CLI
tests verify generated per-currency templates and registration outputs,
including voucher numbering and pending state. The extracted form defaults to
one combined MN/US voucher; `ctmovi25 generar` uses `AMBAS` when the mode is
omitted and no optional catalog paths are supplied. Recovered opening routines
read account balances from CTANAR and document balances from CTANAC, while Rust
derives balances from journal rows. The supplied balance DBFs are empty, so
accumulator selection and amount, detail, currency, numbering, and ordering
parity cannot be compared with populated legacy output. Automatic conversion
and rate selection are not part of this workflow: the recovered form describes
both modes as without conversion, and the direct CLI test includes a configured
US rate while asserting the source MN and US amounts. SQL/DBF persistence and
exact empty-currency behavior remain unverified.

CTMOVI45 has an unresolved mapping. The SQL menu calls it Comprobante de
Importación, but the recovered CTMENUW form is titled Creación Comprobante de
Compras Contado - CTMOVI45. The 2015 manual marks its import section out of use.
The existing `ctmovi45` route implements the recovered cash-purchase behavior,
including ICBPER and other-tax details. The evidence does not settle whether
the SQL menu entry refers to that form or the obsolete import workflow. SQL
persistence and populated legacy comparison remain unverified.

CTMOVI07 has an unresolved mapping. The SQL menu calls it Comprobante de
Honorarios, but the recovered form is titled Comprobantes de Compras con Orden
Compra - CTMOVI07. The public `ctmovi07` route generates order-linked purchases;
direct CLI coverage also exercises the CTMOVI41 alias and checks receipt/item
provenance, amounts, order currency, cancelled-order rejection, and source
preservation. Manual §5.10.1 describes this purchase workflow and marks it “En
desuso.” The available evidence does not establish whether the SQL menu label
belongs to a different build or workflow. SQL controls and persistence, exact
legacy output, and populated comparison remain unverified.

CTMOVI08 is indexed as partial. The SQL menu and recovered form both call it
“Emite Comprobantes Condicional,” and manual §5.13.1 p.169 defines the report's
subjournal and voucher-range selection, source-currency output, signature
count, page mode, and optional detail glosas. The `ctmovi08` CLI emits the
selected report as CSV for Typst. Direct CLI tests cover stored or safely
inferred source currency, option validation, hidden glosa, ambiguous old
multi-currency vouchers, and PDF compilation. SQL selection and persistence,
exact printed and text output, layout parity, and populated legacy comparison
remain unverified; old vouchers without a source-currency marker cannot be
reported when their journal contains both currencies.

CTMOVI28 is indexed as partial. The SQL menu and recovered form both call it
“Emite Comprobantes Bimoneda,” and manual §5.13.2 p.170 specifies source and
converted currency output, signature count, page mode, and detail-glosa length.
The exact `ctmovi28` route uses the bimonetary report engine. Direct CLI tests
check the legacy route, voucher selection, persisted MN/US amounts, glosa
truncation, both page modes, finalized-hash validation, and Typst compilation.
The native journal does not identify which currency is the source or pair
converted lines, so the report prints persisted currency rows without
reconstructing the conversion. SQL selection and persistence, conversion
formula, exact print/text layout, and populated legacy comparison remain
unverified.

CTELIM01 is indexed as partial. The SQL menu calls it “Eliminación Masiva de
Comprobantes”; the recovered form caption is “Eliminación de Comprobantes -
CTELIM01.” The `ctelim01` route previews pending or finalized vouchers by month
and optional subjournal and voucher, then deletes the exact hash-bound
selection. It enforces open months and finalized voucher integrity and writes
the remaining journal, status rows, and a native audit log to new files.
Direct CLI tests cover stale selections, changed finalized vouchers, and
closed-month refusal. The password and confirmation flow, legacy audit
format/persistence, and populated SQL comparison remain unverified.

CTLOGC01 is indexed as partial. The recovered SQL menu, menu form, and report
form use three captions for the deletion-log inquiry. The `ctlogc01 consultar`
route accepts the 13-column legacy `LG_*` CSV, filters by month and optional
exact subjournal and voucher, and emits the 11 displayed fields ordered by
item, subjournal, and voucher. Direct CLI tests check the field projection,
filters, ordering, and invalid input. The manual documents voucher deletion
but not this log inquiry. Legacy wildcard and user lookup semantics, amount
formatting, SQL persistence, and populated output comparison remain open.

The SQL menu maps CTRGND01 to non-domiciled service purchase entry. The public
`ctrgnd01 registrar` route validates the CTGND record, configured purchase
subjournal, provider identity and tax-residency status, and tagged account
roles before registering balanced journal lines. Its direct CLI test verifies
the journal, state, and CTGND outputs, source preservation, and rejection
without publication for a domiciled provider. The general voucher subjournal
catalog and the CTCOND01 configured-subjournal catalog have separate schemas
and separate inputs. IGV and income-tax calculations, source-currency
conversion, exact posting formulas, SQL persistence, and populated legacy
comparison remain unverified.

The SQL menu maps CTRGND02 to non-domiciled goods voucher inquiry. The exact
`ctrgnd02 comprobante` route returns journal detail rows only after it finds a
CTGND row with the same subjournal and voucher number. Direct CLI coverage
checks the selected rows, rejects a journal-only voucher, and verifies that
both source files remain unchanged. The recovered browse interaction, grid
fields and order, SQL persistence, and populated legacy comparison remain
unverified.

The SQL menu maps CTRGND03 to non-domiciled service text generation. The
`ctrgnd03 emitir` route accepts a completed PLE 8.2 CSV and uses the validated
text writer, with a separate partial-review CSV. Its direct CLI regression
checks the 36-field text row, selected month, review marker, source
preservation, and rejection of an invalid month. The extracted form includes a
two-digit correlativo, a currency control, an extended-company checkbox, and
spreadsheet and text buttons (`form-frmCTRGND03.json`); its handler was not
recovered. The manual's PLE 8.2 generation screenshots show the separate
CTLIBR82 screen (pp.21–22), so correlativo, currency, spreadsheet, and
extended-company behavior remain unverified.

The SQL menu maps CTPLAN01 to main chart maintenance. A direct CLI regression
verifies code/name consult and search, add, modify, account configuration, and
delete; it checks legacy fields and journal input remain unchanged (PR #1068,
merge fdfbc70). Native CSV provides the portable chart store. SQL persistence,
menu-specific table selection, exact legacy validation and ordering, and
populated-result parity remain open.

The menu maps CTPLAN02 to automatic-only account reporting. The exact route
filters accounts with `registration_mode=A` in an inclusive account range.
Direct CLI tests verify range selection, emitted fields, source preservation,
and PDF rendering through `reports/plan-cuentas-automaticas.typ`. The template
marks parity partial. Exact legacy selection, screen, printer, save-as, and
printed layout remain open.

The menu maps CTPLAN05 to general chart lookup. The exact `ctplan05` route lists
code/name rows or applies a case-insensitive substring query to account codes
and names. Direct CLI tests verify sorted full results, code and name queries,
and unchanged source data (PR #1069, merge f564ca0). SQL selection, exact form
fields and selection behavior, and populated legacy comparison remain open.

The menu maps CTPLAN06 to the account-range report. The exact `ctplan06` route
emits active chart rows in an inclusive range. Direct CLI tests verify range
selection, deleted-row filtering, sorted output, source preservation, and PDF
rendering through `reports/ctplan06.typ`. The template supports the manual's
field help and spacing choices. Screen, printer, save-as behavior, and exact
legacy layout remain open.

The menu maps CTPLAN07 to account-format reporting. Its exact route emits the
selected table's account assignments in format-code and account-code order.
Direct CLI tests verify the summarized and complete CSV fields, source
preservation, and PDF rendering through
`reports/plan-cuentas-por-formato.typ`. The template displays a partial-parity
notice. Exact SQL table selection and grouping, screen, printer, save-as, and
populated legacy output remain open.

The menu maps CTANEX01 to annex maintenance. The exact route supports adding,
listing, modifying, and deleting annexes against the Table 07 type catalog.
Direct CLI tests verify client/provider fields and validation, filtering,
source preservation, and delete output. SQL persistence, exact legacy deletion
and ordering, complementary-person behavior, and populated legacy comparison
remain open.

The menu maps CTANEX06 to annex-relation reporting. Its exact route supports
all types or one type, code/name order, one/two-line spacing, and page-by-type
output. Direct CLI tests verify selected values, order, unchanged source files,
and extracted PDF text. Screen, printer, save-as, exact page and spacing
behavior, and populated legacy output remain open.

The menu maps CTTABL03 to the general-table report. Its exact route emits
active rows for one selected table or all tables, preserves source order, and
renders a partial-marked Typst/PDF report. Direct CLI tests assert selected and
all-table CSV values, deleted-row filtering, unchanged source data, and
extracted PDF text. Recovered key/order behavior, screen, print, save-as, and
populated legacy comparison remain open.

The menu maps CTCIER01 to closing-rule maintenance. Its exact CLI route exposes
add, modify, delete, list, substring search, and one-sequence consultation over
the native closing CSV. Direct route tests verify emitted rule values and
unchanged input files. The imported CCI/CID model validates operation and chart
references and preserves header-only sequences. SQL persistence, grid order,
screen behavior, and populated legacy comparison remain open.

The menu maps CTCIER02 to closing-table emission. Its exact `ctcier02 emitir`
route selects one closing sequence through the public CLI and emits the native
CSV rows without changing the source. Manual §4.7.2 p.75 describes an entry
selector and one/two-line spacing for screen, print, or save-as output; the
recovered form accesses `CC_ASTO` for selection. Legacy selection rules, exact
spacing and page layout, screen/printer/save-as behavior, SQL persistence, and
populated legacy comparison remain unverified.

The menu maps CTMANB01 to bank movement maintenance. The exact `ctmanb01`
route imports CBC movement and CBD detail exports into native CSV schemas and
skips deleted rows. Manual §5.8.1 pp.135–138 describes the movement and detail
setup; recovered `frmCTMANB01` provides create, modify, search, and consult
actions. SQL persistence, exact grid fields/order, interactive selection, and
populated legacy comparison remain unverified.

The menu maps CTMANB04 to `Comprobante Bancos` (manual §5.8.2, pp.140–144).
Recovered `frmCTMANB04` has that caption and a save handler
(`decompiled-clean/vb6/CTMENUW/decompiled.vb:352793–352803, 354240`).
The exact `ctmanb04` route emits the shared CSV voucher draft: it requires the
selected bank subjournal in Tables 02 and 42, creates the bank and configured
concept lines, and converts both currencies. Its direct CLI regression checks
the expected MN/US rows, required subjournal membership, and source preservation.
It does not reproduce interactive form entry or persistence. Number assignment,
closed-period rejection, form defaults, exact validation and output behavior,
SQL/DBF writes, and populated legacy comparison remain unverified.

The menu maps CTMOVI01 to standard voucher entry with conversion. Its exact
route uses the shared voucher registrar and whole-voucher conversion engine.
A direct CLI regression converts an MN voucher with the configured M rate,
checks the generated MN/US journal rows, and confirms that the rate and source
voucher files remain unchanged. SQL persistence and exact legacy interaction,
ordering, and output parity remain unverified.

The menu maps CTMOVI99 to the closing-entry generator. Manual §5.14.4
pp.184–185 describes sequential closing vouchers, while the recovered form
caption is “Asiento de Cierre - CTMOVI99.” The exact `ctmovi99 generar` route
emits one December subjournal 99 voucher template from consolidated, finalized
journal balances. A direct CLI regression checks generated bimonetary detail
values. SQL/DBF persistence, exact form interaction, generated-line aggregation
and ordering, printed layout, and populated legacy comparison remain
unverified.

The recovered SQL menu snapshot maps CTMOVI45 to `Comprobante Importación`
(`verification/sql-menu-modules.tsv:57`). This conflicts with recovered
`frmCTMOVI45`, whose form caption is `Creación Comprobante de Compras Contado
- CTMOVI45` (`decompiled-clean/vb6/CTMENUW/decompiled.vb:648601–648607`) and
whose Rust route generates cash purchases. The separate CTMOVI36 import route
does not establish CTMOVI45 SQL behavior. These artifacts come from different
menu/build sources; leave the SQL CTMOVI45 mapping unassessed until its
build-specific form and handlers are recovered.

The menu maps CTCUAR01 to the §11.1.1 fourth-category honorarios screen. The
`ctcuar01` route exposes the existing reviewed CSV maintenance and PLAME text
generator through the legacy module name. Automatic paid-receipt selection,
legacy `PLANILLA.DBF` lookup, Libro 4.1 output, and populated legacy parity
remain open; see the [PLAME workflow](honorarios-plame.md).

The menu maps CTHONP01 to Parámetros de Registro de Honorarios. Its exact route
initializes, configures, lists, and deletes normalized honorarios settings
through the shared CSV implementation. Its `tarifas` commands import active
CSISPEN rows, list and consult rates, and add, modify, or delete an institution
rate. Direct CLI regressions check settings and rate values, deleted-rate
filtering, and unchanged catalog and input files. Manual Pensiones Honorarios
§C describes withholding thresholds, pension parameters, and AFP/ONP accounts.
The recovered form shows five data grids for additional table maintenance.
SQL persistence, the full grid-to-table mapping, exact form ordering, and
populated legacy comparison remain unverified.

The menu maps CTPDT01 to DAOT Compras. Its public command checks supplier
identity fields across twelve monthly CTREGC22 archives and emits a partial
workpaper. It excludes RL/RH documents. Foreign-provider filtering and the
PDTCOMP, COSTOS.TXT, and PDT 3500 outputs remain open; see the
[supplier identity workflow](workflows.md).

The menu maps CTPDT02 to the customer identity consistency route. Its public
command checks PJSR, PNSN, and PNSDOC against current customer annex data over
twelve monthly CTREGV12 archives. Foreign-customer filtering and the PDTVENT
and INGRESOS.TXT outputs remain open; see the
[customer identity workflow](workflows.md).

The menu maps CTPD3550 to the annual sales summary. Its public route reads the
twelve CTREGV12 archives and emits document details, monthly summaries, annual
totals, and missing-month rows in CSV. The exact `3550<RUC>.TXT` import schema
and accumulation formula remain unverified, so the workpaper is not a PDT
import file; see the [PDT 3550 workflow](workflows.md).

The menu maps CTPDB01 to PDB Compras. Its public route filters CTREGC22 rows by
month, maps active Table 06 document codes, excludes SUNAT type 02 from supplier
totals, and emits document details and consistency flags. Direct CLI tests
exercise the report, alphabetical ordering, exact-RUC search, consistency view,
and the 30-column PDB text export. The manual describes the PDB destination and
external-purchase settings, but the recovered mapping and grouping rules remain
incomplete. SQL persistence, exact legacy output, and populated legacy parity
remain open; see the [PDB Compras workflow](workflows.md).

The menu maps CTPDB02 to PDB Ventas. Its public route filters CTREGV12 rows by
voucher month, removes zero-total documents from customer summaries while
retaining them as excluded details, and emits the manual's customer identity
flags. The CLI regression checks MN and US amounts, configured PDB destination
and external-sale settings, customer ordering and search, the MN-focused
projection, and rendered report text. The official PDB text file, stored-to-PDB
field mapping, external-sale generation, exact SQL selection, and populated
legacy parity remain unverified; see the [PDB Ventas workflow](workflows.md).

The menu maps CTPDB04 to PDB exchange rates. Its public route selects the
requested month's stored US rates, orders them by date, and emits the manual's
expected company-RUC `.tc` filename in a partial review workpaper. The recovered
form has a currency combo, but the manual says to enter only the month and the
export handler filters US; the combo's grid effect remains unresolved. The export
route writes date, buy, and sell values with three decimals and CRLF line
endings, and refuses to replace an existing file. The direct CLI regression
checks month and currency selection, sorting, rendered PDF text, output bytes,
half-up rounding, overwrite refusal, and source preservation. The recovered
output does not establish the exact record serialization or higher-precision
rounding; PDB importer acceptance and populated legacy parity remain open; see
the [PDB exchange-rate workflow](workflows.md).

The SQL menu separately lists CTMOVI41 as “Comprobante Compras - Orden
Compra.” Its recovered fields map to the CTMOVI07 order-linked purchase
workflow, and both `ctmovi41` and `ctmovi07` routes have direct CLI coverage
for selected receipt/item provenance and amounts, order currency validation,
cancelled-order rejection, and source preservation. The manual labels §5.10.1
“En desuso”; the SQL source mapping, additional tax/detraction fields, and
populated legacy comparison remain unverified.

The SQL menu maps CTMOVI48 to the warehouse-entry accounting form. The
`ctmovi48` CSV route selects valued PE item rows by inclusive document-date
range and delegates purchase validation to CTMOVI09. The SQL query, source
mapping, selection details, and exact legacy posting output remain unverified.
Its direct CLI regression exercises both inclusive document-date boundaries
with entry dates outside the range, checks generated detail amounts and PE
references, and confirms source preservation; see the
[CTMOVI48 workflow](workflows.md#account-warehouse-entries-by-document-date).

The SQL menu maps `CTCOMC01` to the cash-purchase report. The `ctcomc01` route
selects journal cash-purchase metadata by document or voucher date, supports
the four recovered ordering choices, and writes CSV detail and separate MN/US
totals for Typst. Its stored-field selection, SQL results, and printed layout
remain unverified.

The SQL menu maps `CTRHON01` to honorarios receipt consultation. The
`ctrhon01` route applies the recovered all-period or month (including the
current-local-month default) and exact annex-code filters to the 28-column
native honorarios archive, then emits CSV and Typst
output. The linked voucher detail and Excel report fields are not present in
that archive; SQL selection, those missing fields, and legacy layout parity
remain unverified.

The SQL menu maps CTPRES40 to the report implemented as
[`ctpres40`](../src/contabilidad/ctpres40.rs). It compares monthly execution and
cost-center budgets through a selected month, validates finalized voucher
hashes, and emits CSV and Typst output. It accepts checked cost-center lists,
the unclassified-account prefix rule, and Table 12/72 rubric grouping. Its SQL
route accepts either `currency,amount` or `mn_amount,us_amount` journal rows and
selects the requested currency's stored amount. It matches rows by date,
subjournal, and voucher, keeps reuse across years separate, and rejects a pair
with multiple dates within one year. SQL-specific currency pairing, rate-day
map, annual scope, and exact layout remain unverified; see the
[CTPRES40 workflow](workflows.md#report-monthly-budget-execution-with-ctpres40).

The SQL menu maps CTPRES16 to the analytical budget report implemented as
[`ctpres16`](../src/contabilidad/ctpres16.rs). It compares budget and journal
execution through an inclusive month and account range, with summary, detail,
and mixed views. It reads the selected native currency from either journal
schema. Budget aggregation, journal dates and opening balances, account signs,
finalized-voucher selection, conversion rules, and printed layout remain
unverified; see the
[CTPRES16 workflow](workflows.md#report-analytical-budget-execution-with-ctpres16).

The SQL menu title maps CTPRES12 to the §9.4 budget-execution report. The
`ctpres12` workpaper compares selected-month and year-to-date budget and
execution by account or cost center. Its shared execution accumulator reads
the selected native journal amount from either `currency,amount` or
`mn_amount,us_amount`; CTPRES17 and CTPCDCB reuse that calculation. The SQL
query, posting-state selection, signs, opening treatment, conversion details,
and printed layout remain unverified.

The SQL menu maps CTMANT02 to transfer of the chart, annexes, exchange rates,
and general tables. Its legacy-named route uses the verified four-file CSV
bundle with a SHA-256 manifest. The bundle can be loaded into a new dataset;
direct DBF file transfer, SQL persistence, and populated legacy comparison
remain unverified.

The SQL menu maps CTANEX07 to the §12.13.2 annex-load workflow. The route reads
`CANxx.DBF` directly, imports active rows against the annex type catalog, and
appends missing `(type, code)` keys into a new `ANEXOS.csv` directory. Manual
§12.13.2 p.541 names the CAN file; the recovered handler also writes CAO profile
fields, but the source pairing is unresolved. Paired CAO transfer and populated
legacy comparison remain unverified; see the
[CTANEX07 workflow](workflows.md#load-annexes-from-another-company-with-ctanex07).

The SQL menu maps CTBACK01 to company/year backup. `ctback01 crear-lote` reads
dataset selections from CSV and creates one verified ZIP per company/year.
Manual §12.12 describes three compressed archives per pair; the recovered
handler processes master, movement, SISPAG, and NIIF data. Legacy archive
grouping and names, the idle-user check, and populated comparison remain
unverified.

The SQL menu maps CTMOVI37 to `Transfiere Comprobantes`. Recovered SQL form
metadata shows month or inclusive subjournal/voucher-range selection and a
destination unit and directory. Its CSV route exports selected vouchers and
validates finalized hashes and currency balances. The `transferir-a` route
performs that selection and loads the vouchers against an explicit destination
dataset and its catalogs, producing complete new journal and state CSV
snapshots. The same CTMOVI37 identifier in the CTMENUW decompile names a
voucher-detail form and does not verify this SQL workflow. Existing-file
replacement, destination-unit lookup, SQL persistence, and populated legacy
comparison remain unverified. The exact `ctmovi37` CLI tests check month and
inclusive voucher-range selection, finalized-hash rejection, destination
loading, invalid destination accounts, and source preservation.

The SQL menu maps CTAJU01 to ACM adjustment-account maintenance. The `ctaju01`
route imports CAJ01 rows, keeps the B/N/F account pairs in CSV, and supports
lookup and maintenance against the active chart. Category-specific account
validation, user authentication, the CAJ02 relationship, and adjustment
calculation remain unverified.

The SQL menu maps CTFACT01 to `Tabla Indices Inflación`. The `frmCTFACT01` form
caption identifies inflation-index maintenance, and the `ctfact01` CLI uses
the recovered CTFACT fields for import and year-based CSV maintenance. Direct
CLI tests exercise the exact menu route, including import, query, add, modify,
delete, and source preservation. Manual §4.9 p.78 and §5.14.5 p.185 say the
index table and inflation adjustment are out of use. Adjustment calculations,
SQL persistence, exact screen behavior, and populated legacy comparison remain
unverified.

The SQL menu maps CTIND01 to Mantenimiento Archivo Ajuste Inflación. The
recovered CTMENUW form caption is Mantenimiento Cuentas Ajustadas. The native
CSV route imports its 14 fields, keys rows by account type, account, and month,
and updates the approved variation with user/date audit fields. The recovered
handler does not establish adjustment calculations or posting. Exact account
selection rules, SQL persistence, and populated-result comparison remain
unverified.

The SQL menu lists CTMOVI47 as voucher loading from Excel. The `ctmovi47`
route exposes the shared CSV batch template, validation, and import workflow,
so the replacement path has no Office runtime dependency. Its direct CLI test
checks all 40 template headers, validation of a balanced two-line voucher,
imported journal and pending-state rows, and source-file preservation. The
CTMOVI47 workbook schema and field mapping were not recovered; workbook-format
parity remains unverified.

The SQL menu maps CTMOVI94 to cheque vouchers loaded from Excel. The `ctmovi94`
route exposes the native CSV template, validation, and import with preserved or
generated numbering. Its direct CLI regression checks all 40 template headers,
both numbering modes, journal/state/numbering outputs, and source preservation.
The cheque workbook fields and any cheque-specific validation remain
unverified, so the route does not claim Excel-format parity.

The SQL menu maps `CTANAC01` to the §8.4.6 document statement. The legacy
module route reuses the native `estado-cuenta documento` selection and its
CSV/Typst report; the date-field and printed-layout parity limits remain open.

The SQL menu maps CTMOVI03 to `frmCTMOVI03`, standard voucher entry without
whole-voucher conversion (manual §5.2, pp.104–106). Its exact route supports
per-detail conversion, manual MN/US voucher registration, and the recovered
XML/PDF attachment query and export. A direct CLI regression checks converted
detail amounts, registered journal values, attachment filters and bytes, and
unchanged source CSVs. SQL persistence, interaction and ordering parity, SQL
Server collation, and populated-result comparison remain open.

The SQL menu maps CTMOVI12 to `frmCTMOVI12` and manual §5.6 p.124. Its exact
`ctmovi12 generar` route emits receivable, sales, and IGV rows from the
prepared journal and sales CSVs. A direct CLI regression checks MN amounts,
sales document metadata, and unchanged source CSVs. Boleta line allocation and
rounding, discount sign, ICBPER calculation and account selection, SQL
selection and persistence, exact interaction and printed layout, and
populated-result parity remain open.

The SQL menu maps CTMOVF09 to `frmCTMOVF09` and manual §5.5, pp.119–121. Its
exact route runs the purchase generator without input IGV credit. It requires
purchase-register column 4, includes IGV in user-entered expense or asset
details, posts the document total to payables, and emits no separate IGV line.
A direct CLI regression checks those journal values, rejects another purchase
column before output, and preserves the source CSVs. ISC posting detail, SQL
persistence, exact interaction behavior, and populated-result comparison
remain open.

The SQL menu maps CTMOVI05 to voucher deletion. The `ctmovi05` route delegates
to the native voucher-delete command, which checks the open period and voucher
state, verifies finalized hashes and currency balances, and writes new journal
and state CSVs without changing its inputs. SQL persistence, legacy screen and
confirmation behavior, and populated-result parity remain unverified.

The recovered CTMOVI32 form exposes a drive and directory picker, a `*.dbf`
file list, an exercise label, and a load action. Manual §12.13.4 describes
loading interface-generated CC/CD voucher files. The `ctmovi32` route accepts
normalized CC/CD CSV exports, joins voucher keys, orders details by sequence,
preserves optional per-detail DCTAORI, and imports through the shared voucher
registrar. A direct CLI regression covers a balanced two-line voucher and
checks the new journal and state CSVs. Direct DBF loading, exact legacy
validation and UI behavior, and comparison with populated legacy output remain
unverified.

The SQL menu maps CTMOVI14 to missing-voucher reporting. `ctmovi14` exposes the
manual's inclusive voucher range and all/missing selection over CSV status
rows. The first voucher in the accounting month must exist. Status exports do
not preserve whether a missing number was deleted or never used; SQL selection
and persistence and exact report layout remain unverified.

The SQL menu maps `CTVARI04` to the monthly voucher-detail report. Its recovered
form exposes inclusive month and voucher ranges, a subjournal, and one/two-line
spacing. The `ctvari04` route filters the native journal by voucher date and
reuses the CSV/Typst voucher-detail report. The legacy month filter's date
basis, SQL query behavior, amount projection, and printed layout remain
unverified.

The SQL menu maps `CTLIST13` to manual §7.6.6.9, Comparativo de Ventas por
Cliente. The `ctlist13` command reads one CTREGV12 monthly CSV archive per month
and emits the existing dynamic-month customer comparison as CSV for Typst. Its
grouping key, total selection, and printed layout remain unverified.

The SQL menu maps CTMOVI17 to independent-worker honorarios vouchers. The
`ctmovi17` route uses the CTMOVI57 CSV generator. Its recovered form has
overlapping receipt fields and the contribution-calculation control, but the
SQL posting handler and populated result remain unavailable.

The SQL menu maps CTCUAFP1 to AFP Net independent-worker file maintenance. The
`ctcuafp1` route exposes the existing CTCUAFP01 CSV maintenance and fixed-width
text export. A direct public-route regression covers initialization, the
period-filtered list, lookup, add/modify/delete, the Typst review, 137-byte
Windows-1252 rows, employee sorting and sequence, CRLF output, overwrite
refusal, and input preservation. Its recovered form selects a month and offers
text or Excel output. The selected-period CSV and Typst review report replace
the workbook view; exact workbook layout, SQL data loading, importer acceptance,
and populated-result comparison remain unverified.

The SQL menu inventory lists UT1030 on `frmMENU`. CTMENUW separately recovers
the same code and title with `frmUT1030` and `frmUT103001`, whose user-maintenance
actions include password changes. The `ut1030` route exposes the CSV
user-profile commands through the menu name. A direct CLI regression checks
initialization, active-user search and lookup, profile modification, soft
deletion, password-hash privacy in listings, and input preservation. The
mapping between SQL-specific behavior and CTMENUW remains unverified, as do
legacy field mappings, audit fields, SQL loading and persistence,
accounting-command authorization, and populated-result comparison; see
[Users and access](users-and-access.md).

The SQL menu inventory lists UT0060 on `frmMENU`. CTMENUW separately recovers
the same code and title with `frmUT0060` and `frmUT006001`, whose handler reads
the user-company table and joins user and company catalogs for display. The
`ut0060` route exposes the CSV company-access workflow and its direct CLI test
covers initialization, assignment, list, lookup, change, delete, and source
preservation with company IDs `0001` and `0002`. The supplied DBF defines
`UC_ALIAS` as C(5) and `UC_CIA` as C(4); its company rows use four-character
codes. Manual §12.5 describes two-character company codes. The version change,
SQL-specific mapping, audit fields, search order, and populated-result parity
remain unverified; see [Users and access](users-and-access.md).

The SQL menu inventory lists UT1060 on `frmMENU`. CTMENUW separately recovers
`frmUT1060`, titled Mantenimiento de Usuarios/Programa, and its companion form
`frmUT106001`. The UT1060 handler reads UT0030 user rows and UT0040 grant rows,
keyed by `UP_ALIAS+UP_PROGRA`. The supplied UT0040 schema stores `UP_PROGRA`
as C(8). Manual §12.7 (pp. 532–
533) assigns menu options to operator users. The `ut1060` route exposes the CSV
program-access workflow. Its direct CLI regression checks initialization,
operator assignment, list values, disabled state, removal, code width, and
source preservation. The program-option catalog and ordering, SQL loading and
persistence, audit fields, exact checkbox storage, and populated-result
comparison remain unverified; see [Users and access](users-and-access.md).

The SQL menu maps `CTDETRA01` to the recovered detraction-code migration.
`ctdetra01 migrar` exposes the existing 26-pair CSV migration under that menu
name. The full Table 28 catalog, SQL persistence, native purchase-posting
behavior, and populated-result comparison remain unverified.

The SQL menu maps `CTBALA09` to balances in MN and US. The exact `ctbala09`
route exposes the shared cumulative CSV report, optional ending-balance ratio,
and inclusive account range. Its direct CLI regression checks both exchange
rate schemas, selected account values, a blank rate for zero US balance, and
unchanged source files. The Typst report renders one/two-line spacing, selected
values in order, and a partial-parity notice. SQL selection, midpoint rounding,
screen, text, spreadsheet behavior, and populated legacy layout comparison
remain unverified.

The recovered SQL menu maps “Movimiento de Cuentas Anual” to CTBALA10. Its
`ctbala10` route emits month-end net account balances from journal CSV. The
direct regression checks fixture-derived MN and US balances, prefix grouping,
account-level output, percentage choices, decimal display, source preservation,
both Typst spacing values, and invalid journal data outside the selected
range. The recovered form initializes no break, hidden decimals, and spacing
1; the route currently requires explicit selector values, and the default
percentage choice is unresolved. Opening-balance treatment, status filters,
legacy query selection, grouping, percentage formulas, and populated printed
output remain unverified.

The SQL menu maps CTBALA08 to “Comprobación.” Its exact `ctbala08` route accepts
an inclusive account range, month, currency, subtotal choice, spacing, and an
optional extended company name. It emits analytical account detail or selected
title-account subtotals as CSV for Typst. A direct CLI regression checks every
emitted CSV row, rendered values and order, source preservation, and the
partial-parity notice. SQL selection and subtotal aggregation, screen, text,
spreadsheet, and populated legacy output remain unverified.

The recovered SQL menu maps CTBAEX08 to “Comprobación Exterior.” The form
exposes currency, year/month, one- or two-line spacing, and “Considerar Neto del
Mes” (decompiled.vb:224632–224775; `form-frmCTBAEX08.json`). The exact `ctbaex08`
route groups consolidated balances by imported `legacy_PCTAEXT` and external
account description, supports MN/US and net or gross monthly movement, and
emits CSV/Typst. Its direct CLI regression checks consolidated fixture data,
external grouping, per-account net movement, both currencies and net modes,
source preservation, invalid-month rejection, and rendered partial output.
The native workpaper derives movement from journal CSV and opening balance from
closing balance minus current-month net. Exact SQL accumulators and formulas,
SQL persistence, print layout, and populated legacy comparison remain
unverified.

The recovered SQL menu lists CTBALA18 as “Comprobación a 8 dígitos.” The
`ctbala18` command routes to the shared eight-digit balance report, which uses
inclusive account bounds, selects MN or US, and groups detail rows by their
first two account digits. Its direct CLI regression uses eight-digit account
codes and checks both currencies, inclusive bounds, emitted values, rendered
group order, and a visible partial-parity notice. It rejects a pending voucher
outside the selected account range before emitting output. The SQL filter
contract, exact printed
layout, and populated-result comparison remain unverified.

The recovered SQL menu names CTBALA16 “General hasta Doce Meses.” The
`ctbala16` command routes to the shared twelve-month general-balance workpaper,
which accepts a selected month, Table 10 or 20, measure `S` or `M`, currency
MN or US, and an 80- or 132-column form. The SQL query filters, printed
layout, and populated-result comparison remain unverified. Its direct CLI
regression asserts exact Table 10/MN balance and Table 20/US movement CSV rows,
renders the 80- and 132-column reports, checks selected values, row order and
the partial-parity notice, rejects a voucher with inconsistent dates outside
the selected month, and verifies that report inputs stay unchanged.

The recovered SQL menu maps CTBALA34 to “General Analítico.” Its form selects
currency and year/month, offers Table 10 and Table 20 (Table 10 is the default),
and offers an extended-company name option. The `ctbala34` route uses the
shared analytical balance workpaper. Its optional table argument defaults to
Table 10, matching the recovered form. Its exact-route regression checks
MN/Table 10 and US/Table 20 CSV values, excludes an account without a
selected-format mapping, preserves its source files, and rejects an inconsistent
voucher outside the selected month.
Typst output checks both company-name choices, selected values, row order, and
the partial-parity notice. SQL filters, exact account selection, persistence,
screen/text/spreadsheet behavior, printed layout, and populated-result
comparison remain unverified.

The recovered SQL menu maps CTBALA14 to “Análisis del Balance General.” Manual
§7.1.2.3 (p.207) describes prior balance, selected-month movement, and current
balance per account-register; January uses the opening entry as prior balance.
The recovered form loads Table 10 and 20 and selects Table 10 by default. The
exact `ctbala14` route now defaults to Table 10 when the ACM `S|N` argument
follows the month and currency. Its direct regression checks MN and US,
January opening and movement, ACM inclusion, Table 20, source preservation, a
date-inconsistent voucher outside the selected month, and rendered
standard/extended company names, account order, values, and the partial-parity
notice. The recovered SQL filter,
exact account selection, subtotals, sign presentation, legacy arithmetic, and
printed layout remain unverified.

The recovered SQL form maps CTBALA40, “Análisis del Balance General Anual,”
to the twelve-month general-balance report. Its `optTipo1` radio defaults to
“Saldos del Mes”; the exact `ctbala40` route now uses that default when the
measure is omitted before the required 80- or 132-column form. The route
regression checks its default and explicit movement mode in MN and US, exact
CSV values, the shared rendered report, source preservation, and invalid
voucher rejection outside the selected month. Table 10 or 20 remains explicit
because dynamic format values are unavailable in the recovered form. The
system-date option, SQL filters, exact printed layout, and populated-result
comparison remain unverified.

The recovered `CTBALA27` form selects two or three comparison periods and one
of three percentage modes: no percentages, base 100, or absolute and relative
values. The captured `optPorcentaje(0)` control selects absolute and relative
values by default. The `ctbala27` route currently requires the explicit `none`
mode and compares two periods, with an optional third period, through the
shared analytical balance. Its direct-route regression checks two and three
periods, Table 10 and 20, MN and US, exact balances, input preservation, and
both two- and three-period rendered layouts with a partial-parity notice. The
native default, base-100 and absolute/relative calculations, SQL filtering,
legacy account selection and rubrics, printed layout, and populated-result
comparison remain unverified.

The SQL menu's `CTMOVI70` cash-purchase entry now reaches the shared CTMOVI43/45
generator through the legacy-named `ctmovi70` route. It uses the documented
§5.4 CSV contract and voucher registration path. SQL persistence and exact
legacy screen behavior remain unverified.

The SQL menu maps `CTDOCF01` to reference-document type maintenance. The
`ctdocf01` route imports and maintains the DCR type, description, and SUNAT-code
fields as CSV, while preserving available creation audit values. The recovered
save handler also writes the CTTABL Table 06 row for the same type code. The
portable add command accepts `--audit-user USER` and stamps the current local
date as `YYYYMMDD`, matching the eight-byte DBF date field; without an explicit
user, both audit fields remain blank. SQL persistence, exact grid behavior,
remaining legacy validation, and comparison with populated SQL results remain
unported.

CTMOVI40's `Carga de Comprobantes de Tabla SQL` is another manual-mapped
workflow outside the probe set. Its `ctmovi40` command imports normalized CC/CD
interface-table CSVs through the shared voucher registrar and requires an
explicit century map for SQL's two-digit dates. It can also import the
22-column CAN annex table, preserve its unmapped attributes, and validate
vouchers against the merged annex catalog. It preserves 15 unmapped CD fields
in `legacy_*` metadata without assigning them accounting behavior.
`plantilla cc`, `plantilla cd`, and `plantilla year-map YYYY` emit CSV headers
and a starter century mapping for the interface files. The CD template includes
optional `DTEIMPOR`, `DFECCOM2`, `DFECDOC2`, and `DFECVEN2` columns. The importer
accepts any subset of those fields in the 41- through 45-column layouts. It
carries `DTEIMPOR` into journal `te_amount`, normalizes `DFECCOM2` into
`dfeccom2`, and preserves `DFECDOC2` and `DFECVEN2` as raw legacy metadata.
Recovered `RSLIB07.CreaCTDOCU` maps them to CTANAC `A1FECDOC` and `A1FECVEN`,
and falls back from blank `DFECVEN2` to `DFECDOC2`. The consolidation snapshot
emits those dates plus `A1FECCOM1` and `A1FECCOM2` from the first source row
and last included row. It accepts SQL timestamps and `DD/MM/YYYY`, then writes
ISO dates. It also emits prior document balances and current-month MN/US
debit/credit totals. Prior balances include `00`-prefixed opening rows, while
the current-month movement totals exclude them. The debit/credit fields map to
CTANAC `A1MNDEBE`/`A1MNHABER` and `A1USDEBE`/`A1USHABER`; the prior balances are
native fields because CTANAC stores only the ending balance and movements.
When `te_amount` exists, the same fields map to `A1TEDEBE`/`A1TEHABER` and
`A1TESALDO` (recovered `RSLIB07.CreaCTDOCU` and `CreaCTDOCUTE`, source lines
236980–237046 and 238674–238716). The SQL result's row ordering, calculation
timing, and populated-result parity remain open. When `te_amount` exists, the
snapshot also exposes `legacy_te_initial_amount` as `0.00`: `fCTANACTE` gives
`A1TEIMPO1` a zero default, and `CreaCTDOCUTE` omits it from the insert, so
`DTEIMPOR` is not copied there (recovered source lines 238674–238716 and
238780–238808). A normalized journal may carry the configured `PUTERM` code
in `te_currency`. When that column is present, active nonzero `te_amount`
rows need a code; nonblank codes must match and differ from `MN` and `US`.
Deleted rows do not participate. CTMOVI40 accepts `--te-currency CODE` when
`DTEIMPOR` is present, carries the explicit code into the normalized journal,
and checks it against Table 03 during validation and import. The command does
not read `PUTERM` automatically, so source-parameter discovery remains open.
Both snapshots expose `te_currency` when `te_amount` exists and leave it blank
when the journal has no identity. The snapshot also carries the
first journal row's `DXGLOSA`, `DCODMON`, `DAREA`, `DSUBDIA`, `DCOMPRO`,
`DUSIMPOR`, and `DMNIMPOR` as `first_glosa`, `first_detail_currency`,
`first_area`, `first_subjournal`, `first_voucher`, `first_us_amount`, and
`first_mn_amount`. Account `PVANEXO` supplies `account_annex_type`. These map
to CTANAC `A1GLOSA`, `A1CODMON`, `A1AREA`, `A1SUBDIA`, `A1COMPRO`,
`A1USIMPO1`, `A1MNIMPO1`, and `A1VANEXO`. The metadata mapping follows
recovered `RSLIB07.CreaCTDOCU`.
`previsualizar` emits the normalized batch as CSV before catalog validation or
dataset writes. `reports/ctmovi40.typ` formats that projection as a landscape
voucher report with a visible partial-parity notice. The optional `--subjournal`
selects one exact `CSUBDIA` code for preview, validation, and import, matching
the legacy form's selector. For finalized vouchers, it checks `CTOTAL` against
the sum of debit `DIMPORT` amounts. The recovered `RSLIB06.fCalculaDH3` query
sums `DIMPORT` where `DDH='D'`, and `fGrabaTotal` stores that debit total in
`CTOTAL` at finalization (decompiled source lines 235132–235141 and
235493–235507). Pending totals are retained without a line comparison. Known
gaps include duplicate-key handling, legacy conversion behavior, exact print
layout, and comparison with populated SQL results.

The SQL FAQ `CTMOVI54` documents cash-purchase voucher loading from a 42-column
Excel sheet. `ctmovi54` replaces the workbook dependency with a CSV template and
the shared voucher registrar. It preserves the purchase-register choices and
source amounts, and verifies included supplier codes against type-P annexes.
The manual does not define the amount formulas, F-rate source meaning, or
finalization behavior; imports remain pending, and parity stays partial until
populated SQL and legacy results can be compared.

The e-CONCAR PRO `CTTRI02` form exposes the prior-month coefficient editor as
`cttri02 plantilla` and `cttri02 aplicar`. It delegates the 33 editable inputs
to CTTRI01's purchase workpaper calculation. SQL dialog formatting and
populated-result comparison remain unverified.

The recovered SQL menu lists CTBALS01 as “Generación Archivo Previo Balance
Comprobación SUNAT.” Manual §11.5.3 describes the December preview. The
`ctbals01 previo` route invokes the shared CSV preview, which requires December
consolidation, validates finalized voucher hashes and balances through
year-end, and requires mappings for used company accounts. SQL persistence, the
legacy output-file layout, and populated-result comparison remain unverified.

The recovered SQL menu maps CTBALS02 (§11.5.4) to prior-balance maintenance and
PDT export. The `ctbals02` route lists, queries, searches, modifies, and deletes
account/currency rows with indicator-scoped fields. It accepts both the legacy
14-column preview and the current 16-column workpaper. A direct CLI regression
exercises the public route and preserves the source workpaper. PDT field
mapping, currency conversion, SQL persistence, and exact legacy screen/output
parity remain unverified.

The recovered SQL menu also maps CTBALS03 (§11.5.2, `frmCTBALS03`) to company
account-to-SUNAT account assignment. The `ctbals03` Rust route uses the shared
CSV mapping workflow. A direct CLI regression exercises initialization,
assignment, and joined lookup through that legacy name and preserves both
account catalogs. SQL storage, interactive grid behavior, and comparison with
populated legacy assignments remain unverified.

The recovered SQL menu maps CTCOA01 to the monthly purchase preview in
§11.7.1. The `ctcoa01` route selects a month from normalized CTREGC27 rows and
uses Table 06 to classify SUNAT document types, including credit and debit
notes. A direct CLI regression verifies month filtering, active and deleted
Table 06 mappings, and source immutability. The manual marks the COA-SUNAT
process out of use. X58CPCOA/X68CPCOA/ASC generation, full SQL selection, and
populated legacy comparison remain unverified.

The recovered SQL menu maps CTCOA02 (§11.7.2) to X58 invoice archive
maintenance. The `ctcoa02` route imports normalized export CSVs, filters
deleted rows, and supports list/search, lookup, add, modify, and delete actions
for the 16-column archive. A direct CLI regression checks those actions,
record numbering after a deleted export row, and source immutability. The
manual marks §11.7 out of use. Field-level validation, SQL persistence, and
populated legacy comparison remain unverified.

The recovered SQL menu maps CTCOA03 (§11.7.3) to X68 credit/debit-note archive
maintenance. The `ctcoa03` route imports normalized export CSVs, filters
deleted rows, and supports list/search, lookup, add, modify, and delete actions
for the recovered 20-column schema, including original-document fields. A
direct CLI regression verifies the route, deleted-row numbering, original
document values, and source immutability. The manual marks §11.7 out of use.
The route validates the recovered four-character `X68SERORI` width. Other
field rules, SQL persistence, and populated legacy parity remain unverified.

The recovered SQL menu maps CTCOA04 (§11.7.4) to the X58 invoice archive
inquiry. The `ctcoa04` route writes a criteria row and all 16 fields from each
active invoice, with partial markers in the CSV and Typst report. Its direct
CLI regression checks deleted-row exclusion through CTCOA02 import, output
fields, source immutability, and rendered invoice rows. Original ASC parsing,
legacy grouping and totals, SQL selection, and populated legacy parity remain
unverified. The manual marks §11.7 out of use.

The recovered SQL menu maps CTCOA05 (§11.7.5) to monthly X61 supplier archive
generation. The `ctcoa05` route groups CTREGC27 purchase rows for the selected
month by RUC and writes sequential record numbers, RUCs, and provider names.
The direct CLI regression checks month filtering, supplier grouping, the
five-field X61 schema, and source immutability. The native output sorts by RUC
and leaves `X61CINTER` and `X61ESTADO` blank. Legacy ordering and the supplier
code and state mappings remain unverified, as does populated-result parity.
The manual marks §11.7 out of use.

The recovered SQL menu maps CTCOA06 (§11.7.6) to X61 supplier archive
maintenance. The `ctcoa06` route exposes initialization, import, list/search,
lookup, add, modify, and delete on the five-field archive. Its direct CLI
regression checks deleted-row filtering, numbering after a deleted record,
duplicate-RUC refusal, and input preservation. Field semantics, SQL
persistence, screen behavior, and populated legacy parity remain unverified.
The manual marks §11.7 out of use.

The recovered SQL menu lists CTPLAB01 as “Mantenimiento Plan Cuentas SUNAT.”
The `ctplab01` route exposes the chart import, validation, list, ordering,
lookup, and maintenance commands from the shared CSV workflow. A direct CLI
regression exercises initialization, import, sort, and lookup and confirms the
source file is unchanged. SQL persistence, screen behavior, and populated
legacy comparison remain unverified.

The SQL menu's `CTNUME01` route uses the shared §4.6 voucher-number counter
workflow through `ctnume01`. It operates on the native CSV counter file and
keeps automatic voucher registration on the same numbering implementation.
`ultimo-real` reads `CFECCOM2`, `CSUBDIA`, and `CCOMPRO` from a CTCOMC export,
filters the selected month and subjournal, and reports the greatest voucher
code or the recovered empty-result label. The command marks output partial.
SQL table storage, exact query ordering and state filters, and comparison with
populated SQL results remain unverified.

The SQL menu maps `CPPAGP01` to manual §4.10 payment methods by program. The
`cppagp01` command exposes the shared Table 51 and PGP01/PGP02 CSV workflows
under that legacy module name; voucher registration uses the same settings for
payment-method validation. SQL persistence, exact selection-grid behavior, and
comparison with populated results remain unverified.

The SQL menu's `CTMEDI01` names Table 51 payment-method maintenance. The
`ctmedi01` route fixes the shared `CTTABL01` CSV editor to Table 51; direct CLI
coverage exercises sorted list, lookup, add, modify, delete, wrong-table
rejection, same-code isolation, and input preservation. `CPPAGP01` imports that
catalog for program-specific method selection. SQL persistence, exact screen
behavior, and populated-result comparison remain unverified.

The SQL menu maps `CTREGU10` to maintenance of exchange-difference accounts.
The `ctregu10` command fixes the shared Table General CSV editor to Table 55,
which feeds the existing CTREGU04 candidate and voucher workflow. The route
has direct CLI coverage for sorted list, lookup, add, modify, delete, wrong-table
rejection, same-code isolation, and input preservation. It does not add or infer
accounting calculations; SQL persistence and exact screen validation remain
unverified.

The SQL menu maps `CTREGU01` to exchange-difference candidate generation. The
`ctregu01` route exposes the existing consolidated-journal CSV generator under
the legacy module name. A direct CLI regression calls that exact route, checks
representative account, annex, and document candidate fields, and confirms its
period, state, journal, chart, rate, parameter, annex, and document-type inputs
remain unchanged. Account selection, balance formulas, SQL persistence, and
comparison with populated SQL results remain unverified.

The SQL menu maps `CTREGU02` to consultation and deletion of regularization
candidates. The `ctregu02` commands select by the recovered account, annex,
document type, and document number key, and emit candidate CSV to standard
output. Direct CLI regressions exercise consult, delete, and duplicate-key
rejection through the exact route. They verify that only the matching row is
selected or removed and that the input remains unchanged. Whether the legacy
screen resolves duplicate keys, exact grid fields and ordering, SQL persistence,
and comparison with populated SQL results remain unverified.

The SQL menu maps `CTREGU03` to the optional exchange-regularization print
report. `ctregu03 emitir` uses the candidate CSV and CTREGU04 voucher drafts,
applies the recovered account range and spacing/detail choices, and emits a
CSV workpaper for Typst. A direct CLI regression covers both currencies, both
spacing/detail choices, emitted account and document fields, separate MN/US
totals, and unchanged candidate/voucher inputs. It compiles the Typst report
and checks rendered text. SQL selection, exact printed layout, and populated
legacy comparison remain unverified.

The menu maps CTREGU04 to exchange-regularization voucher generation. Manual
§5.14.2 pp.179–180 and the recovered form describe posting to subjournal 55.
The `ctregu04 generar-asiento` route emits a selected-currency voucher, and
`generar-asientos` writes templates for candidate currencies with the manual's
US and MN voucher numbers. Direct CLI tests check source and offset lines and
fixed-destination consolidation. Currency selection from the complete journal,
legacy posting signs and aggregation, exact ordering, SQL/DBF persistence, and
populated legacy comparison remain unverified.

The SQL menu maps `CTCUEN05` to FASB 52 adjustment-account maintenance. The
`ctcuen05` route exposes the existing typed Table 58 configuration commands;
an exact-route CLI regression covers create, import, list, lookup, add, modify,
and delete. It checks Table 58 values, deleted-row and other-table filtering,
duplicate-key rejection, and unchanged input files. The supplied VB6 form uses
the identifier CTCUEP05 for the same title. The route does not add calculation
rules. SQL persistence, grid behavior, and populated-result parity remain
unverified.

The SQL menu's `CTCAMB01` route imports active rows from a CTCAMB export into the
shared rate catalog and exposes its maintenance commands under the legacy module
name. Import requires an explicit century prefix for the `YYMMDD` rate date.
The normalized catalog omits `XMNIMP`, `XMNIMP2`, and `XDATE`; optional
`--legacy-out` preserves those fields and the remaining source columns in a
separate CSV, including deleted rows. SQL storage and comparison with populated
SQL results remain open.

The SQL menu's `CTCAMB02` route applies a selected currency across an inclusive
day range within one month. It upserts one row per calendar date, using an exact rate when
available and otherwise carrying forward the most recent earlier catalog rate,
matching the recovered helper's missing-day behavior. The legacy form excludes
`UZ`; live SUNAT fetches, SQL storage, service messages, and comparison with
populated SQL results remain unported.

The SQL menu's `CTCAMB03` report selects the shared rates for a requested date,
and can filter by the recovered currency selector before it emits a Typst PDF.
Manual §4.4.2, p.67, documents a date-specific report with print, screen, and
save-as destinations. Omitted currency returns all matching rates. Exact SQL
selection, output columns, ordering, and printed layout remain unverified.

The recovered e-CONCAR PRO `CTGYP30` form groups CTCOST monthly net movements
by cost center or Table 04 title prefix, P&L format, and account prefix. The
`ctgyp30` command emits signed CSV subtotals and a Typst report for MN, US, and
terminal currency when the CTCOST export includes `CT_TEDEBE` and
`CT_TEHABER`. Those fields are absent from the supplied DBF schema. Exact
currency labeling, comparison with populated SQL results, and Excel output
parity remain open.

The SQL menu maps `CTGYP07` to the 12-month profit-and-loss comparison. Manual
§7.2.3, pp. 214–215, documents inclusive initial and final months, Function or
Nature, and 80- or 132-column output. The `ctgyp07` route emits monthly debit
and credit by account for Function/Table 11 or Nature/Table 13 in MN or US;
`ctgyp03` is a compatibility alias. Its CLI regression checks both statement
modes and currencies, the alias, finalized-voucher validation outside the
selected range, source preservation, and rendered report values. SQL
selection, rubric formulas, zero-line settings, sign and ordering behavior,
extended company-name parity, screen/text/spreadsheet output, and populated
legacy comparison remain unverified.

The recovered `CTGYP09` form title describes monthly and accumulated results by
line, while the SQL menu labels the module as annual analysis. Its form loads
line choices from type-`L` annexes and offers Table 62/64, detail/summary, and
consolidated options. The `ctgyp09 lineas` route lists type-`L` choices from
`ANEXOS.csv`. The `ctgyp09 movimientos` route filters CTCOST by exact
`CT_CENCOS`, selected `CT_FECPRO2`, and MN or US, then emits account debit and
credit values for the selected month, January through the selected month, or
both. Table mapping, summary and consolidated formulas, zero-rubro behavior,
SQL persistence, exact output layout, and populated legacy comparison remain
unverified.

The recovered `CTGYP10` form selects an `L` annex line and a Table 62 or 64
format. The `ctgyp10` command requires the selected line to exist in the
`ANEXOS.csv` type-`L` catalog, filters CTCOST by its matching center code, and
emits monthly account debit/credit totals for an explicit same-year range to
CSV and Typst. Table mapping, summary and consolidated rules, zero-rubro
behavior, SQL persistence, and legacy layout remain unverified.

The SQL menu maps `CTCOST13` to the single-month cost-element report. Its
`ctcost13` route selects voucher-date journal rows for one month and an
inclusive destination center-account range. It pairs each center account
(`DCUENTA`) with its source cost account (`DCTAORI`), keeps MN and US
debit/credit/net amounts separate, and renders CSV and Typst output. The route
interprets the range and two/three-digit selector as applying to center-account
codes and their prefixes. Period-field mapping, range target, prefix grouping,
net formulas, opening balances, consolidation, SQL persistence, and legacy
layout remain unverified.

The SQL menu maps `CTCHEQ01` to manual cheque entry (§5.9.1, p.145). Its
`ctcheq01 generar` route builds a bank credit line and counter-account lines,
checks the cheque number against the journal, applies selected-currency
conversion, and validates MN and US balances. A direct CLI regression checks
those postings, four-digit sequences, duplicate rejection, source preservation,
and the existing `comprobantes cheques generar` alias. The manual form does not
expose the Table 15 bank-document type required by the CSV workflow; exact
legacy mapping, cheque clearing and printing, SQL persistence, and
populated-result parity remain open.

The SQL menu maps `CTCHEQ08` to automatic cheque vouchers (§5.9.2, pp.149–151).
The exact `ctcheq08` route and grouped alias maintain Table 60 concepts and
generate a cheque voucher from selected concept codes. A direct CLI regression
checks account/side mapping, the Table 60 name fallback, MN/US amounts, route
equivalence, and unchanged source CSVs. Manual Table 60 key/account field
mapping, concept aggregation and ordering, rounding, SQL persistence, cheque
printing, and populated legacy comparison remain open.

The SQL menu maps `CTCHEQ02` to the issued-cheque report (§5.9.3, p.153). The
exact `ctcheq02` route filters inclusive cheque-date and bank-account ranges,
emits bank and currency totals, and suppresses concepts for recovered states E
and A. Direct CLI tests check selected rows and totals, and the PDF regression
checks selected values, order, and the visible partial-parity notice. State
meanings, legacy ordering, printed layout, and populated legacy comparison
remain open.

The SQL menu maps `CTCHEQ09` to the creditor cheque report (§5.9.4, p.154). The
exact route filters inclusive cheque-date and annex-key ranges, joins PCH rows
with annex names, excludes recovered one-character states E and A, and emits
cheque details plus per-annex and grand totals by currency. Direct CLI tests
check selected values, bounds, and totals; extracted PDF text checks the report
title, creditor values, amounts, and visible partial-parity notice. State
meanings, ordering, printed layout, SQL persistence, and populated legacy
comparison remain open.

The SQL menu maps `CTCHEQ10` to the cheque inquiry by bank account (§5.9.6,
p.157). Its exact route selects one account and emits the six recovered grid
fields: account code, cheque date, number, amount, payee, and state. The direct
CLI regression checks deleted-row filtering, blank dates, E/A state display,
catalog currency `XX` without conversion, source preservation, and empty output
for an unknown account. The Typst/PDF regression checks selected values, row
order, and the visible partial-parity notice. SQL tag ordering, blank-date
parity, and exact printed layout remain unverified.

The SQL menu maps `CTCHEQ05` to “Impresión Cheque-Voucher Manual,” but recovered
`frmCTCHEQ05.Form_Load` captions itself “Impresión Cheque-Voucher Formato” and
opens `FORMATC1`; manual §§5.9.5.1 and 5.9.5.3 describe separate manual and
custom-format workflows. The exact `ctcheq05` route currently selects a bank
cheque range and emits positioned rows from `FORMATC` controls as CSV/Typst,
with a UTF-8 text export. Direct CLI tests check values, unsupported controls,
printer density, source preservation, and invalid-output behavior; extracted
PDF text checks selected values, row order, and the visible partial-parity
notice. The menu/form/manual mapping, unsupported control meanings, SQL
persistence, exact geometry, and populated legacy comparison remain open.

The SQL menu names `CTCHEQ06` “Impresión Cheque-Voucher Formato,” while
`frmCTCHEQ06.Form_Load` captions itself “Imprimir Voucher Cheque Manual”;
manual §5.9.5.1 describes the manual voucher and §§5.9.5.2–5.9.5.3 separately
describe custom-format maintenance and printing. The exact `ctcheq06` route
selects an inclusive cheque range, joins PCH rows to journal vouchers and
annexes, and emits voucher details with currency totals. Direct CLI tests check
range bounds, linked rows, totals, and unchanged source files; required PDF text
checks cover voucher values, cheque order, and the visible partial notice.
Menu/form naming, cheque-state field mapping, SQL persistence, exact print
layout, and populated legacy comparison remain open.

The SQL menu's `CTCHEQ07` route exposes CSV bank-account maintenance from §4.8
and an explicit command to synchronize active bank codes, descriptions, and
currencies into type-0 annexes (pp.76–77). The synchronization is not part of
each CRUD command, does not process deletions, and does not provide SQL
persistence. Legacy interaction parity remains unverified.

The SQL menu's `CTTRAN01` route exposes transfer-table import and CSV
maintenance under the legacy module name. Manual §4.5, p.68, describes the
center, debit account, credit account, and factor fields. SQL persistence and
interactive form parity remain unported; posting and rounding parity remain
partial.

The SQL CTUTIL05 company-creation manual's option 1 shares the chart of
accounts and general tables with a common company and requires the same
exercise on both profiles (CTUTIL0501, §1.1.1, pp.6–7). `ctcias rutas` resolves
those two datasets through the final common company and its current-exercise
file when present; annexes and other catalogs remain company-specific. SQL
storage, interactive setup behavior, and comparison with populated legacy
companies remain unverified.

The SQL CTUTIL05 company-creation manual's option 4 uses the PCGE 2020 template
and recovers selected general tables from a model company, with optional annex
migration (CTUTIL0501, §§1.1.4 and 1.1.6, pp.18–23). `pcge2020_model` builds
that CSV workspace, overlays the recovered Table 02/06/07/26/42/55/58/93 rows,
copies available purchase/sales/honorarios catalogs, and optionally replaces
the template annex catalog with the model's. The manual's “and others” list is
not exhaustive; other table selections, bank-account creation, the exact SQL
table set, and populated SQL comparison remain open.

The SQL menu's CTUTIL10 update applies the reviewed CTUTIL22 map to
manifest-selected voucher and account-parameter fields in a company dataset.
Its `validar` command emits a partial migration plan. `aplicar` writes a mapped
copy and replaces the chart at the selected path. The full legacy DBF field set,
company-code restriction (0001–0005), common-company update order, companion
table ordering, and populated SQL comparison remain unverified.

The CTUTIL30 menu evidence conflicts on the target exercise. The SQL menu
snapshot labels it “Asiento de Apertura 2020 con equivalencia Cuentas del
2019” (`verification/sql-menu-modules.tsv:404`), while the recovered CTMENUW
form labels it “Asiento de apertura ejercicio 2027”
(`decompiled-clean/vb6/CTMENUW/forms/form-frmMENU.json:14231–14243`). The
`ctutil30` route applies an explicit account-equivalence CSV while generating
the opening entry. It can register MN and US in one voucher or in separate
currency vouchers through the shared voucher registration path. Direct CLI
tests assert the generated journal rows, pending state, numbering, and source
preservation. Exact accumulator selection, version-specific mapping behavior,
SQL persistence, and populated legacy comparison remain unverified.

The SQL menu's `CTTABE01` create and delete commands update the CTTABE header
and its Table 00 name row in a new output directory. Create preserves an
existing Table 00 row; delete removes it when present. The recovered form writes
the header and the Table 00 row in one operation when it creates a name. Effects
on entries in the selected table, SQL storage, and populated SQL comparison
remain unverified.

The recovered SQL menu's `CTBALH11` compares monthly account balances across up
to three years. The `ctbalh11` command reads normalized CTPLAN and CTBALH CSVs,
records January opening balances per year, and accepts year-tagged CTCOMC/CTCOMD
exports to reproduce the finalized December closing-voucher net. Its Typst
report marks the result partial. The recovered SQL sums `DMNIMPOR` for closing
net even in US mode. Exact dynamic columns, SQL collation, and populated result
comparison remain unverified.

The SQL menu's `CTMAYO01` exposes section 7.5.1's bimonetary ledger under the
legacy command name. It shares the `libro-mayor-bimoneda` CSV and Typst route,
which keeps MN and US amounts separate. Opening balances, signs, printed
columns, and populated SQL comparison remain unverified.

The SQL menu title maps CTMAYO02 to section 7.5.2's Libro Mayor. The native
`ctmayo02` report selects one currency, account range, and glosa, and uses the
selected year's subjournal `00` rows for account openings. Rows labeled `MN/US`
contribute selected-currency amounts. SQL selection, opening accumulation,
signs, and printed layout remain unverified.

The SQL menu title maps CTMAYO04 to the §7.5.6 account-digit ledger. The
`ctmayo04` route accepts an inclusive month range and selected currency,
reconstructs opening and monthly debit/credit balances, and reads selected
native amounts from either journal schema. The SQL form, opening accumulator,
row selection, signs, and printed layout remain unverified.

The SQL menu title maps CTMAYO03 to the §7.5.4 account-annex movement report.
The `ctmayo03` workpaper groups December movements by account and annex,
retains journal document fields, and fills separate MN/US amount columns from
either journal schema. SQL selection, opening balances, posting-state behavior,
signs, and printed layout remain unverified.

The SQL menu title maps CTMAYO05 to section 7.5.5's large-format ledger. The
native `ctmayo05` report selects a currency, account range, glosa mode, and
optional print date; rows labeled `MN/US` contribute the selected currency
columns. Exact SQL columns, ordering, date defaults, and printed layout remain
unverified.

The SQL menu's `CTMAYO07` form selects a currency, account endpoints, month
endpoints, glosa, and an optional print date. Its CLI filters the shared ledger
to the inclusive month range and emits CSV and Typst. The native opening uses
all selected-currency journal rows before the first month; rows labeled `MN/US`
contribute the selected currency's columns. The recovered opening calculation,
SQL accumulator use, ordering, and printed layout remain unverified.

The SQL form for `CTMAYO08` describes a movement listing without netting
account balances. The native command filters one currency and an inclusive
account/month range, preserves debit and credit on each movement, and emits
separate debit/credit totals. Rows labeled `MN/US` contribute the selected
currency fields. It emits no opening or net balance. The recovered query,
opening treatment, accumulator use, ordering, printed layout, and populated SQL
comparison remain unverified.

Manual §8.5.4 p.423 maps `CTCUEN04` to the annual month-by-account report. The
exact `ctcuen04` CLI test checks currency, inclusive account and month ranges,
opening and monthly balances, source preservation, and rendered Typst text.
The route validates the complete journal against the chart before applying
report filters. It uses journal dates and subjournal 00 as opening. Other
opening-journal rules, status filtering, exact printed layout, and populated
legacy comparison remain unverified.

The recovered `CTMAYO06` form selects a month, currency, inclusive account
range, class-separated sheets, standard or 6.1 heading mode, and one- or
two-line spacing. The native `ctmayo06` route aggregates validated journal
activity from January through the selected month by account, and groups by the
chart type when class sheets are enabled. Rows labeled `MN/US` contribute the
selected currency fields. The SQL accumulator, class mapping, heading fields,
printed layout, and comparison with populated results remain unverified.

The recovered `CTDIAR05` form selects a month, currency, inclusive subjournal
range, account digits 2, 3, or 12, standard or 5.1 headings, and optional
separate sheets by subjournal. The native route filters that month's journal
rows and groups debit and credit by subjournal and account prefix, emitting
CSV and Typst output. It uses journal `date`; the legacy date field, SQL query
and collation, accumulator, heading fields, ordering, and printed layout remain
unverified. The form's subjournal-sheet option is screen-only; the Typst report
interprets it as page breaks.

The recovered `CTMAYO43` form selects currency, month range, glosa, order
accounts, and additional fields from `CTMAYO44`. Its native route filters the
shared ledger to one currency and an inclusive month range, and emits ordered
selected columns to CSV and Typst. Rows labeled `MN/US` contribute the selected
currency fields. It includes or omits chart rows of type `O` from the explicit
checkbox value. `CTMAYO44` exposes the native field catalog and copy-on-write
configuration commands. The exact SQL query, field mapping, saved defaults,
ordering, opening treatment, and printed layout remain unverified.

The recovered CTLOGC01 menu inquiry reads normalized deletion-log rows with the
13 `LG_*` fields and exports its 11 grid columns as CSV. It filters the voucher
date month, subjournal, and voucher, then orders by the recovered item,
subjournal, and voucher index. User-name resolution, wildcard matching,
interactive pagination, and populated-result comparison remain unverified. The
same CLI also filters CTELIM01's native seven-column audit CSV so deletion
history produced by the replacement is queryable.

The recovered SQL menu maps CTGYP02, “Historico/Ajustado,” to the existing
historical and adjusted profit-and-loss workpaper. The `ctgyp02` route with
the `historico-ajustado` subcommand uses the same CSV and Typst contract. Its
adjustment calculation, net rubric formula, exact account selection, SQL
persistence, and legacy layout remain unverified.

The recovered SQL menu maps CTGYP11 to “Por Linea de Venta.” Its `ctgyp11`
route requires the selected line to exist in the `ANEXOS.csv` type-`L` catalog,
then reads CTCOST for the selected line, currency, and year-to-month cutoff and
emits monthly debit and credit by account through CSV and Typst. The recovered
form also has CBA modes and Table 22/24 choices. Those calculations, summary
modes, SQL persistence, and printed layout remain unverified.

The 12-form probe set has a Rust path for every observed form. CTMOVI02 reuses
the voucher inquiry; CTTABL01, CTPRXM, CTMOVI61, CTMOVI62, CTTRI01, CTMAYO40,
CTDOCU30, CTBALC01, CTBALA07, CTGYP70, and CTFOES02 have SQL-specific
commands. Separately, CTBALC13, CTBALC14, and CTBALC18 have SQL-specific
annex/document-detail commands. CTBALC16 has a SQL-specific voucher-detail
command, and CTBALC17 reads its selected line detail.
Each of these workflows remains partial. For CTMOVI02, the
[`consulta-sql` regression](../tests/ctmovi02.rs) matches the visible
fields of the seeded voucher in the legacy month-00 inquiry with all
statuses and no document filter.

The recovered SQL `frmCTCONC10` form selects a statement file and offers the
`Consolidar ITF` checkbox. The `ctconc10 importar` command passes normalized
CSV rows through the shared CTFOES02 importer. BBVA raw-file mapping, the
checkbox's initial value, SQL persistence, and populated-result parity remain
unverified.

The recovered SQL `frmCTBCP10` form also selects a statement file and offers
the `Consolidar ITF` checkbox. The `ctbcp10 importar` command passes normalized
CSV rows through the typed CTFOES02 import contract. BCP raw-file mapping,
checkbox default, SQL persistence, and populated-result parity remain
unverified.

The recovered SQL `frmCTCIBK10` form selects a statement file and offers the
`Consolidar ITF` checkbox. The `ctcibk10 importar` command passes normalized
CSV rows through the shared CTFOES02 import contract. Citibank raw-file
mapping, checkbox default, SQL persistence, and populated-result parity remain
unverified.

The recovered `frmCTCONP02` form reads `CL_CONNRO` for the locked next number
and maps seven `CO_*` expressions into its grid in the recovered order. The
`ctconp02 consultar` CLI accepts a one-row next-number CSV and a control-history
CSV, then emits tagged `NEXT` and `HISTORY` CSV rows. A public CLI regression
asserts the field values and filtering while preserving both inputs. The SQL
search semantics, result ordering, native DBF-to-CSV mapping, and
populated-result parity remain unverified.

The recovered SQL `frmCTCONP03` form has a movement grid and consultation,
search, and modify controls. `ctconp03 corregir` uses the shared accumulated
movement correction and emits the changed movement CSV. SQL selection, grid
fields/order, persistence, exact screen behavior, and populated-result parity
remain unverified.

`sql-coverage.csv` tracks the probe set and these separately recovered
workflows. Probe evidence is in the supplied Concar folder under
`verification/step10-sql-workflows/`; those screenshots and logs are not copied
into this repository. The supplied SQL backup has no populated CTMOVI40
interface rows suitable for a result comparison.

The recovered SQL form CTCOST90 now has a CSV/Typst route for its CTCOMD to
CTPLAN and CTTABL joins, inclusive center and voucher-date ranges, Table 13/23
rubric choice, two grouping orders, and signed subtotals. The SQL query's exact
server behavior, populated-result comparison, and original PRN/Excel layout
remain unverified; see `sql-coverage.csv` for the feature record.

The SQL menu names the PLE 5.2 sales-register exports `CTPLE514` and
`CTPLE515`. The `ctple514` and `ctple515` routes use the existing CSV and Typst
workflows for PLE 14.1 and simplified PLE 14.2. SQL data loading and persistence
remain unverified; supported fields and export limits are documented in the
[sales-book workflow](workflows.md#generate-ple-141-and-142-sales-files).
`CTPLEC11` uses `ctplec11` for the 34-field PLE 4.0 14.1 format documented in
SUNAT Resolution 361-2015, Annex 1. It merges ICBPER and other taxes in field
23; SQL loading, selection, and populated-result parity remain unverified.

The SQL menu entry `CTPLE551` routes to the official PLE 5.1 Diario exporter
through `ctple551`. It shares the `ctple51` CSV inputs and output checks. SQL
menu selection, persistence, and populated SQL comparison remain unverified.
`CTPLEC51` uses `ctplec51` for the PLE 4.0 schema and rejects voucher maps with
`structured_cuo`. `CTPLE552` similarly routes PLE 5.2 Diario Simplificado
through `ctple552` and the `ctple52` exporter. `CTPLEC52` uses `ctplec52` for
PLE 4.0 and rejects `structured_cuo`.
`CTPLE561` and `CTPLEC61` expose the PLE 5.0 and 4.0 Libro Mayor export through
the existing `ctple61` writer.
`CTPLE553` and `CTPLE562` expose cash-and-bank variants for PLE 5.1 and 6.1.
They select rows whose ledger account appears in the bank-account CSV. That
selection is an interim interpretation of the menu titles; the legacy rule
and populated SQL comparison remain unverified.

`CTPLE531` and `CTPLM531` are the recovered SQL menu names for Diario/Mayor
omission records. Both now expose the existing partial CSV register through
`ctple531` and `ctplm531`. The menu label is shared; SQL persistence and legacy
selection behavior remain unverified.
`CTPLEA11` exposes the common omission fields through `ctplea11` in a separate
CSV file. Its book-specific fields, selection, and SQL persistence are not
recovered.

The SQL menu's `CTPLEC01` and `CTPLE501` sales-addition maintenance entries
route through `ctplec01` and `ctple501` to the canonical CSV store shared with
`ctcpl510`. `CTPLEC03` and `CTPLE503` similarly route purchase corrections
through `ctplec03` and `ctple503` to `ctcpl530`. These paths cover the native
CSV maintenance operations; version-specific SQL field rules, persistence,
and populated comparisons remain unverified.

`CTLIB581` maps the SQL menu's 8.1 PLE 5.2 purchase export to `ctlib581`, which
shares the partial 42-field generator in `ctcpl533`. CSV archive loading,
legacy selection details, SQL persistence, and populated comparisons remain
unverified.

`CTPLEC33` routes the SQL menu's 8.1 PLE 4.0 export through `ctplec33`. It
emits the 41-field structure from SUNAT Resolution 361-2015, Annex 2, section
8.1; field 22 combines ICBPER and other taxes, and field 40 carries the payment
method indicator. SQL loading, selection details, and populated-result parity
remain unverified; see `sql-coverage.csv`.

`CTLIB582` maps the SQL menu's simplified PLE 8.3 purchase export to `ctlib582`
and the existing partial CTCPL534 writer. The route fixes the format to 8.3
and requires an explicit tax regime; the legacy regime default, SQL selection,
persistence, and populated comparison remain unverified.

The SQL menu maps `CTFASB01` to FASB 52 adjustment calculation and `CTFASB04`
to automatic voucher generation. Their routes use the existing CSV candidate,
draft, and registration workflows. Public-route tests exercise both exact
`ctfasb04` generation commands and verify their generated and registered output.
SQL persistence and legacy calculation and posting parity remain unverified.

The SQL menu maps `CTFASB02` to `Consulta Ajuste`; its form caption is
`Consulta/Elimina Ajuste FASB52 - CTFASB02`. The exact `ctfasb02` CLI projects
the compact grid with currency-selected balances, exports one full candidate
row, and emits a CSV without a selected row for deletion. Public route tests
check MN and US balance projections, selected values, source preservation, and
invalid currency rejection. The native path consumes generated candidate CSV
data, not the full three-table DBF screen. SQL persistence, exact DBF key and
selection behavior, extra detail fields, and populated legacy comparison
remain unverified.

The SQL menu maps `CTFASB03` to `Impresión Ajuste`; the recovered form caption
is `Reporte Ajuste FASB52 - CTFASB03`, and its controls expose an account range
and report spacing. The exact `ctfasb03` route filters generated candidate CSV
rows by the inclusive account range, groups by account and annex, and emits
detail, subtotal, and grand-total rows. Public route tests check MN/US amounts,
bounds without matching candidate rows, range exclusion, invalid ranges and
spacing, and Typst output for both spacing choices. Spacing defaults to `1`,
matching the form; the CLI requires explicit account bounds and does not
reproduce their dynamic form defaults. The input is generated candidate CSV,
not the full legacy DBF result. SQL selection, legacy calculations, exact
printed layout, and populated-result parity remain unverified.

The SQL menu's `CTCOST28` form exposes a monthly annex-rubric-account report
with currency, cost-center range, optional annex type/code range, and detailed
or rubric-summary modes. `ctcost28` writes a CSV workpaper and Typst report.
The form does not identify its date basis, so the command requires voucher or
document date explicitly. SQL row selection, summary grouping, signs, ordering,
and printed layout remain unverified; see
the [CTCOST28 workflow](workflows.md#emit-the-sql-menus-monthly-annex-rubric-account-report).

The SQL menu maps CTPBIS01 to the PLE 5.0 account goods/services default
workflow. The public route filters and lists account settings, assigns codes
1–5 or no default to an analytical account, and supports a bulk update by
prefix and current value. Deleted chart rows are excluded; title accounts
reject assignment. The `goods_services_type` default maps legacy `PVGLODET`
and can supply missing PLE 8.1/8.2 metadata through CTCPL533. SQL persistence,
catalog meanings, mixed-account resolution, exact screen behavior, and
populated comparison remain open.

The SQL menu maps CTPLEX01 to the external chart catalog workflow. The public command imports active EX_CUENTA, EX_DESCRI, and EX_VTIPCTA rows, normalizes them to code, description, and account_type, and supports list, lookup, add, modify, and delete. It feeds CTPLEX03 and the company's legacy_PCTAEXT chart references. A direct CLI regression covers the legacy route and source preservation. Exact screen validation, SQL persistence, and populated comparison remain open.

The recovered SQL menu lists CTUTIL07 as Migración Vouchers con Cuenta
Exterior, while the recovered menu form caption calls it Migración de Cuentas a
otra Compañía. The exact `ctutil07 preparar` route reads `legacy_PCTAEXT`, maps
selected-month voucher details to active target accounts, and merges missing
annex keys. Its direct CLI regression verifies account remapping, selected
month output despite later-year voucher-number reuse, annex results, and input
preservation. The menu/form title mapping remains unresolved. SQL persistence,
exact form behavior, and populated legacy comparison remain unverified.

The recovered SQL menu lists CTINTE03 as Consolidación Empresas Comunes. Its
exact `ctinte03 consolidar` route copies selected-month voucher details and
states from common-chart company datasets, applies explicit target voucher
keys, and rehashes finalized vouchers after remapping. Direct CLI regressions
cover the menu route and ensure reused voucher numbers in later years do not
block the requested month. No processing handler or populated legacy output
was recovered; SQL persistence, target numbering, collision rules, and exact
selection and metadata parity remain unverified.

The recovered SQL menu lists CTINTE04 as Consolidación Empresas Independientes.
Its exact `ctinte04 consolidar` route applies validated CTUTIL22 account
equivalences before the shared selected-month voucher merge. Direct CLI
regressions cover the legacy route, account remapping, reused voucher numbers
across years, and source preservation. No processing handler or populated
legacy output was recovered; reference-catalog conversion, SQL persistence,
target numbering, collision rules, and exact selection and metadata parity
remain unverified.
