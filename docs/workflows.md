# Workflows

Create a chart of accounts as CSV with columns `code,name,type`. Account codes
contain one to eight digits. Account type is `A`, `P`, `G`, `V`, `O`, `M`, or
`X`; `X` is a title account and cannot receive journal entries. Type `M` is
accepted in generic chart and voucher workflows.
Its classification in type-specific reports remains unresolved. Optional
columns configure `requires_cost_center`
(`true`/`false`), `registration_mode` (`M`/`A`), `debit_destination`,
`credit_destination`, `status` (`A`/`V`), `balance_level`, `annex_type`,
`reference_annex_type`,
`requires_document_reference`, `requires_due_date`,
`requires_document_reference_2`, `reference_currency`, `bank_reconciliation`,
`requires_area`, `inflation_adjustment`,
`balance_sheet_format`, `income_function_format`, `income_nature_format`,
`cost_format`, `alternate_income_expenses_format`, `alternate_costs_format`,
`alternate_balance_sheet_format`, `alternate_income_function_format`,
`alternate_income_nature_format`, `requires_payment_method`,
`goods_services_type`, and `tax_rate_type`. The reference switches, bank
reconciliation, area, inflation adjustment, and payment-method requirement use
`S` or `N`; tax rate type is `1` or `2`; balance level is `1`, `2`, or `3`;
currency is `MN` or `US`. Use an empty value for an unset field. Missing
posting settings default to `false`, `M`, and no destination.

The shared account-name, settings, area, and honorarios lookups ignore rows
marked `_deleted=true` when that column is present. Other marker values are
invalid.

`status` follows Table 18: `V` is vigente and `A` is anulada. Charts without a
`status` column treat accounts as vigente. The importer preserves blank legacy
statuses. Set a status with:

```sh
contable plan-cuentas configurar-estado accounts.csv 401001 A \
  > accounts-updated.csv
```

New voucher lines cannot use an account marked `A`; finalization rejects a
pending voucher if its account is annulled. Existing journal rows stay valid.
Blank legacy statuses remain admissible. The supplied chart has no annulled
accounts, so legacy account-picker behavior for `A` remains unverified.

Import an exported Concar chart with `contable import-accounts`. The importer
maps `PVCENCOS` to `requires_cost_center`, `PVREGCTA` to `registration_mode`,
`PCTACAR` and `PCTAABO` to
`debit_destination` and `credit_destination`, `PVNIVEL`, `PVANEXO`, `PVANEXO2`,
`PVDOCREF`, `PVFECVEN`, `PVDOCRE2`, `PMONREF`, `PVCONBAN`, `PVAREA`,
`PVCTAAJU`, `PFORBAL`, `PFORGYP`, `PFORGNA`, `PFORRE1`, `PFOR01`, `PFOR02`,
`PFOR03`, `PFOR04`, `PFOR05`, `PTASA`, `PVMEDPAG`, and `PESTADO` to native
columns. `PESTADO` maps to `status`; blank legacy values stay blank.
Legacy `PTASA=0` means no tax rate and imports as a blank `tax_rate_type`.
`PFOR03`–`PFOR05` map to alternate balance, income-by-function, and
income-by-nature formats, checked against Tables 20, 21, and 23 when configured.
`PVGLODET` maps to `goods_services_type` for the PLE purchase classification.
The importer preserves other source fields with a `legacy_` prefix and keeps
blank or incomplete historical settings; it does not fill missing annex types
in accounts whose balance level is 2 or 3.
Voucher validation requires document references for balance-level-3 accounts,
even when an imported legacy `requires_document_reference` value is blank. The
manual makes that reference mandatory for level 3.
New voucher lines and automatically generated consolidation lines for level-2
or level-3 accounts require an annex code, and those accounts require an
`annex_type` setting. A legacy chart with that setting missing remains
importable, but the account cannot be used for a new entry until configured.
This check does not retroactively require the missing setting on existing
journal rows. A reference annex remains optional; when supplied, it must match
the account's `reference_annex_type` and annex catalog.

Maintain the PLE goods/services default for each analytical account with
CTPBIS01:

```sh
contable ctpbis01 listar accounts.csv 60 1 > configured-goods-services.csv
contable ctpbis01 listar accounts.csv - TODOS > all-accounts.csv
contable ctpbis01 asignar accounts.csv 601001 1 > accounts-updated.csv
contable ctpbis01 asignar accounts.csv 601001 NINGUNO > accounts-updated.csv
contable ctpbis01 masivo accounts.csv 60 TODOS 1 > accounts-updated.csv
```

The account prefix `-` selects all codes. A type filter of `TODOS` includes
configured and unconfigured accounts; `NINGUNO` selects unconfigured accounts.
Bulk assignment updates matching analytical accounts and skips title and
deleted rows. `NINGUNO` clears an assignment. `goods_services_type` accepts a
code from 1 through 5, matching the values accepted by the CTCPL533 PLE 8.1
metadata reader. The legacy menu's exact code catalog and validation remain
unverified. This workflow stores the setting in `accounts.csv`; CTCPL533 can
use it as a default when given the matching purchase journal and chart.
Explicit metadata still takes precedence. Exact legacy screen and save
behavior remain unverified.

Import the annex types from Table 07 and annex identities from the exported
`CTG` and `CAN` tables. Add Table `CAO` when a workflow needs complementary
personal identity data:

```csv
code,name
```

```sh
contable export cp1252 /data/CTG01.DBF > CTG.csv
contable anexos tipos importar CTG.csv > annex-types.csv
contable export cp1252 /data/CAN01.DBF > CAN.csv
contable export cp1252 /data/CAO01.DBF > CAO.csv
contable export cp1252 /data/PENSION-PROFILE.DBF > pension-profiles.csv
contable anexos importar CAN.csv annex-types.csv --complementary CAO.csv \
  --pension-profile pension-profiles.csv > annexes.csv
```

The pension-profile export is optional. If present, it contains the active
`AVANEXO`, `ACODANE`, `ACODAFP`, `ATCOMAFP`, and `ACUSPP` fields from the
legacy annex-keyed pension table. Replace `PENSION-PROFILE.DBF` with that
company's actual DBF filename. The importer maps commission codes `01` and
`02` to `MIXTA` and `FLUJO`; a blank commission with an institution maps to
ONP. CAO's `AFNACI` date is normalized to `YYYY-MM-DD`. A profile row without
a matching active CAN annex is an error. When the legacy pension table is
absent, maintain those fields with `anexos pensiones modificar`.

Table 07 import keeps active rows where `TCOD=07`. Its blank code represents
`SIN ANEXO` and cannot be assigned to an annex record. Add a new type with
`contable anexos tipos agregar annex-types.csv CODE NAME > annex-types-new.csv`.
For a new native dataset without a legacy Table 07 export, initialize an empty
`code,name` catalog with `contable anexos tipos crear > annex-types.csv`. This
is a native setup convenience; the manual does not document an empty-catalog
operation. The manual says not to modify existing types; native type editing
and deletion are not implemented.

Import area and area-group catalogs from Table General:

```sh
contable areas importar CTG.csv > areas.csv
contable areas grupos importar CTG.csv > area-groups.csv
```

For a native dataset without a `CTG` export, create header-only catalogs with
`contable areas crear > areas.csv`. This setup convenience does not import or
infer legacy Table 26 values. Group assignment still requires an imported
Table 91 catalog.

The Table 26 importer separates the final three-character Table 91 key from
the fixed-width area description when it matches an imported group. Maintain an
area's group through its Table 26 entry:

```sh
contable areas asignar-grupo areas.csv area-groups.csv 003 101 > areas-grouped.csv
contable areas asignar-grupo areas-grouped.csv area-groups.csv 003 - > areas-ungrouped.csv
```

`-` clears the assignment. Table 91 is read-only in the legacy manual, so its
native command only imports the catalog. Continue maintaining areas from Table 26:

```sh
contable areas listar areas.csv [QUERY]
contable areas agregar areas.csv 003 "Administración" > areas-new.csv
contable areas modificar areas-new.csv 003 "Operaciones" > areas-updated.csv
contable areas eliminar areas-updated.csv journal.csv 003 > areas-deleted.csv
```

Area catalogs use `code,name,group_code`; the read and report commands also
accept the earlier two-column `code,name` format. `group_code` is empty for an
unassigned area. Area codes contain one to three ASCII letters or digits,
matching the Table 26 key length, and names contain at most 60 characters. Add
creates an unassigned area, while modify preserves its group. Group assignment
requires a code present in the imported Table 91 catalog. Area codes are used by
the journal `area` field and the cost-by-area reports. Deletion checks active
rows in the supplied journal for area references; `_deleted=true` rows are
ignored, a missing marker means every row is active, and invalid marker values
are errors. Combine all relevant years in that file.
The Table 91 labels and Table 26 links are now represented.

Maintain cash-flow rubrics with CTFLUJ01 and assign their areas with CTFLUJ02:

```sh
contable ctfluj01 actividades importar CTG.csv > cashflow-activities.csv
contable ctfluj01 rubros importar rubrics-legacy.csv rubric-areas-legacy.csv \
  cashflow-activities.csv areas.csv > cashflow.csv
contable ctfluj01 rubros listar cashflow.csv cashflow-activities.csv codigo
contable ctfluj01 rubros agregar cashflow.csv cashflow-activities.csv \
  1101 "Caja y Bancos" P + > cashflow-new.csv
contable ctfluj01 rubros modificar cashflow-new.csv cashflow-activities.csv \
  1101 "Caja y bancos" P + > cashflow-updated.csv
contable ctfluj01 rubros consultar cashflow-updated.csv \
  cashflow-activities.csv 1101
contable ctfluj01 rubros listar cashflow-updated.csv \
  cashflow-activities.csv descripcion banco
contable ctfluj02 areas asignar cashflow-new.csv areas.csv 1101 001 \
  > cashflow-area.csv
contable ctfluj02 areas modificar cashflow-area.csv areas.csv 1101 001 \
  "Caja y bancos operativos" > cashflow-area-updated.csv
contable ctfluj02 areas listar cashflow-area-updated.csv 1101
contable ctfluj02 areas eliminar cashflow-area-updated.csv 1101 001 \
  > cashflow-area-deleted.csv
contable ctfluj01 rubros eliminar cashflow-area-deleted.csv 1101 \
  > cashflow-deleted.csv
```

CTFLUJ01 imports active Table 27 entries from the Table General export. Its
rubric import reads the recovered `FE_CCODRUB`, `FE_CNOMRUB`, `FE_CTIPACT`,
and `FE_CSIGNO` fields, plus `FA_CCODRUB` and `FA_CCODARE` from the area
assignment export. The native `cashflow.csv` stores rubric and area records;
deleting a rubric removes its area assignments in the same output. Rubrics
require a Table 27 activity and a `+` income or `-` expense sign. Codes ending
in `00` are titles and codes ending in `99` are totals; the manual says neither
type should have areas. The manual also reserves 2001, 2101B, and 2101G as
no-area lines for the total, opening cash, and inflation adjustment. Those
special codes may omit a Table 27 activity. The recovered CTFLUJ03 code checks
2201G for the inflation adjustment while the manual names 2101G; both codes
are kept as no-area special rows until a populated legacy example settles the
difference. CTFLUJ01 can list by code or description and search by rubric or
area text.

CTFLUJ02 validates an assigned area against the imported Table 26 catalog and
uses its name as the initial description. The description can then be edited.
The recovered legacy area-assignment record contains the rubric and area
codes, so import initializes descriptions from Table 26; edits made only in the
legacy screen cannot be recovered from those fields.

## Emit CTAREA04 cash-flow movements

Generate the monthly movement workpaper for chart account 104, then render it
with Typst:

```sh
contable ctarea04 JOURNAL.csv ACCOUNTS.csv 2025-01 2025-12 MN > ctarea04.csv
typst compile --root . --input data=../ctarea04.csv \
  reports/ctarea04.typ ctarea04.pdf
```

The month range is inclusive. The report filters on the journal's
`document_date` and selected `MN` or `US` currency. It writes debit, credit,
monthly net movement, and a running net that starts at the first selected
month. The Typst report marks the result partial. The recovered report also
shows a projected quota and classifies ordinary and extraordinary income and
expense; those formulas and source mappings are not recovered.

The 2023 sample menu assigns CTAREA04 to the area-account summary now exposed
as CTAREA08. The recovered 2027 menu assigns CTAREA04 to this cash-flow report.
Use the `resumen` subcommand for the 2023 area-account report; the direct form
selects the recovered 2027 cash-flow report:

```sh
contable ctarea04 resumen JOURNAL.csv ACCOUNTS.csv AREAS.csv \
  2025-01-01 2025-03-31 001 099 MN > ctarea08.csv
typst compile --root . --input data=../ctarea08.csv \
  reports/ctarea08.typ ctarea08.pdf
```

## Emit the cash-flow report

Emit the CTFLUJ03 report as a CSV workpaper, then render it with Typst:

```sh
contable ctfluj03 STATES.csv JOURNAL.csv ACCOUNTS.csv - - - \
  cashflow.csv cashflow-activities.csv \
  2025-12 MN conasev acumulado "Company S.A." "Company Completo S.A." S S \
  > ctfluj03.csv
typst compile --input data=ctfluj03.csv reports/ctfluj03.typ ctfluj03.pdf
```

The report validates vouchers through the selected month and groups journal
lines by the account's `PVAREA` setting and its configured rubric-area links.
`mes` selects only the requested month; `acumulado` selects January through
that month. It filters by currency and records the selected report format,
company-name options, and rubric-code option in the workpaper. Both format
choices currently use the same interim Typst layout. The report shows gross
debit and credit by rubric and activity. The report requires Table 27
activities P, V, and F. Rubrics ending in `00` are headings; rubrics ending in
`99` show gross totals for matching detail rubrics. Rubric `2001` shows the
combined gross debit and credit totals for activities P, V, and F.

`2101B` reads January 1 opening-subjournal rows for chart accounts assigned to
Table 10 format `1101`. `2101G` reads selected-period movements from Table 11
function-format `1625` accounts of type `G`; `mes` uses the selected month and
`acumulado` uses January through that month. The REI calculation excludes the
January 1 opening-subjournal row, matching the CTGYP07 function-report path.
The report keeps debit and credit separate. Net-cash signs, the recovered
`2201G` alias, and the specific CONASEV/3.18 layouts remain unverified. The
Typst output marks these limits and does not claim full legacy calculation or
layout parity.

## List saved reports

List supported report files in one directory:

```sh
contable reportes historial ./reports > report-history.csv
```

The CSV contains each direct `.csv`, `.pdf`, and `.typ` file's name, path,
format, and size. The command sorts by filename and does not recurse into
subdirectories. Open the PDF or compile the Typst source with Typst. The legacy
file dialog and print action are not reproduced.

## Maintain equity statement items

Create the CSV table or import the converted CTPATN01 fields:

```sh
contable ctpatn01 crear > equity-items.csv
contable ctpatn01 importar CTPATN01.csv accounts.csv > equity-items.csv
contable ctpatn01 agregar equity-items.csv accounts.csv 01 \
  "Capital social" 50101 > equity-items-new.csv
contable ctpatn01 modificar equity-items-new.csv accounts.csv 01 50101 \
  "Capital emitido" 50102 > equity-items-updated.csv
contable ctpatn01 eliminar equity-items-updated.csv 01 50102 \
  > equity-items-deleted.csv
contable ctpatn01 consultar equity-items-new.csv 01
contable ctpatn01 listar equity-items-new.csv capital
```

The native CSV stores `rubric_code`, `description`, and `account_code`, plus
the imported `created_on`, `modified_on`, `created_by`, and `modified_by`
values. The recovered fields are `CN_CCODRUB` (12 characters), `CN_CCTAPAT`
(8), and `CN_CDESRUB` (50). Import reads them and the four audit fields from
the legacy table, then skips deleted rows. The recovered index key is the
rubric/account pair, so a rubric can map to several accounts. The chart account
must be active, belong to element 5, and use `annex_type=N` when adding, editing,
or importing a row. This applies the same account precondition as the equity
movement report. The manual recommends sequential rubric codes but does not
require them. New or edited rows do not receive user
audit stamps because the portable CLI has no legacy user identity.

## Report equity statement movements

After preparing `equity-items.csv` with `ctpatn01`, emit the partial workpaper:

```sh
contable export cp1252 /data/CTG01.DBF > general-tables.csv
contable parametros-generales configurar general-tables.csv PUANEPAT N \
  > general-tables-patrimony.csv
contable ctpatn03 states.csv journal.csv accounts.csv cost-centers.csv \
  annexes.csv document-types.csv equity-items.csv general-tables-patrimony.csv \
  2025-12 MN conasev \
  "Example Company" - N > equity-workpaper.csv
typst compile --root . --input data=../equity-workpaper.csv \
  reports/ctpatn03.typ equity-workpaper.pdf
```

Pass `-` for cost centers or document types only when the journal does not use
those references. The exported general-table CSV must contain active Table 93
setting `PUANEPAT` with value `N`; the report rejects a missing or different
value. Supply `annexes.csv`; the report requires active type N patrimonial
annexes and accounts in element 5 configured with annex type N. Use `MN` or
`US`, `conasev` or `3.19`, and `S` or `N` for the extended company name option.
The report validates vouchers through the selected cutoff, then emits gross
debit and credit totals by configured rubric, active type N annex, and mapped
account for the selected currency, including zero-movement rows for the
cross-product of active annexes and mappings. This selection is a native
interim choice. It assumes a calendar-year start and preserves the format
selection in the CSV. The formula for net changes, opening and closing
balances, fiscal-year boundaries, legacy selection rules, and format-specific
layouts remain unknown; the Typst output labels these results partial.

CTAREA01 reports gross debit and credit movements by area. It requires the
chart and filters the journal to accounts whose `requires_area` setting is
`S`, matching the recovered handler's `PVAREA=S` selection. It also requires
`document_date`, the native CSV field for recovered `DFECCOM2`. The
income/expense sign formula and screen behavior remain open. All CTAREA journal
workpapers skip rows marked `_deleted=true`.

CTAREA01–08 accept either `currency,amount` or
`mn_amount,us_amount` journal fields. Each report emits the selected currency;
the dual-currency path reads that currency's stored amount without converting
it.

Summarize area movements for an inclusive date range:

```sh
contable ctarea01 journal.csv areas.csv 2025-01-01 2025-03-31 MN \
  --accounts accounts.csv \
  > area-summary.csv
typst compile --root / --input data=/path/to/area-summary.csv \
  reports/ctarea01.typ area-summary.pdf
```

The report selects journal rows by `document_date`, matching the recovered
`DFECCOM2` filter, and requires `--accounts` so it can restrict rows to chart
accounts with `requires_area=S`, the CSV form of legacy `PVAREA=S`. It skips
unassigned-area rows and reports totals for every configured area plus a grand
total. It classifies debit as income and credit as expense, then calculates
net as income minus expense, following the recovered CTAREA05 area-report
mapping. The CSV retains debit and credit columns and adds income, expense, and
net columns. It does not convert currencies or filter on consolidation status.
Exact CTAREA01 totals and printed layout remain unverified without a populated
legacy comparison.

Summarize account movements by area for a date range and area range:

```sh
contable ctarea08 journal.csv accounts.csv areas.csv \
  2025-01-01 2025-03-31 001 099 MN > area-account-summary.csv
typst compile --root / --input data=/path/to/area-account-summary.csv \
  reports/ctarea08.typ area-account-summary.pdf
```

The report filters by `document_date` (`DFECCOM2`), area code, and currency,
then totals each account/area pair and emits area and grand totals. It keeps
debit and credit separate and does not convert currencies or filter on
consolidation status.
The recovered 2027 menu names this workflow CTAREA08; the supplied 2023 menu
uses CTAREA04 for its area-account entry. The account ordering, legacy signs,
status filtering, and report layout remain unverified.

List area account movements with CTAREA06:

```sh
contable ctarea06 states.csv journal.csv accounts.csv areas.csv annexes.csv \
  2024-02-01 2024-02-28 MN 001 099 area-cuenta-anexo ambas \
  > area-account-statement.csv
typst compile --root / --input data=/path/to/area-account-statement.csv \
  reports/ctarea06.typ area-account-statement.pdf
```

The journal must include `document_date`. The statement filters by its
inclusive range, matching the recovered `DFECCOM2` selector, plus the selected
currency and inclusive area range. It includes journal rows for accounts marked
as requiring an area and supports the manual's three subtotal groups and three
glosa choices. Its range balance starts at zero. The manual does not specify
opening balance, signs, sort order, or exact subtotal calculations, so those
remain unverified.

List pending documents by area with CTAREA07:

```sh
contable ctarea07 states.csv journal.csv accounts.csv areas.csv annexes.csv \
  document-types.csv 2024-02-01 2024-02-28 MN 001 099 \
  area-cuenta-anexo ambas - --annex-type C --account-range 101 799 \
  --exercise 2024 \
  > pending-by-area.csv
typst compile --root / --input data=pending-by-area.csv \
  reports/ctarea07.typ pending-by-area.pdf
```

The manual screenshot gives subtotal choices `area-cuenta-anexo`,
`area-cuenta`, and `area-anexo`, and glosa choices `principal`, `movimientos`,
and `ambas`. The report selects MN or US and inclusive area, annex-type, and
account-code ranges. `--annex-type -` includes every type; `--account-range - -`
includes every account. It computes balance-level-3 document balances from
finalized journal rows through the final date. Rows in the date range use
voucher dates; an opening balance before the start date carries into each
document's running balance. Principal glosa comes from voucher descriptions in
`states.csv`; movement glosa comes from journal memos. `-` means no cost-center
catalog is needed. `--exercise YYYY` requires both selected dates to fall in
that year. Earlier finalized entries still contribute to each opening balance.
This is a native interpretation of the exercise field recovered from the 2027
form; its legacy effect is unverified.

The manual does not name the date field or describe how it computes pending
balances. Voucher-date filtering, balance-level-3 grouping, and opening balance
carry-forward are native choices. They and the report layout remain partial
until compared with a populated legacy output.

Print the annual movement report by account with CTCUEN01:

```sh
contable ctcuen01 journal.csv accounts.csv 2025 MN 101101 799999 01 12 \
  > annual-account-movement.csv
typst compile --root / --input data=/path/to/annual-account-movement.csv \
  reports/ctcuen01.typ annual-account-movement.pdf
```

The report selects one currency, an inclusive account range, and an inclusive
month range in the supplied year. It takes subjournal 00 or 92 entries as
opening balances, keeps monthly debit and credit separate, calculates net as
debit minus credit, and carries that balance forward. The manual does not ask
for a year, and the opening treatment, zero-month rows, account order, and
printed layout have not been compared with a populated CONCAR result.

Print movement for one two- or three-digit account with CTCUEN02:

```sh
contable ctcuen02 journal.csv accounts.csv 2025 MN 10 01 12 \
  > annual-account-movement-2-3.csv
typst compile --root / \
  --input data=/path/to/annual-account-movement-2-3.csv \
  reports/ctcuen02.typ annual-account-movement-2-3.pdf
```

The report selects one two- or three-digit account, currency, year, and
inclusive month range. It groups journal rows whose account codes begin with
the selected code. Subjournals 00 and 92 contribute to opening balance; other
rows contribute separate debit and credit amounts, net debit minus credit,
and a carried balance. The manual does not ask for a year. Prefix grouping,
opening treatment, zero-month rows, and printed layout remain unverified
without a populated CONCAR output.

Generate the annual net account balance report with CTBALA10:

```sh
contable ctbala10 journal.csv accounts.csv MN 101101 799999 2025-01 2025-12 \
  0 S vertical 1 "Movimiento neto de cuentas" > annual-net-account.csv
typst compile --root / --input data=/path/to/annual-net-account.csv \
  reports/ctbala10.typ annual-net-account.pdf
```

The report reads the selected MN or US amount from either `currency,amount` or
`mn_amount,us_amount`. It keeps journal amounts through each selected month,
groups by the selected account prefix, and emits the month-end net balance. The
CSV preserves cents. `S` or `N` controls only displayed decimals. Vertical
percentages use the net total for the month; horizontal percentages use each
account's total over the selected months. The command validates every active
journal row's date, account, side, and currency amounts before applying report
filters. The recovered form also exposes spacing and a title.
Opening balances, status filters, the legacy grouping and percentage formulas,
and printed layout still need comparison with populated CONCAR output.

Emit the legacy CTBALA35 Inventarios y Balances report for accounting months
through 2010:

```sh
contable ctbala35 periods.csv states.csv journal.csv accounts.csv rates.csv \
  2010-12 MN 5 S N S "Empresa S.A." "Empresa Nombre Extendido S.A." S \
  cost-centers.csv annexes.csv document-types.csv > inventory-balances.csv
typst compile --root / --input data=inventory-balances.csv \
  reports/ctbala35.typ inventory-balances.pdf
```

The month uses `YYYY-MM` because each CSV company is selected directly. Choose
`MN` or `US`, the number of annexes to detail (0–99), whether to include
documents and opening amounts, and the company-name options. The journal may use
`currency,amount` or `mn_amount,us_amount`; the command selects the requested
currency. Use `-` for a missing cost-center, annex, or document-type catalog.
The command requires a consolidated month and rejects periods after 2010,
matching the manual's stated validity range (manual §7.15.14, pp.376–377). The
opening option includes prior-year entries and subjournals 00 and 92; annexes
are ranked by absolute net balance. These rules, currency treatment, and the
printed layout remain unverified against a populated legacy report.

Print the annual month-by-account movement report with CTCUEN04:

```sh
contable ctcuen04 journal.csv accounts.csv MN 101101 799999 2025-01 2025-12 \
  > annual-month-account.csv
typst compile --root / --input data=/path/to/annual-month-account.csv \
  reports/ctcuen04.typ annual-month-account.pdf
```

The report emits one row per account and month with prior balance, debit,
credit, net movement, and current balance. It uses subjournal 00 as the opening
entry and carries all earlier signed journal amounts into the first selected
month. Before selecting report rows, it validates the complete journal against
the chart and rejects unbalanced vouchers, including rows outside the selected
account and month range. Voucher-date selection, handling of other
opening/adjustment journals, status filtering, and exact printed layout remain
unverified against CONCAR.

Prepare a financial graph workpaper with CTGRAF01:

```csv
code,invert
101101,N
201101,S
```

```sh
contable ctgraf01 periods.csv states.csv journal.csv accounts.csv rates.csv \
  formats.csv graph-series.csv 2025-01 2025-12 MN balance account monthly bar \
  "Saldos seleccionados" "Mes" "Importe" none > financial-graph.csv
typst compile --root / --input data=/path/to/financial-graph.csv \
  reports/ctgraf01.typ financial-graph.pdf
```

The selection file accepts one to six account or rubric codes and an `invert`
flag (`S` or `N`) per row. Balance General accepts annual, monthly, or daily
periods; function and nature results accept annual or monthly periods. Account
mode reads account codes. Rubric mode reads primary Table 10, 11, or 13 codes.
The report shows cumulative signed balances for Balance General and signed
period movements for function or nature. `thousands` scales displayed values.
The chart selector accepts the recovered `bar-3d`, `bar-2d`, `line-3d`,
`line-2d`, `area-3d`, `area-2d`, `step-3d`, `step-2d`, `combination-3d`,
`combination-2d`, `pie-2d`, and `xy-2d` choices. The `line`, `bar`, and `pie`
values remain aliases. The Typst workpaper renders static line, bar, area, step,
XY, combination, and circular views. The 2D bar view draws one zero-baseline
plot per series, with positive and negative bars in separate colors. Its table
retains each period and amount. The line view overlays selected series on a
shared period/value grid, with a zero baseline, up to twelve period labels,
five amount ticks, and a value table for each series. The 2D combination view
groups each period's bars by series and overlays a line per series on the same
scale. Its legend uses the series colors. The per-series tables retain the
sparkline and relative-bar columns. `area-2d` draws a filled area and
`step-2d` draws horizontal and vertical steps. `xy-2d` draws period/value
points. These 2D area, step, XY, and bar views render each series separately.
The 3D views use a static oblique projection with one depth lane per series;
combination 3D draws columns with line overlays. The circular view uses
absolute values for slice proportions and keeps the signed amount in its
legend. Interactive simulation is unavailable. Account signs, opening
treatment, period formulas, and visual parity remain unverified against
populated CONCAR output.

Prepare the year-to-month area income-and-expense workpaper:

```sh
contable areas grupos importar CTG.csv > area-groups.csv
contable ctarea03 journal.csv accounts.csv areas.csv 2025-03 MN \
  --groups area-groups.csv > area-month.csv
typst compile --root / --input data=/path/to/area-month.csv \
  reports/ctarea03.typ area-month.pdf
```

The manual selects a month and currency; the recovered form labels the period
field “Año-Mes” and the report title says “Movimiento anual y acumulado por
áreas al mes.” The workpaper accumulates `document_date` (`DFECCOM2`) from
January through the selected month in the selected year. It requires the
chart's `requires_area` column and includes only accounts marked `S`, matching
the recovered `PVAREA=S` filter. The report emits gross debit and credit totals
by account and assigned area, plus group totals from the area catalog's
`group_code` values.
The optional `--groups` catalog supplies Table 91 names and validates those
links; without it, the report shows group codes with blank names. Table 71
classification, group subtotal behavior, sign formulas, consolidation
filtering, and legacy presentation remain unverified.

Emit the annual area totals through the selected month:

```sh
contable ctarea05 journal.csv areas.csv 2025 03 MN \
  --accounts accounts.csv \
  > annual-area-totals.csv
typst compile --root / \
  --input data=/path/to/annual-area-totals.csv \
  reports/ctarea05.typ annual-area-totals.pdf
```

The recovered CTAREA05 routine selects chart accounts marked `PVAREA=S` before
it accumulates journal rows by `document_date` (`DFECCOM2`) from January
through the month limit. The command requires `--accounts` and the chart's
`requires_area` column to apply that filter. The report emits every configured
area, including areas with no activity. It keeps journal area codes absent from
Table 26 under `NO DEFINIDA EN TABLA 26` and leaves unassigned rows out. It
presents debit amounts as ingresos and credit amounts as egresos, then
calculates net as ingresos minus egresos from the recovered routine. Voucher-
state filtering, exact printed layout, and comparison with a populated legacy
report remain unverified.

Emit the area movement report for an inclusive document-date range:

```sh
contable ctarea02 journal.csv accounts.csv areas.csv states.csv \
  2025-01-01 2025-03-31 MN movimientos > area-movements.csv
typst compile --root / \
  --input data=/path/to/area-movements.csv \
  --input date-start=2025-01-01 --input date-end=2025-03-31 \
  --input currency=MN --input glosa=movimientos \
  reports/ctarea02.typ area-movements.pdf
```

`states.csv` may be `-` when selecting `movimientos`; `principal` and `ambas`
require its voucher-description rows. The journal must include `document_date`.
The date bounds select that field, matching the recovered `DFECCOM2` selector;
the report prints voucher and document dates separately. It groups rows by
assigned area and lists account movements with debit and credit amounts.
Movement glosa is the default in the legacy form. The report leaves
unassigned-area rows out and does not convert currencies. It includes journal
rows regardless of consolidation status. Area ordering, legacy sign
presentation, and exact report layout remain unverified.

Emit one general table or every active table row from the same CTG export:

```sh
contable tablas-generales emitir CTG.csv 02 > table-02.csv
contable tablas-generales emitir CTG.csv > general-tables.csv
contable cttabl03 CTG.csv 02 > table-02.csv
typst compile --root / --input data=/path/to/general-tables.csv \
  reports/tablas-generales.typ general-tables.pdf
```

Use CTTABL01 to maintain a selected general table through CSV:

```sh
contable cttabl01 tablas CTG.csv > table-definitions.csv
contable cttabl01 listar CTG.csv 02 > table-02.csv
contable cttabl01 consultar CTG.csv 02 01 > entry.csv
contable cttabl01 agregar CTG.csv 02 entry-new.csv > CTG-new.csv
contable cttabl01 modificar CTG-new.csv 02 01 entry-updated.csv > CTG-updated.csv
contable cttabl01 eliminar CTG-updated.csv 02 01 > CTG-final.csv
```

`tablas` lists active Table 00 definitions. Other commands require the selected
table code to exist in Table 00. Entry files contain one complete raw CTG row;
the module checks that `TCOD` matches the selected table, that `TCLAVE` has 1–12
characters, and that `TDESCRI` has 1–60 characters. Changes preserve other CTG
columns. Add and modify write the local system date as ISO `YYYY-MM-DD` to
`TDATE` and the local 24-hour time as `HH:MM:SS` to `THORA`; the input table
must contain both columns. Both list commands sort active rows by `TCLAVE`, as
the recovered SQL form does. Manual §4.3.1 restrictions apply to every raw-row
maintenance route: Table 00 definitions cannot be added here; Table 03 currency
codes cannot be added, and MN, ME, and UZ cannot be deleted; Tables 08, 09,
15–19, 27, 90, and 91 are fixed; Table 59 is maintained by purchase parameters;
and Table 93 uses only its supported parameter workflows. Use CTTABE01 for the
dedicated Table 00 setup flow. Legacy collation, locale-specific timestamp
formatting, other table-specific rules, and populated SQL result parity remain
open.

The legacy `CTMEDI01` route fixes the same maintenance commands to Table 51,
which stores payment-method codes and names:

```sh
contable ctmedi01 listar CTG.csv > payment-methods.csv
contable ctmedi01 consultar CTG.csv 01 > payment-method.csv
contable ctmedi01 agregar CTG.csv payment-method-entry.csv > CTG-new.csv
```

The selected entry file must contain one full CTG row with `TCOD=51`. This
catalog feeds the `CPPAGP01` program-payment settings and voucher validation.
Exact SQL persistence and the legacy maintenance screen remain unverified.

The SQL `CTREGU10` route fixes the same general-table commands to Table 55,
which stores exchange-difference account settings:

```sh
contable ctregu10 listar CTG.csv > exchange-adjustment-accounts.csv
contable ctregu10 consultar CTG.csv CTA01 > exchange-adjustment-account.csv
```

Entry files for add and modify must contain one full CTG row with `TCOD=55`.
The exchange-adjustment calculation remains in the shared Table 55 workflow;
the route does not infer its accounting formulas.

Import and maintain general-table headers from an exported CTTABE table with
the legacy `CTTABE01` module name:

```sh
contable export cp1252 /data/CTTABE.DBF > CTTABE.csv
contable cttabe01 importar CTTABE.csv > table-headers.csv
contable cttabe01 consultar table-headers.csv 02
contable cttabe01 modificar-descripcion \
  table-headers.csv 02 "Updated table description" > table-headers-new.csv
contable export cp1252 /data/CTG.DBF > CTG.csv
contable cttabe01 crear table-headers.csv CTG.csv 97 "New table" 4 U \
  "Description for this table" created-table/
contable cttabe01 eliminar created-table/table-headers.csv \
  created-table/CTG.csv 97 deleted-table/
```

Import keeps active rows, maps `TCLAVE`, `TDESDET`, `TLONGUI`, and `TTIPO` to
the native header fields, and preserves other source columns with a `legacy_`
prefix. Query one table by code or change its description; both commands keep
the remaining rows and legacy metadata. The manual documents table lookup and
description entry, but not the exact screen layout. `crear` adds a CTTABE
header and adds its Table 00 name row only when that row is missing. Pass `-`
for the name when Table 00 already has it. `eliminar` removes the header and
the Table 00 row when present. Both commands write `table-headers.csv` and
`CTG.csv` into a new output directory and preserve the input files. They stamp
both new rows with the local ISO date and 24-hour time. Other CTG rows remain
unchanged, so effects on entries in the selected table, SQL storage, and
comparison with populated SQL results remain open. The
`tablas-generales cabeceras` command remains available with the same arguments.

The CSV columns are `table,code,name`. An omitted table code or `-` selects all
tables; otherwise the command selects that exact `TCOD`. It excludes deleted
rows, removes DBF padding, and retains source record order. The Typst report
replaces the legacy print, screen, or text destination; output layout parity
remains unverified.

Read and change Table 93 system switches:

```sh
contable export cp1252 /data/CTG.DBF > CTG.csv
contable parametros-generales listar CTG.csv
contable parametros-generales configurar CTG.csv PUDISCOS S \
  > CTG-updated.csv
contable parametros-generales configurar CTG-updated.csv PUDETRA S \
  > CTG-purchases.csv
contable parametros-generales configurar CTG-purchases.csv MONPRE MN \
  > CTG-budget-mn.csv
```

`listar` emits active Table 93 keys and values. `configurar` sets switch keys
such as `PUDISCOS` and `PUDETRA` to `S` or `N`. For `MONPRE`, set `MN` or `US`;
the legacy budget module reads the first two characters of its `TDESCRI` value.
The command creates the row when absent and preserves all other table rows and
columns. The input is the raw exported `CTG.csv`, not the reduced output from
`tablas-generales emitir`. The recovered CTPARA01 form identifies `PUDISCOS` as
the cost-center distribution switch. Cost-center transfer consolidation reads
that switch when `--general-tables` is supplied. The `PUDETRA` switch enables
purchase detraction postings; CTMOVI09, CTMOVF09, and CTMOVI38 read it from a
raw CTG export passed with `--system-settings`. A missing setting or omitted
file leaves the corresponding behavior disabled. The downstream `PUGVENIE`
sales-register field mapping and the key for “centros de costos en todas las
cuentas” remain unresolved.

The legacy `ctpara01` route limits this editor to the seven Table 93 keys
recovered from the form: `PUWSSUNA`, `PUMONPRE`, `PUAUTO`, `PUDISCOS`,
`PURETE`, `PUDETRA`, and `PUGVENIE`.

```sh
contable ctpara01 listar CTG.csv
contable ctpara01 configurar CTG.csv PUDETRA S > CTG-updated.csv
contable ctpara01 configurar CTG-updated.csv PUMONPRE US \
  > CTG-budget-us.csv
```

`listar` emits active supported keys in form order. `configurar` accepts `S` or
`N` for switches and `MN` or `US` for `PUMONPRE`. It writes the updated full
Table 93 export to stdout and leaves the input unchanged. It rejects unmapped
keys. The recovered form has a “centros de costos en todas las cuentas” check,
but the recovered key is unknown. Its hidden URL and timeout fields are also
outside this route. The form writes `PUMONPRE`, while other budget workflows
read `MONPRE`; their build-specific relationship remains unresolved.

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

Maintain imported Table 06 and Table 15 entries in a new native CSV:

```sh
contable export cp1252 /data/CTTABE.DBF > CTTABE.csv
contable tablas-generales cabeceras importar CTTABE.csv > table-headers.csv
contable tipos-documento crear > document-types.csv
contable tipos-documento agregar document-types.csv table-headers.csv 06 01 \
  "Factura" - > document-types-new.csv
contable tipos-documento agregar document-types-new.csv table-headers.csv 15 CH \
  "Cheque" H > document-types-bank.csv
contable tipos-documento modificar document-types-bank.csv table-headers.csv \
  06 01 01 "Factura de venta" - > document-types-updated.csv
contable tipos-documento consultar document-types-updated.csv 06 01
contable tipos-documento listar document-types-updated.csv - factura
contable tipos-documento eliminar document-types-updated.csv 15 CH \
  > document-types-deleted.csv
```

Add and modify read the selected table's key width from `table-headers.csv`.
Codes must fit that width. Table 06 names have no side; Table 15 entries use
`D` or `H`. `-` means no side. Each command writes the complete native catalog
to standard output. The source CSV remains unchanged unless the caller replaces
it. Key changes do not rewrite existing vouchers or reconciliation movements.
The legacy maintenance screen's reference checks and field limits beyond the
recovered table width are unverified.

Maintain the CTDOCF01 reference-document type catalog from a converted DCR
table:

```sh
contable export cp1252 /data/DCR02.DBF > DCR02.csv
contable ctdocf01 importar DCR02.csv > reference-document-types.csv
contable export cp1252 /data/CTG01.DBF > CTG01.csv
contable tablas-generales emitir CTG01.csv > general-tables.csv
contable ctdocf01 agregar reference-document-types.csv general-tables.csv \
  reference-types-new 07 "Nota de crédito" 07 --audit-user SIST
contable ctdocf01 modificar reference-types-new/DCR.csv \
  reference-types-new/general-tables.csv reference-types-updated 07 \
  "Nota de crédito emitida" 07
contable ctdocf01 consultar reference-types-updated/DCR.csv 07
contable ctdocf01 listar reference-types-updated/DCR.csv nota
contable ctdocf01 eliminar reference-types-updated/DCR.csv 07 \
  > reference-document-types-deleted.csv
```

The native CSV columns are `CTIPDOR,CNOMDOR,CCODSNT,CUSUCRE,DFECCRE`.
Import skips deleted DBF-export rows and preserves creation audit values. Add
and modify follow the recovered dialog limits: a one- or two-character type
code, a description up to 50 characters, and an optional SUNAT code up to two
characters. The code cannot be changed during modification. Add accepts an
optional `--audit-user USER`. When present, it writes the user to `CUSUCRE` and
the local date in `YYYYMMDD` form to `DFECCRE`, matching the eight-byte DBF
date field. Without that option, both creation
audit fields stay blank because the CLI cannot infer the authenticated Concar
identity. Modify preserves existing creation audit values. Add and modify
require the normalized general-table projection from
`tablas-generales emitir` and write `DCR.csv` and `general-tables.csv` together
into a new output directory. They upsert Table 06 under the same type code and
store the SUNAT code in description characters 59–60, after the name padded to
58 characters. This matches the recovered `frmCTDOCF01` save handler and the
supplied clean DCR/CTG rows. Delete updates only DCR because the recovered
delete handler removes only that row. The complete legacy validation behavior,
SQL persistence, and populated SQL comparison remain partial.

Import and maintain the Table 02 subjournal catalog from the same `CTG` export:

```sh
contable subdiarios importar CTG.csv > subjournals.csv
contable subdiarios importar-bancos CTG.csv > bank-subjournals.csv
contable subdiarios listar subjournals.csv
contable subdiarios agregar subjournals.csv A1 "Other book" > subjournals-new.csv
contable subdiarios modificar subjournals-new.csv A1 "Updated book" \
  > subjournals-updated.csv
contable subdiarios eliminar subjournals-updated.csv journal.csv numbering.csv A1 \
  > subjournals-deleted.csv
```

The native columns are `code,name`. Import keeps active rows where `TCOD=02`
and removes DBF padding from the code and description. Codes contain one to
four ASCII letters or digits; names contain at most 60 characters. Manual
§4.3.1 describes a two-character maximum. The voucher CSV importer requires
codes of two to four characters. The manual reserves `00`, `11`, `92`, `55`,
`56`, and `99` for system workflows. They are imported from the source but
cannot be added, changed, or deleted. Voucher validation
recognizes those manual-listed codes as built-ins even when the exported table
omits one; the supplied export omits `92`. Import does not synthesize that row.
Deleting another subjournal is blocked while its code appears in the journal or
numbering CSV. To start without a legacy Table 02 export, run
`contable subdiarios crear > subjournals.csv` for an empty `code,name` catalog.
This native setup command does not add the system-reserved subjournals.
Bank vouchers also require their selected code in Table 42. The
`importar-bancos` command writes those active rows to the same `code,name`
shape; it does not merge or infer missing Table 02 codes.
Voucher add, modification, and registration commands require this catalog and
reject unknown subjournal codes. Automatic numbering uses the same catalog
validator.

Maintain the native company profile catalog based on manual §12.5:

```sh
contable ctcias inicializar > companies.csv
contable ctcias agregar companies.csv AB "Empresa Demo" 2025 \
  "Empresa Demo S.A.C." "Empresa Demo Sociedad Anónima Cerrada" MN 2025-01 \
  20123456789 01 new - N > companies-new.csv
contable ctcias listar companies-new.csv
contable ctcias consultar companies-new.csv AB
contable ctcias nuevo-ejercicio companies-new.csv AB 2026 > companies-2026.csv
```

The CSV stores a company code of one to four letters or digits, screen and
report names, exercise, optional extended report name, currency, start period,
RUC, electronic book plan type, and the selected chart-plan setup. Manual
§12.5 describes two-character codes. The supplied CTCIAS DBF has a four-byte
`CT_CIA` field and includes `0001` and `0002`; recovered CTMENUW UT0060 stores
`UC_CIA` in four bytes. The exact version change remains unknown. Exercise and
start period use `YYYY` and `YYYY-MM`. The chart-plan modes are `shared`, `new`, `copy`,
`pcge2011`, `pcge2020_csv`, and `pcge2020_model`; `shared`, `copy`, and
`pcge2020_model` name an existing source company. Annex migration applies to
`copy` and `pcge2020_model`. `preparar-plan` writes an empty `code,name,type`
chart for `new`, validates and copies the source company's native account CSV
for `copy`, imports the exported `CPL01.csv` chart for `pcge2011`, or validates
and copies a native PCGE 2020 chart for either PCGE 2020 mode:

```sh
mkdir -p ./data/AB ./data/AC
contable ctcias preparar-plan companies.csv AB - > ./data/AB/accounts.csv
contable ctcias preparar-plan companies.csv AC ./data > ./data/AC/accounts.csv
contable ctcias migrar-anexos companies.csv AC ./data > ./data/AC/annexes.csv
contable ctcias migrar-tabla-general companies.csv AC ./data > ./data/AC/CTG.csv
contable ctcias rutas companies.csv AC ./data > AC-routes.csv
```

Manual CTUTIL0501 option 1 shares only the chart of accounts and general
tables with the common company. The common company must use the same exercise.
For example, both AB and AC must use exercise 2025 here:

```sh
contable ctcias agregar companies.csv AB "Empresa Compartida" 2025 \
  "Empresa Compartida S.A.C." - MN 2025-01 20123456789 01 shared AC N \
  > companies-shared.csv
contable ctcias rutas companies-shared.csv AB ./data > AB-routes.csv
```

`rutas` resolves the shared `accounts.csv` and `CTG.csv` through the final
common company in a sharing chain, preferring that company's exercise file when
present. Annexes and every other catalog remain with the selected company;
their own exercise files take precedence when present. The manifest reports the
resolved owner and path. CSV routing covers the source relationship, while SQL
storage and comparison with a populated legacy company remain unverified.

Manual PCGE 2020 §2.2.2 maps option 1, copying the current exercise's setup to a
new exercise, to CTUTIL05. The command validates and copies the five listed
catalogs as raw CSV bytes, advances the company profile, and refuses an existing
exercise directory. Template-based and model-company setup use separate
commands:

```sh
contable ctutil05 crear-ejercicio companies.csv AB 2026 ./data \
  > companies-2026.csv
contable ctcias rutas companies-2026.csv AB ./data > AB-2026-routes.csv
```

It copies `accounts.csv`, `CTG.csv`, `transferencias.csv`, `closing.csv`, and
`bank-accounts.csv` from the current exercise into
`<data-root>/<company>/<year>/`. The five source files must parse against their
native CSV schemas before the destination is created. The profile CSV on
standard output records the new exercise. `rutas` then points those five
exercise catalogs at the year directory; annexes remain on the company chart
owner's route. If a prior exercise directory exists, it supplies the source
catalogs; otherwise the command uses the current resolved company datasets.
This follows the five files named by the manual. It does not copy annexes,
journal movements, or opening balances; opening vouchers are a separate
workflow (§5.14.1). Exact legacy file naming and populated-result parity remain
unverified.

CTUTIL05 option 2 uses the normalized PCGE 2020 package instead of Excel. Pass
`-` to use its account chart, or supply a company-specific native chart CSV for
the manual's custom-plan path:

```sh
contable ctutil05 crear-desde-plantilla companies.csv AB 2026 ./templates \
  ./data - > companies-2026.csv
contable ctutil05 crear-desde-plantilla companies.csv AC 2026 ./templates \
  ./data ./custom-accounts.csv > companies-2026-custom.csv
```

The template root contains `PCGE2020/accounts.csv`, `CTG.csv`, and
`closing.csv`. The command validates the selected chart and closing rules,
starts with the template's general tables, and substitutes the target company's
current rows for Tables 02, 06, 07, 26, 42, 55, 58, and 93. Those two CTG files
must have identical columns. It also copies the company's current
`transferencias.csv` and `bank-accounts.csv`. The normalized bundle's closing
rules are copied as a native setup choice; §2.2.3 does not explicitly list
closing rules.

The command also copies any present purchase, sales, and honorarios CSVs from
the current company routes. `ctcias rutas` lists these paths. Supported file
names are `purchase-accounts.csv`, `purchase-documents.csv`,
`purchase-subjournals.csv`, `purchase-settings.csv`, `unaffected-accounts.csv`,
`other-tax-accounts.csv`, `receivable-accounts.csv`, `sales-documents.csv`,
`sales-subjournals.csv`, `sales-settings.csv`, `sales-accounts.csv`,
`unaffected-sales.csv`, `igv-rates.csv`, `isc-rates.csv`, `honorarios.csv`, and
`pension-rates.csv`. Existing files must have a valid CSV header and consistent
row widths; the command preserves their bytes and does not rewrite account
codes. Use the CTUTIL50 equivalence workflow separately when the new chart
changes configured accounts.

This remains partial coverage of manual §2.2.3. Legacy field mappings, the
meaning of omitted or absent company settings, table row order, exact file
naming, and comparison with populated CONCAR results remain unverified.

CTUTIL05 option 3 copies an existing model company's setup for the selected
exercise. The model profile must already be on that exercise. It also copies
the flow-rubric and equity-item tables named by the manual:

```sh
contable ctutil05 copiar-modelo companies.csv AB 2026 AC ./data \
  > companies-2026.csv
contable ctcias rutas companies-2026.csv AB ./data > AB-2026-routes.csv
```

This copies `accounts.csv`, `CTG.csv`, `transferencias.csv`, `closing.csv`,
`bank-accounts.csv`, `cashflow.csv`, and `equity-items.csv` from the model
company into `<data-root>/<target-company>/<year>/`. `CTG.csv` contains the
Table 27 activities used to regenerate the derived cash-flow activity CSV.
Annexes, journal movements, and opening balances remain outside this copy.
Exact legacy naming and populated result parity remain unverified.

For `pcge2011`, place the exported `CPL01.csv` at the data root before creating
the chart. Use the encoding selected for the source DBF when exporting it.
`ctcias::preparar_plan` imports its active account fields through
[ctcias.rs](../src/contabilidad/ctcias.rs) and
[plan_de_cuentas.rs](../src/contabilidad/plan_de_cuentas.rs), then validates the
native chart settings before writing it:

```sh
mkdir -p ./data/AD
contable ctcias preparar-plan companies.csv AD ./data > ./data/AD/accounts.csv
```

The `new` chart command assumes company `AB` uses `new` mode. The account-copy
command assumes company `AC` uses `copy` mode with `chart_plan_source=AB`. It
resolves `AB` through the company catalog and reads the owner's
`<data-root>/<owner>/accounts.csv`; it does not accept an arbitrary chart path.
The PCGE 2011 command assumes company `AD` uses `pcge2011` mode and imports
`<data-root>/CPL01.csv`, the exported chart for demo company 0001. The
annex-copy command resolves the configured source and reads its `annexes.csv`.
It additionally assumes `migrate_annexes=S`, validates the native annex
catalog, and copies it to standard output. When `migrate_annexes=N`, do not run
it. The general-table command requires `copy` mode and copies the source
company's raw `CTG.csv` export after validating its export columns, row widths,
and deletion markers. The account-copy and migration commands reject a source
route that resolves to the target company's own dataset.

For a `pcge2020_csv` company profile, provide the five normalized CSV files
under `<template-root>/PCGE2020/`:

```text
accounts.csv
annexes.csv
closing.csv
CTG.csv
transferencias.csv
```

`preparar-plan` imports only the account chart. `preparar-pcge2020` validates
the five files, creates a new company directory, and copies the package without
overwriting existing data:

```sh
contable ctcias agregar companies.csv AE "Empresa Demo" 2025 \
  "Empresa Demo S.A.C." - MN 2025-01 20123456789 01 pcge2020_csv - N \
  > companies-pcge2020.csv
mkdir -p ./chart-only-data/AE
contable ctcias preparar-plan companies-pcge2020.csv AE ./templates \
  > ./chart-only-data/AE/accounts.csv
mkdir -p ./bundle-data
contable ctcias preparar-pcge2020 companies-pcge2020.csv AE ./templates \
  ./bundle-data > ./pcge2020-manifest.csv
```

The PCGE 2020 manual describes the vendor template as a package containing the
chart, annexes, closing table, general tables, and transfer table (§2.1.6,
pp.20–22). The package command validates the account chart, annex catalog,
closing rules, general-table export shape, and transfer rows. It does not
generate official template values or infer missing rows. The destination must
not already exist. The command prints a `file,bytes` manifest after all five
files are written.

The SQL CTUTIL05 company-creation manual adds option 4: start with the PCGE
2020 template and recover general tables from a model company, with optional
annex migration (CTUTIL0501, §§1.1.4 and 1.1.6, pp.18–23). Use the
`pcge2020_model` mode and name the model company in `chart_plan_source`:

```sh
contable ctcias agregar companies.csv AF "Empresa Nueva" 2025 \
  "Empresa Nueva S.A.C." - MN 2025-01 20123456789 01 pcge2020_model AC S \
  > companies-pcge2020-model.csv
contable ctutil05 crear-compania-pcge2020-modelo \
  companies-pcge2020-model.csv AF ./templates ./data > AF-files.csv
contable ctcias rutas companies-pcge2020-model.csv AF ./data > AF-routes.csv
```

The bundle takes accounts, annexes, closing rules, general tables, and transfer
rules from `PCGE2020/` in the template. It replaces template rows for Tables
02, 06, 07, 26, 42, 55, 58, and 93 with the model company's rows, and copies
available purchase, sales, and honorarios parameter CSVs from that company.
It also creates an empty `bank-accounts.csv` using the native bank-account
schema. The manual lists bank accounts among the company tables, but does not
say whether option 4 copies the model's bank records; configure those separately
with `ctcheq07`. `migrate_annexes=S` uses the model's annex catalog; `N` keeps
the template catalog. The output directory must be new. The manual does not
enumerate every table meant by “and others”; model tables outside the recovered
list, exact SQL-created table set, and populated SQL parity remain open.

`rutas` writes a CSV manifest with `dataset`, `owner_company`, and `path` for
the account, annex, general-table, closing-rule, cost-center-transfer,
bank-account, cash-flow, equity-item, purchase, sales, and honorarios files.
The base workspace layout stores them under
`<data-root>/<owner-company>/`. A `shared` profile resolves only the account
chart and general tables to the final common company; the common company must
have the same exercise. For those two datasets, its exercise file takes
precedence when present, followed by its base path. Annexes and all other
catalogs resolve to the selected company, with that company's exercise file
taking precedence when present. CTUTIL05-created exercise catalogs use the
exercise path; catalogs omitted by the selected option continue to use the
company route. The command rejects shared-company cycles and does not create
directories or filesystem aliases.
`nuevo-ejercicio` updates the company's current exercise in a new CSV; it does
not create or copy that exercise's accounting data. `preparar-plan` writes
only the normalized account chart; `preparar-pcge2020` provisions the supplied
five-file package. Neither command initializes the company's opening balances
or journal.

Maintain the documented purchase parameters under the legacy CTCOMP01 module:

```sh
contable ctcomp01 inicializar cuentas > purchase-accounts.csv
contable ctcomp01 inicializar documentos > purchase-documents.csv
contable ctcomp01 inicializar subdiarios > purchase-subjournals.csv
contable ctcomp01 inicializar subdiarios-contado > cash-purchase-subjournals.csv
contable ctcomp01 inicializar cuentas-contado > cash-purchase-accounts.csv
contable ctcomp01 inicializar documentos-contado > cash-purchase-document-types.csv
contable ctcomp01 inicializar parametros > purchase-settings.csv
contable ctcomp01 inicializar gastos-inafectos > unaffected-accounts.csv
contable ctcomp01 inicializar otros-impuestos > other-tax-accounts.csv

contable ctcomp01 agregar cuentas purchase-accounts.csv 421001 MN \
  > purchase-accounts-new.csv
contable ctcomp01 agregar documentos purchase-documents.csv 01 D S \
  > purchase-documents-new.csv
contable ctcomp01 agregar subdiarios purchase-subjournals.csv 08 1 001 N \
  > purchase-subjournals-new.csv
contable ctcomp01 agregar subdiarios-contado cash-purchase-subjournals.csv 08 \
  > cash-purchase-subjournals-new.csv
contable ctcomp01 agregar cuentas-contado cash-purchase-accounts.csv 632101 \
  > cash-purchase-accounts-new.csv
contable ctcomp01 agregar documentos-contado cash-purchase-document-types.csv 01 \
  > cash-purchase-document-types-new.csv
contable ctcomp01 configurar purchase-settings.csv 0000 "" 401101 IGV_RATE "" "" "" \
  "" "" 0.00 "" "" \
  > purchase-settings-new.csv
contable ctcomp01 importar-detraccion purchase-settings-new.csv CTG.csv \
  > purchase-settings-detraction.csv
contable ctcomp01 importar-proveedor-tasa-igv purchase-settings-detraction.csv CTG.csv \
  > purchase-settings-supplier-rate.csv
contable ctcomp01 importar-cuentas-igv-isc purchase-settings-supplier-rate.csv CTG.csv \
  > purchase-settings-table53.csv
contable ctcomp01 importar-percepcion purchase-settings-table53.csv CTG.csv \
  > purchase-settings-perception.csv
contable ctcomp01 importar-igv-contado purchase-settings-perception.csv CTG.csv \
  > purchase-settings-table59.csv
contable ctcomp01 importar-anexo-referencia purchase-settings-table59.csv CTG.csv \
  > purchase-settings-reference-annex.csv

contable ctcomp01 validar purchase-accounts-new.csv purchase-documents-new.csv \
  purchase-subjournals-new.csv purchase-settings-reference-annex.csv \
  unaffected-accounts.csv \
  other-tax-accounts.csv accounts.csv annexes.csv document-types.csv subjournals.csv \
  cash-purchase-subjournals-new.csv cash-purchase-accounts-new.csv \
  cash-purchase-document-types-new.csv \
  > purchase-parameters-check.csv
```

Purchase account rows store the account and its MN/US currency. Document rows
store the Table 06 code, debit/credit side for the tax line, and whether the
voucher requires a due date. Subjournal rows map the manual's purchase-register
column and PDB fields. The one-row settings file stores the generic provider,
ISC/IGV accounts and rate, the cash-purchase IGV, reference annex, and
perception account, optional detraction account, document type, 4 UIT minimum
in MN, detraction side, and reference annex type. Initialization writes twelve
columns.
Seven-field configuration commands and seven-column settings files remain
supported without detraction settings. Ten-column settings files remain
supported; a configured detraction account in that schema defaults to credit
to preserve its previous behavior. Eleven-column settings files remain
supported with a blank reference annex type, which uses `P` for cash purchases.
The detraction importer reads active Table
53 `DETCTA`, `DETDOC`, and `DET4UIT` values from the raw CTG export. `DETCTA`
uses its first eight characters; `DETDOC` supplies the document type in its
first two characters and the side in character ten; `DET4UIT` supplies its
first six characters. The raw export must contain `TCOD`, `TCLAVE`, and
`TDESCRI`; `_deleted` is optional. The importer preserves the other settings
and ignores deleted CTG rows.
The supplier/rate importer reads Table 53 keys `XGEN` and `TIGV`. It takes the
first word from `XGEN` as the generic provider and the trimmed `TIGV` description
as the IGV rate. It preserves other settings and rejects duplicate or missing
keys; `validar` checks the provider and rate against their native references.
The tax-account importer reads active Table 53 keys `IGV` and `ISC` from the
same columns, uses the first eight description characters as each account code,
and preserves the other settings. `ISC` may be absent or blank. It rejects
duplicate active keys, a missing `IGV` key, and invalid account codes. The
cash-purchase importer reads active Table 59 key `CTAIGV`, uses the first eight
description characters as the account code, and preserves the other settings.
It rejects duplicate active keys and missing or invalid account codes.
The perception importer reads active Table P1 key `CTAPCO` into the
`perception_account` setting, using the first eight description characters as
the account code. The manual identifies the perception account (§7.7.1 p.305),
the recovered form associates `CTAPCO` with `txtCCTAPERx` (decompiled.vb:
669198–669200), and the supplied CTG01 export places the key in P1. The importer
preserves other settings and rejects duplicate or missing keys and invalid
account codes. The reference-annex importer reads the first word of active
Table 59 key `ANEC` into `reference_annex_type`; the supplied CTG exports
contain `P`. The native `reference_annex` setting continues to hold a provider
identity.
Cash-purchase validation checks that identity against the imported type and
uses `P` when older settings leave the type blank.
`subdiarios-contado` stores the Table 02 codes allowed for cash purchases.
`validar` checks them against the Table 02 CSV. Pass the list to CTMOVI43 or
CTMOVI45 with `--cash-subjournals CASH_PURCHASE_SUBJOURNALS.csv` to require the
voucher subjournal to be configured for cash purchases. The flag is optional
for callers using the earlier CSV contract.
`cuentas-contado` stores the expense accounts allowed for cash-purchase
documents (§7.7.1 p.309). `validar` checks each account against the chart.
Pass this list to CTMOVI43 or CTMOVI45 with `--cash-accounts
CASH_PURCHASE_ACCOUNTS.csv`; when supplied, the generator checks each cash
purchase line against this separate list and does not apply the provision
catalog's MN/US account setting. Without the flag, earlier calls keep using
`purchase-accounts.csv` and its currency check.
`documentos-contado` stores the Table 06 document types to display for
cash-purchase documents in the monthly Purchase Register (§7.7.1 p.310).
`validar` checks each code against Table 06. Supply this list to CTREGC27 as
`--cash-document-types CASH_PURCHASE_DOCUMENT_TYPES.csv`; it filters only
cash-purchase rows and leaves provision rows unchanged. Without the flag,
CTREGC27 includes all cash-purchase document types as in its earlier contract.
`gastos-inafectos` and `otros-impuestos` hold their account lists. `validar`
checks these references against the chart, annex, Table 06, and Table 02 CSVs.
Configure the Format 8.1 column selector with `formato-8-1` as described in the
purchase-register workflow below.
Replace `IGV_RATE` with the rate
configured for the company.

## Maintain non-domiciled purchase parameters

Initialize the six catalogs described for CTCOND01 in the PLE 5.0 manual:

```sh
contable ctcond01 inicializar documentos > non-domiciled-documents.csv
contable ctcond01 inicializar subdiarios > non-domiciled-subjournals.csv
contable ctcond01 inicializar parametros > non-domiciled-settings.csv
contable ctcond01 inicializar otros-impuestos > non-domiciled-other-taxes.csv
contable ctcond01 inicializar monedas-referencia > reference-currencies.csv
contable ctcond01 inicializar cuentas-gasto > non-domiciled-expenses.csv

contable ctcond01 agregar documentos non-domiciled-documents.csv 91 H \
  > non-domiciled-documents-new.csv
contable ctcond01 agregar subdiarios non-domiciled-subjournals.csv ZN \
  > non-domiciled-subjournals-new.csv
contable ctcond01 configurar non-domiciled-settings.csv 401701 P \
  > non-domiciled-settings-new.csv
contable ctcond01 agregar otros-impuestos non-domiciled-other-taxes.csv 401702 \
  > non-domiciled-other-taxes-new.csv
contable ctcond01 agregar monedas-referencia reference-currencies.csv USD Dolar 421001 \
  > reference-currencies-new.csv
contable ctcond01 agregar cuentas-gasto non-domiciled-expenses.csv 631101 \
  > non-domiciled-expenses-new.csv

contable ctcond01 validar non-domiciled-documents-new.csv \
  non-domiciled-subjournals-new.csv non-domiciled-settings-new.csv \
  non-domiciled-other-taxes-new.csv reference-currencies-new.csv \
  non-domiciled-expenses-new.csv accounts.csv annex-types.csv \
  document-types.csv subjournals.csv > non-domiciled-parameters-check.csv
```

The document catalog stores a Table 06 code and its debit or credit side. It
rejects `FT`, which the manual reserves for national transactions. The
subjournal catalog stores Table 02 codes. The one-row settings file stores an
optional income-tax account and the beneficiary annex type. The other-tax and
expense catalogs each store chart accounts. Reference-currency rows store an
uppercase currency code, its description, and one linked account. `validar`
checks the document and subjournal codes and resolves configured accounts and
the beneficiary annex type against the supplied catalogs.

## Register a non-domiciled purchase

The CTGND record keeps the recovered field names. Prepare an empty table and a
single-entry form:

```sh
contable ctrgnd01 inicializar > CTGND.csv
contable ctrgnd01 plantilla > purchase-entry.csv
contable ctcond01 inicializar subdiarios > non-domiciled-subjournals.csv
```

Fill `purchase-entry.csv` from the purchase document and its service (`S`) or
goods (`B`) details. The recovered PLE handler checks `ND_TIPREG` for service
records; `ND_CTIPORG` is retained in the key, but its values are not mapped in
the manual. The input uses ISO `YYYY-MM-DD` dates and decimal points.

Add the purchase-line role column to the standard voucher template:

```sh
contable ctrgnd01 plantilla-comprobante voucher-template.csv \
  > purchase-voucher.csv
```

Set `ctgnd_account_role` to `acquisition`, `other_concept`, or `income_tax` on
the corresponding purchase lines. Acquisition accounts must appear in the
CTCOND01 expense catalog. Other-concept accounts must appear in its other-tax
catalog. The income-tax role must use the configured income-tax account and is
valid only for service records (Manual PLE 5.0, pp.7, 10–14). Leave the role
blank on lines whose account is outside these catalogs. Use `non_purchase` for
other voucher lines that use a configured role account. A configured role
account cannot have a blank role. The role column is entry metadata and is
removed before the shared journal registration. The legacy CTGND record does
not preserve this line category, so the input cannot verify that an untagged
account outside these catalogs is not a purchase line.

For the optional IGV payment document, derive the eligible Table 06 list from
the `table,code,name` export produced by `tablas-generales emitir`:

```sh
contable ctrgnd01 documentos-igv general-tables.csv > igv-payment-documents.csv
```

The command includes active Table 06 rows whose `TDESCRI` characters 59 and 60
are `46`. Pass this list to `validar` and `registrar` when `ND_DCBPIGV` is
populated. The field remains optional. A raw exported CTG CSV with
`_deleted,TCOD,TCLAVE,TDESCRI` columns is also accepted.

```sh
contable ctrgnd01 registrar periods.csv states.csv journal.csv \
  purchase-voucher.csv \
  accounts.csv subjournals.csv non-domiciled-subjournals.csv \
  cost-centers.csv annexes.csv document-types.csv \
  non-domiciled-documents.csv reference-currencies.csv \
  non-domiciled-other-taxes.csv non-domiciled-expenses.csv \
  non-domiciled-settings.csv CTGND.csv \
  purchase-entry.csv journal-next.csv states-next.csv CTGND-next.csv \
  igv-payment-documents.csv areas.csv
```

`SUBJOURNALS.csv` uses the general `code,name` schema required by voucher
registration. `NONDOM_SUBJOURNALS.csv` uses the one-column CTCOND01
`subjournal` schema. Both must contain the selected subjournal. Use `-` for an
optional cost-center or document-type catalog. `ANNEXES.csv` is required. The
provider selected by `ND_AVANEXO` and `ND_CCODANE` must have an
identity number and nationality in its annex profile, and both values must
match `ND_CNUMIDP` and `ND_CNACIOP`. The profile must also explicitly set
`tax_residency_status` to `non_domiciled`; annex import does not map legacy
residence fields to this status. See the annex person details below. The
command checks that the CTGND subjournal, voucher number, and date match the
voucher template, checks the configured document, subjournal, reference
currency, tagged account roles, and area codes against Table 26, then delegates
account and balance checks to the shared voucher registrar. Pass `-` for the
optional IGV-document list when supplying only the final areas catalog. All
three outputs must be new paths; the source files stay unchanged.
`ctrgnd01 validar` checks an existing CTGND file against the parameter
catalogs and, when supplied, the eligible Table 06 IGV payment documents.
`listar` and `consultar` select the stored rows.

Inspect the resulting account lines with:

```sh
contable ctrgnd02 comprobante CTGND-next.csv journal-next.csv ZN 000123
```

`ctrgnd02 comprobante` returns journal detail rows only when the CTGND file has
the same subjournal and voucher number. It does not include the purchase
metadata from CTGND; use `ctrgnd01 consultar` to inspect that record. The
command leaves both input files unchanged. Registration does not derive legacy
tax or posting formulas. Role checks cover tagged purchase lines; an untagged
line with an account outside the CTCOND01 role catalogs cannot be identified as
a purchase line. The PLE 5.0 guide says that
deleting a non-domiciled voucher also deletes its purchase record and removes
it from a later PLE 8.2 export (pp. 26–27). Run the deletion against the
current CSVs:

```sh
contable ctrgnd01 eliminar-comprobante periods.csv states.csv journal.csv \
  CTGND.csv ZN 000123 journal-deleted.csv states-deleted.csv CTGND-deleted.csv
```

The command requires a CTGND row for the selected subjournal and voucher,
removes every row linked to that voucher, and applies the shared period, date,
and finalized-balance checks. It writes new journal, status, and CTGND files;
the supplied files remain unchanged. A separate CTLIBC82 corrections file is
not changed by this command. Current-month metadata corrections remain
unimplemented. Registration validates tagged purchase-line roles against
CTCOND01, but an untagged account outside those catalogs cannot be identified
as a purchase line. The workflow does not classify the provider's tax residency.
CTLIBR82 still requires explicit PLE 8.2 field mapping; the recovered mapping
from CTGND values to SUNAT fields is not verified.

## Maintain non-domiciled purchase corrections

Maintain corrections to earlier reported purchases in a separate CSV:

```sh
contable ctlibc82 inicializar > CTLIBC82.csv
contable ctlibc82 plantilla > correction.csv
contable ctlibc82 agregar CTLIBC82.csv correction.csv 2025-02 \
  > CTLIBC82-next.csv
contable ctlibc82 listar CTLIBC82-next.csv 2025-02 > corrections.csv
contable ctlibc82 consultar CTLIBC82-next.csv 2025-02 \
  2025-01 000123 00 F001-19
contable ctlibc82 eliminar CTLIBC82-next.csv 2025-02 \
  2025-01 000123 00 F001-19 > CTLIBC82-clean.csv
```

The entry keeps the recovered 73 CTGND fields. Set `ND_CPERIOD` to the current
reporting month, `ND_CPERIOP` to the earlier month being corrected, and
`ND_CESTADO` to `9`. The original key is
`ND_CPERIOP`, `ND_CNUMUNI`, `ND_TIPDOC`, and `ND_NUMDOC`. `consultar` accepts
that key after the selected month. `modificar` and `eliminar` require the
selected month to match the record's `ND_CPERIOD`; pass the current reporting
month as the selection. Each command writes a new table to standard output and
leaves its input file unchanged. The module does not derive the month from
company state, so use the month currently open for PLE corrections.

For a correction, `modificar` takes the same paths and month as `agregar`,
followed by the original key:

```sh
contable ctlibc82 modificar CTLIBC82-next.csv correction-revised.csv 2025-02 \
  2025-01 000123 00 F001-19 > CTLIBC82-revised.csv
```

The correction table is not converted automatically to PLE 8.2 fields. The
exact mapping from the recovered 73-field record to the 36-field SUNAT row is
not established; keep that mapping explicit in the PLE input.

## Generate the non-domiciled purchase register

Create a PLE 8.2 input from CTGND rows, complete fields that CTGND does not
establish, then emit the selected generation month:

```sh
contable ctlibr82 preparar-ctgnd CTGND.csv 2025-02 CTLIBC82.csv \
  > non-domiciled-ple.csv
contable ctlibr82 emitir non-domiciled-ple.csv 2025-02 20123456789 ./ple
```

`preparar-ctgnd` validates the source CTGND schema and selects rows whose
`ND_CPERIOD` matches the requested reporting month. The optional `CTLIBC82.csv`
adds correction rows for that same reporting month. It sets `period` from
`ND_CPERIOD` and state `0` for current purchases; corrections use their original
`ND_CPERIOP` and state `9`. It carries source period, operation period,
subjournal, voucher, record type, document type, document number, and unique
voucher number in `source_nd_*` columns. It copies `ND_FECDOC`, `ND_TIPDOC`,
provider and beneficiary identity fields, and relationship, treaty, exemption,
income, service, and `ND_APLIMP` tax-rule indicator into matching PLE fields.
The recovered handler reads `ND_APLIMP` directly for this field
(`decompiled.vb:1019437`). The date changes from `YYYY-MM-DD` to `DD/MM/YYYY`.
It leaves CUO, entry number, document series and number, currency, amounts,
exchange rate, and withholding for review because the recovered mapping does
not establish their PLE values or formulas. Fill the original CUO and entry
number for correction rows before emission.

`inicializar` creates a blank CSV with the same columns. The CSV starts with
`generation_month`, then source references, then the 36 PLE 8.2 fields. Use
`generation_month` to select the rows emitted in that file. For correction rows,
fill the original CUO and entry number. The command writes the SUNAT
pipe-delimited TXT file and a visibly partial review CSV. Source references stay
in the input and review CSV and are omitted from the SUNAT TXT. Input files
created by the previous source-column schema and files with only
`generation_month` plus the 36 PLE fields remain accepted.
Code-table values still need catalog validation, and mapping from populated
CONCAR results remains unverified.

The official field structure is in the
[SUNAT PLE 5.0 annex](https://www.sunat.gob.pe/legislacion/superin/2015/anexo2-361-2015.pdf).

## Generate non-domiciled service text through CTRGND03

The recovered SQL menu names CTRGND03 as the non-domiciled service text
generator. The current route writes a completed PLE 8.2 CSV to the SUNAT text
format and a separate review CSV:

```sh
contable ctrgnd03 emitir non-domiciled-ple.csv 2025-02 20123456789 ./ple
```

The input uses the PLE 8.2 schema described above. The route selects the
requested `generation_month` and validates the records before writing either
output. It uses the current PLE writer's fixed filename sequence `00001`.

The extracted CTRGND03 form has a month field, a currency control, a two-digit
file correlativo, an extended-company checkbox, and spreadsheet and text
buttons (`form-frmCTRGND03.json`). Its handler was not recovered. The PLE 5.0
manual documents the same text-generation task on a separate CTLIBR82 form
(pp.21–22), so its screen does not establish CTRGND03's selection or file-name
behavior. Currency selection, correlativo mapping, spreadsheet output, and
extended-company output remain unimplemented. The review CSV marks parity
partial.

## Maintain sales parameters

Maintain the known sales-register catalogs from manual §7.6.1:

```sh
contable ventas-parametros inicializar cuentas > receivable-accounts.csv
contable ventas-parametros inicializar documentos > sales-documents.csv
contable ventas-parametros inicializar subdiarios > sales-subjournals.csv
contable ventas-parametros inicializar parametros > sales-settings.csv
contable ventas-parametros inicializar ingresos > sales-accounts.csv
contable ventas-parametros inicializar inafectos > unaffected-sales.csv
contable ventas-parametros inicializar tasas-igv > igv-rates.csv
contable ventas-parametros inicializar tasas-isc > isc-rates.csv

contable ventas-parametros agregar cuentas receivable-accounts.csv 121001 MN \
  > receivable-accounts-new.csv
contable ventas-parametros agregar documentos sales-documents.csv 01 D \
  > sales-documents-new.csv
contable ventas-parametros agregar subdiarios sales-subjournals.csv 08 18 1 001 N \
  > sales-subjournals-new.csv
contable ventas-parametros agregar ingresos sales-accounts.csv 701101 "" \
  > sales-accounts-new.csv
contable ventas-parametros agregar tasas-igv igv-rates.csv 1 18 \
  > igv-rates-new.csv
contable ventas-parametros configurar sales-settings.csv 401101 "" "" "" \
  CLIENT-VOID CLIENT-GENERIC > sales-settings-new.csv

contable ventas-parametros validar receivable-accounts-new.csv \
  sales-documents-new.csv sales-subjournals-new.csv sales-settings-new.csv \
  sales-accounts-new.csv unaffected-sales.csv igv-rates-new.csv isc-rates.csv \
  accounts.csv annexes.csv document-types.csv subjournals.csv > sales-check.csv
```

The account catalog stores receivable accounts in elements 12 or 13 and their
MN/US currency. The document catalog stores its Table 06 code and debit or
credit side. Subjournal rows store the IGV reference rate, sales-register
column, PDB destination, and external-sale flag. The one-row settings file
stores IGV, ISC, other non-base, discount, voided-client, and generic-client
codes. Sales-account rows use element 7 and an optional `EXONERADA`, `INAFECTA`,
or `EXPORTACION` classification. IGV and ISC rate catalogs use positive numeric
codes; a zero tax rate is valid. `validar` checks chart, customer annex, Table
06, and Table 02 references. The format 14.1 column-selection controls,
legacy-table import, complete sales-register output, and legacy parity remain
open. The e-CONCAR PRO `frmCTMOVI621` form maintains the three Table 56 account
settings used by CTMOVI62. The separate sales-voucher entry workflow is
CTMOVI12.

## Configure CTMOVI62 sales accounts

List or update the Table 56 account settings used by the mass-sales workflow:

```sh
contable ctmovi621 listar CTTABL.csv PCTA.csv > ctmovi621-accounts.csv
contable ctmovi621 configurar CTTABL.csv PCTA.csv \
  121001 121002 701101 > CTTABL-sales.csv
contable ctmovi621 configurar CTTABL.csv PCTA.csv 22/12/2026 01:45: \
  121001 121002 701101 > CTTABL-sales.csv
```

`listar` returns VEN01 for receivables in soles, VEN02 for receivables in US
dollars, and VEN03 for sales income. `configurar` checks all three account
codes against the normalized chart before writing output. It updates active
matching Table 56 rows, appends missing settings, and preserves unrelated and
deleted rows. By default, it stamps the local save date as `dd/MM/yyyy` and
time as the recovered six-character `hh:mm:` slice. Pass `TDATE THORA` before
the account codes for reproducible output. Explicit values must use `dd/MM/yyyy`
and a valid 12-hour clock value in `hh:mm:` form. The command writes a new CSV
to standard output and leaves the input file unchanged.

The CTTABL input needs `TCOD`, `TCLAVE`, and `TDESCRI`; `configurar` also needs
`TDATE` and `THORA`. An optional `_deleted` column marks deleted rows. The
account code occupies the first eight characters of the trimmed `TDESCRI`
field. The listing includes a `parity=partial` column. The `ctmovi62 registrar`
batch import remains a separate workflow.

## Generate a sales voucher

Prepare the journal with CTMOVI12 sales fields, then generate a voucher from
one header row and one or more sales-account rows:

```sh
contable ctmovi12 preparar-journal journal.csv > journal-sales.csv
contable tablas-generales emitir CTG.csv > general-tables.csv
contable ctmovi12 generar receivable-accounts.csv sales-documents.csv \
  sales-subjournals.csv sales-settings.csv sales-accounts.csv igv-rates.csv \
  isc-rates.csv accounts.csv annexes.csv document-types.csv subjournals.csv \
  centers.csv areas.csv journal-sales.csv sales-header.csv sales-lines.csv \
  general-tables.csv > voucher.csv
contable comprobantes registrar-auto periods.csv states.csv journal-sales.csv \
  voucher.csv accounts.csv numbering.csv journal-new.csv states-new.csv \
  numbering-new.csv subjournals.csv centers.csv annexes.csv document-types.csv
```

The header file has one row with these columns:

```csv
date,voucher,receivable_account,subjournal,customer,ruc,customer_name,document_type,document_number,document_date,due_date,reference_annex,cost_center,area,document_reference_2_type,document_reference_2_number,document_reference_2_date,reference_igv_amount,reference_base_amount,igv_rate_code,igv_amount,isc_rate_code,isc_amount,discount_amount,other_non_base_amount,total_amount,igv_annex,isc_annex,discount_annex,other_annex,payment_method,tax_rate_type,tax_rate,tax_base,memo,detail_memo,icbper_account,icbper_amount,icbper_annex
2025-01-15,AUTO,121001,08,C001,-,-,01,F001-000123,2025-01-15,2025-02-14,-,-,-,-,-,-,-,-,1,18.00,-,0.00,0.00,0.00,118.00,-,-,-,-,-,-,-,-,Factura F001-000123,Venta enero,-,0.00,-
```

For a converted voucher, append `conversion_type,rate_date,rate_selection,
custom_rate` after the ICBPER fields. `M` and `V` use the voucher date and the
daily buy or sell rate. `F` uses the supplied rate date and `buy` or `sell`
selection. `C` uses the supplied custom rate. For example, the same header can
use `M,-,-,-` in those four fields. Append the rate CSV after the optional
general-tables CSV when using `M`, `V`, or `F`; use `-` in place of the general
tables file when it is not needed. Existing 36-column and 39-column headers
remain supported.

```sh
contable ctmovi12 generar receivable-accounts.csv sales-documents.csv \
  sales-subjournals.csv sales-settings.csv sales-accounts.csv igv-rates.csv \
  isc-rates.csv accounts.csv annexes.csv document-types.csv subjournals.csv \
  centers.csv areas.csv journal-sales.csv sales-header-converted.csv \
  sales-lines.csv general-tables.csv rates.csv > voucher-converted.csv
```

The shared converter emits `mn_amount`, `us_amount`, and voucher-level rate
metadata. `comprobantes registrar-auto` stores those amounts and metadata with
the registered voucher.

The detail file can contain one or more element-7 sales accounts:

```csv
account,amount,annex,cost_center,area,due_date,reference_annex,document_type,document_number,document_date,document_reference_2_type,document_reference_2_number,document_reference_2_date,payment_method,account_tax_rate_type,memo,account_tax_rate,account_tax_base
701001,100.00,-,-,-,-,-,-,-,-,-,-,-,-,-,Venta enero,-,-
```

Dates use `YYYY-MM-DD`; use `-` for an empty optional field. `voucher` may be
`AUTO` for automatic numbering. The receivable-account catalog selects MN or US
currency. The customer must exist in the C annex catalog. For the configured
generic customer, provide an editable name and an eleven-character RUC or DNI;
represent a DNI with three leading spaces followed by eight digits. The sales
document type and subjournal must exist in their sales catalogs and in Tables
06 and 02.

The selected document type sets the receivable side; the generated sales and
tax lines use the opposite side. Normal sales detail amounts are values before
IGV, and the header supplies IGV. For a document whose Table 06 name contains
`BOLETA`, each taxable detail amount is gross including IGV; the generator
splits each line using the selected rate and posts its base to that sales
account. Lines configured as `EXONERADA`, `INAFECTA`, or `EXPORTACION` post
their full amount as base. Use IGV rate code `0` for an untaxed Boleta. The
manual does not specify multi-account tax allocation or per-line rounding, so
this line-by-line calculation is a native choice pending legacy comparison.

The generator writes the receivable row, sales detail rows, and configured
discount, ISC, IGV, other-non-base, and ICBPER rows to `voucher.csv`. For
ICBPER, supply the account, entered amount, and optional annex in the header;
the amount is included in `total_amount` and persisted as
`sales_icbper_amount`. Existing 36-column headers remain accepted, and
`preparar-journal` adds the optional journal field. The recovered CTMOVI12 form
has these ICBPER inputs, but the manual does not describe its amount formula or
account-selection rule, so the portable workflow uses the values supplied in
CSV and remains partial. It validates account dimensions and stores sales
document data in the `sales_*` journal columns created by `preparar-journal`.
For payment methods, the header value supplies accounts configured to require
the field; a detail-level value on an account without that setting is rejected.
The header `memo` is the manual's 30-character general voucher glosa; the
generator stores it as `voucher_description`, using its customer/document
default when blank.
`detail_memo` supplies the movement-glosa default. A per-line `memo` overrides
`detail_memo`; otherwise the generator uses the customer and referenced
document as the default movement glosa. Common voucher
registration and numbering finalize the generated rows. A conversion selected
in the header runs before the generator writes them.

When a chart account has a tax-rate setting, provide its selected
`account_tax_rate_type` in Table 28 for setting `1` or Table 29 for setting
`2`. Append `account_tax_rate,account_tax_base` after `memo` to store the
movement's rate and base. Table 29 supplies an omitted rate from TDESCRI
characters 56–60; Table 28 needs an explicit rate because its storage format is
unspecified. A selected rate code requires a base amount. The header's
`tax_rate` and `tax_base` supply values for generated rows whose accounts have
a tax-rate setting. `preparar-journal` adds the generic `tax_rate` and
`tax_base` columns used by the generated journal. Contable stores these values
without calculating detraccion or perception amounts. The manual describes
these fields on the sales movement form but does not specify the base formula;
provide the base explicitly for each detail row until a populated legacy
comparison establishes that behavior. A supplied rate is not compared with
the catalog value. The general-table catalog is optional when no tax-rate codes
are supplied. These codes do not determine the separate IGV or ISC calculation
rates; those still come from the sales rate CSVs.

This is partial parity. The manual shows the total as sale value plus discount,
but does not state a discount sign convention; this implementation accepts a
positive discount and subtracts it from the receivable total. Discount and tax
rounding have not been compared with a legacy result. The manual's credit and
debit note dialog also captures the referenced document's IGV and taxable base.
The generator preserves these values as `sales_reference_igv_amount` and
`sales_reference_base_amount`, but they do not affect the interim posting
calculation. Table 28/29 rate calculations, format 14.1 sales-register output,
PDB export, legacy-table import, and output parity remain open. The manual's
M/V/F/C voucher conversion now uses the shared conversion engine, but its
arithmetic parity and sales-register currency mapping remain unverified.

## Generate a purchase voucher

Add voucher dimensions and purchase-register fields to the journal, then
prepare one voucher from its header and detail CSVs:

```sh
contable tablas-generales emitir CTG.csv > general-tables.csv
contable ctmovi09 preparar-journal journal.csv > journal-purchases.csv
contable ctmovi09 generar-provision purchase-accounts.csv purchase-documents.csv \
  purchase-subjournals.csv purchase-settings.csv accounts.csv annexes.csv \
  document-types.csv subjournals.csv centers.csv areas.csv journal-purchases.csv \
  purchase-header.csv purchase-lines.csv - general-tables.csv \
  --system-settings CTG.csv > voucher.csv
contable comprobantes registrar-auto periods.csv states.csv \
  journal-purchases.csv voucher.csv accounts.csv numbering.csv \
  journal-new.csv states-new.csv numbering-new.csv subjournals.csv \
  centers.csv annexes.csv document-types.csv
```

The header CSV has one row with these columns:

```csv
date,voucher,payable_account,subjournal,provider,ruc,provider_name,document_type,document_number,document_date,due_date,reference_annex,cost_center,area,document_reference_2_type,document_reference_2_number,document_reference_2_date,net_amount,igv_amount,igv_rate,isc_amount,total_amount,igv_annex,isc_annex,deduction_number,deduction_date,deduction_amount,tax_rate_type,tax_rate,tax_base,payment_method,memo,detail_memo
2025-01-15,AUTO,421001,08,P001,-,-,01,F001-000123,2025-01-10,2025-02-10,-,-,-,-,-,-,100.00,18.00,18.00,0.00,118.00,-,-,-,-,0.00,-,-,-,-,Factura F001-000123,Compra enero
```

The detail CSV can contain multiple expense or asset lines:

```csv
account,side,amount,annex,cost_center,area,due_date,reference_annex,document_type,document_number,document_date,document_reference_2_type,document_reference_2_number,document_reference_2_date,payment_method,account_tax_rate_type,memo,account_tax_rate,account_tax_base
630101,D,100.00,-,-,-,-,-,-,-,-,-,-,-,-,-,Suministros de oficina,-,-
```

The 32-column header accepts an optional `detail_memo` column after `memo`.
The header `memo` is the manual's general voucher glosa. When it is empty, the
generator builds the default from the supplier and document or reference
identity. It writes that value as `voucher_description` on each generated row
for standard registration. `detail_memo` supplies a shared movement glosa for
the generated and detail rows. A detail row's `memo` overrides it. When both
movement fields are empty, the generator uses the supplier and document or
reference identity as the movement glosa, matching the manual's automatic
format. Conversion fields may follow either header format, so 32-, 33-, 36-,
and 37-column purchase headers remain valid.

`voucher` may be `AUTO` for automatic numbering. The payable account selects
MN or US currency from `purchase-accounts.csv`. The supplier must exist in the
P annex. A named supplier takes its name and RUC from that annex; the generic
supplier needs `provider_name` and an eleven-character `ruc` value. Enter an
RUC as eleven digits or a DNI as three leading spaces followed by eight
digits; the `000`-prefixed DNI form shown in §5.3 is also accepted. The
document type and subjournal must appear in their purchase catalogs and in
Tables 06 and 02.
The §5.3 purchase-provision workflow emits the IGV line on the configured
document side, an ISC line when its amount is positive, the payable line on the
opposite side, and the supplied detail lines. The detail amounts must sum to
`net_amount`, and the entered
`total_amount` must equal net plus IGV plus ISC. The manual does not define the
ISC arithmetic or tax rounding rule; this reconciliation is an explicit
interim contract, so calculation parity remains partial. The generator posts
the entered detraction amount to the configured detraction account with the
Table 53 `DETDOC` document type when Table 93 `PUDETRA` is enabled, a
detraction number is present, IGV is positive, and the document total is
strictly greater than the
configured minimum. The minimum is stored in MN. For US vouchers, Contable
divides it by the voucher exchange rate and rounds to two decimals using
midpoint-to-even rounding, matching the recovered .NET handler. The entered
detraction amount is separate from this threshold; the generator emits the
detraction row even when its amount is zero. The manual §4.11 p.309 describes
comparing the detraction amount; recovered `frmCTMOVI09` instead compares
`txtIMPORTE` (the document total) with the 4 UIT minimum. Contable follows the
recovered handler, so this
conflict remains partial pending a populated legacy comparison. A US voucher
with a positive minimum and detraction number needs a resolved exchange rate.
The manual does not state the US conversion rule.
Recovered `frmCTMOVI09` preserves the full payable line, then adds a detraction
line and an offset line to the payable account. The detraction line uses the
Table 53 `DETDOC` side except for invoice types `NA` and `PA`, which use debit.
The offset uses the side opposite the invoice document side. Recovered
`frmCTMOVI09` writes document references and due dates onto the payable,
detraction, and offset rows. Contable preserves those values even when the
chart account does not require them.
Any detraction data requires Table 93 `PUDETRA=S`; without an
active setting, the command rejects the entry. Pass the raw CTG export with
`--system-settings`. Legacy parity remains partial because the manual and
recovered handler describe different threshold operands, and no populated
legacy comparison is available.
The generator stores RUC, supplier name, document dates, tax amounts, rate, and
deduction fields in the `purchase_*` journal columns added by
`preparar-journal`. It copies
`account_tax_rate_type` to `tax_rate_type` for a detail account whose chart
setting requires a rate selection. Append `account_tax_rate,account_tax_base`
to the detail header to store the selected rate and base on that journal line.
The selected rate code must exist in the Table 28 or 29 chosen by the chart
account's setting. For Table 29, an omitted rate comes from characters 56–60
of the catalog description, as specified by manual §4.3. For Table 28, the
manual does not define the rate's storage format, so provide
`account_tax_rate`. A selected rate code requires `account_tax_base`. The
generator stores these values; it does not calculate IGV, detraction, or
perception amounts from them. An explicit `account_tax_rate` is retained
without comparison to the table value. Purchase-header `tax_rate` and
`tax_base` supply the rate and base for generated lines whose accounts require
them, and remain in purchase metadata. Pass the catalog after the optional
conversion-rate file; use `-` when conversion rates are not needed. The catalog
is optional when the header and detail contain no tax-rate codes.
It checks cost-center and area codes against `centers.csv` and
`areas.csv`. Voucher registration checks annexes, document references, and
cost-center requirements again. For conversion, append
`conversion_type,rate_date,rate_selection,custom_rate` after the 32 purchase
header columns, or after the optional `detail_memo` column. The shared
converter maps M to daily buy and V to daily sell, C to `custom_rate`, and F to
`rate_date` with `rate_selection=buy|sell`. Pass the
rate CSV immediately before the optional general-table catalog for M/V/F; use
`-` when the rate file is not needed but the catalog is supplied. C and
unconverted vouchers can omit the rate file or pass `-`. The output is
bimonetary and carries shared conversion metadata. The conversion mapping,
calculations, and rounding have not been compared with a legacy voucher.

### Create a CPCARX document association

Port the SQL `frmCTMOVI09.GrabaCartera` path from SQL-table CSV projections:

```sh
contable ctmovi09 crear-cartera CTCOMC.csv CTCOMD.csv CTTABL.csv \
  CPCARX.csv 08 000001 01 F001-000123 ADMIN \
  "2025-01-31 14:30:00" CPCARX_OUT.csv
```

Export `CTCOMC` with `CSUBDIA,CCOMPRO,CCODMON,CTIPCAM`; export `CTCOMD` with
`DSUBDIA,DCOMPRO,DCODANE,DVANEXO,DTIPDOC,DNUMDOC,DDH,DCUENTA,DMNIMPOR,
DUSIMPOR,DFECDOC2,DFECVEN2,DXGLOSA`; and export `CTTABL` with `TCOD,TCLAVE,
TDESCRI`. `CPCARX.csv` must contain the full target table schema. The supplied
SUNAT document type and source document number stand in for the type and number
parsed from the selected attachment filename in the legacy UI. For types other
than `07`, the command maps the SUNAT type through Table 06's description
positions 59–60. The creation timestamp is explicit so the CSV result is
reproducible.

The command validates that the source document belongs to the voucher, then
uses the recovered Table 56 IGV account selection, credit totals, and selected
account-42 and document-reference rows to build the `CPCARX` row. It copies the
`CPCARX` projection and adds the row only when the recovered annex/account/
document key is absent. The legacy query has no row order; the command stops
when its candidate references or account-42 rows disagree on fields used by
the insert. After creating the association, `ctmovi02 adjuntos agregar-utfrec`
can write the binary attachment to the UTFREC and UTIMAV projections. SQL
transaction timing, automatic filename parsing, exact numeric serialization,
and comparison with a populated SQL result remain unverified.

Generate a purchase voucher without IGV input credit (§5.5) with CTMOVF09:

```sh
contable ctmovf09 preparar-journal journal.csv > journal-prepared.csv
contable ctmovf09 generar purchase-accounts.csv purchase-documents.csv \
  purchase-subjournals.csv purchase-settings.csv accounts.csv annexes.csv \
  document-types.csv subjournals.csv centers.csv areas.csv \
  journal-prepared.csv header.csv details.csv - general-tables.csv \
  --system-settings CTG.csv > voucher.csv
```

Use a purchase subjournal configured for purchase-register column `4`. The
header and details use the same CSV columns as §5.3, including optional
`detail_memo`. CTMOVF09 emits the payable
line for `total_amount` and does not emit an IGV account line. User-entered
expense or asset details must sum to `net_amount + igv_amount`, so the
non-creditable IGV remains in cost or expense. A positive ISC amount still
uses the configured ISC account as in the §5.3 generator. The voucher must
balance before output is written. Entering detraction data requires Table 93
`PUDETRA=S` in the raw CTG export passed with `--system-settings`. A posting is
generated only when IGV is positive and the purchase total exceeds the
configured minimum.

The manual does not show a CTMOVF09 sample journal or exact ISC posting detail.
Separate ISC treatment and legacy output parity remain unverified. The
workflow is partial pending comparison with a usable legacy result. Its
purchase header supports the same optional M/V/C/F conversion fields, rate
CSV, and Table 28/29 catalog as CTMOVI09. The catalog is optional when no
tax-rate codes are supplied.

## Account for purchases linked to orders

Prepare the journal with source-order columns, then select receipts and items
for one purchase order:

```sh
contable ctmovi07 preparar-journal journal.csv > journal-orders.csv
contable ctmovi07 generar purchase-accounts.csv purchase-documents.csv \
  purchase-subjournals.csv purchase-settings.csv accounts.csv annexes.csv \
  document-types.csv subjournals.csv centers.csv areas.csv journal-orders.csv \
  purchase-header.csv orders.csv warehouse-receipts.csv order-lines.csv \
  selected-receipts.csv 001 000014 rates.csv general-tables.csv \
  --system-settings CTG.csv > voucher.csv
contable comprobantes registrar-auto periods.csv states.csv \
  journal-orders.csv voucher.csv accounts.csv numbering.csv \
  journal-new.csv states-new.csv numbering-new.csv subjournals.csv \
  centers.csv annexes.csv document-types.csv
```

The order catalog uses `company,number,type,status,currency,provider`. The
`status` value maps `OC_CSITORD`; status `7` is rejected as annulled. The
receipt catalog uses `warehouse,receipt_type,receipt_number,order_company,
order_number,receipt_date,currency`, mapped from the recovered C5 fields. The
selected-receipts file uses `warehouse,receipt_type,receipt_number`.

The order-line file starts with `warehouse`, `receipt_type`,
`receipt_number`, `item`, `inventory_code`, `description`, `quantity`,
`unit_price`, and `currency`. It then uses the purchase-detail columns in
[`DETAIL_HEADERS`](../src/contabilidad/ctmovi09.rs:85), including `account`,
`side`, and `amount`. Append `account_tax_rate,account_tax_base` when a selected
line account uses Tasa 1 or Tasa 2.

`amount` maps C6VALTOT. The `account` and `side` columns carry the resolved
purchase-account mapping. The generator requires the order provider and
currency to match the purchase header. Each selected receipt must belong to
that order and use its currency. Each selected receipt item is recorded in
`source_order_company`, `source_order_number`, `source_receipt_warehouse`,
`source_receipt_type`, `source_receipt_number`, and `source_receipt_item`.
Matched voucher lines also keep the source inventory code, description,
quantity, unit price, amount, and currency. A source item already in the
journal cannot be posted again.

The manual labels §5.10.1 “En desuso.” It does not document the warehouse CSV
layout or item-account mapping. The recovered form rejects order status `7`
and checks order currency. The Rust command also requires the provider to match
the purchase header. Populated legacy posting results and exact voucher parity
remain unverified.

The SQL menu's `CTMOVI41` form exposes the same order-linked purchase fields
and maps to this workflow through `ctmovi41`, using the same CSV arguments as
`ctmovi07`. Its direct CLI regression checks selected receipt/item provenance,
amounts, currency matching against the configured payable account, rejection of
cancelled orders, and source preservation. Its SQL source mapping and
additional tax/detraction fields remain unverified.

## Account for SISPAG purchases linked to orders

Prepare the journal and provide the supplier codes available to SISPAG:

```sh
contable ctmovi31 preparar-journal journal.csv > journal-sispag.csv
contable ctmovi31 generar purchase-accounts.csv purchase-documents.csv \
  purchase-subjournals.csv purchase-settings.csv accounts.csv annexes.csv \
  document-types.csv subjournals.csv centers.csv areas.csv journal-sispag.csv \
  purchase-header.csv sispag-suppliers.csv orders.csv warehouse-receipts.csv \
  order-lines.csv selected-receipts.csv 001 000014 rates.csv general-tables.csv \
  --system-settings CTG.csv > voucher.csv
```

The supplier file has one `provider` column with one SISPAG supplier code per
row. The command's native input contract requires active Table 93 key `SISPAG`
to have value `S`. This gate follows the recovered `93SISPAG` key and S-mode
branch, but their exact configuration semantics are unverified. The command
checks the purchase header's provider against the supplier file, then applies
the same order, receipt, item, currency, and duplicate-posting checks as
CTMOVI07. The purchase lines pass through the shared CTMOVI09 generator.
The CLI regression in `tests/ctmovi31.rs` checks both SISPAG gate failures,
generated order and receipt provenance, and source preservation.

Manual §5.10.2 is marked “En desuso” and gives no workflow. Recovered CTMOVI31
strings include a missing-SISPAG-provider error and a Table 93 account prompt;
the form branches on its SISPAG mode and reads the same C5/C6 warehouse fields
as CTMOVI07. The normalized supplier key is a native choice because its source
field is unknown. The Table 93 account mapping, SISPAG payment output,
warehouse update behavior, and populated legacy voucher parity remain
unverified.

## Account for warehouse entry parts

CTMOVI38 accounts for selected warehouse purchase-entry parts (§5.10.3). Export
the warehouse items as CSV, prepare the journal with source-reference columns,
and select the PE numbers to include:

```sh
contable ctmovi38 preparar-journal journal.csv > journal-parts.csv
contable ctmovi38 generar purchase-accounts.csv purchase-documents.csv \
  purchase-subjournals.csv purchase-settings.csv accounts.csv annexes.csv \
  document-types.csv subjournals.csv centers.csv areas.csv journal-parts.csv \
  purchase-header.csv warehouse-parts.csv selected-parts.csv \
  2025-01-01 2025-01-31 - general-tables.csv \
  --system-settings CTG.csv > voucher.csv
contable comprobantes registrar-auto periods.csv states.csv \
  journal-parts.csv voucher.csv accounts.csv numbering.csv \
  journal-new.csv states-new.csv numbering-new.csv subjournals.csv \
  centers.csv annexes.csv document-types.csv
```

The purchase header accepts the same 32-column format as §5.3, with optional
`detail_memo` after `memo`. To request currency conversion, append these four
columns after the core header and optional `detail_memo`:
`conversion_type,rate_date,rate_selection,custom_rate`. Leave them empty for
an unconverted voucher. `selected-parts.csv` has one `entry_part` column.
The warehouse export has these columns; it contains one row per valued PE item:

```csv
entry_part,entry_date,entry_item,provider,account,side,amount,annex,cost_center,area,due_date,reference_annex,document_type,document_number,document_date,document_reference_2_type,document_reference_2_number,document_reference_2_date,payment_method,account_tax_rate_type,memo
PE-000014,2025-01-12,001,P001,630101,D,100.00,-,-,-,-,-,-,-,-,-,-,-,-,-,Insumos
```

Append `account_tax_rate,account_tax_base` after `memo` when an account uses
Tasa 1 or Tasa 2. The purchase generator applies the same Table 28/29 rate
rules described in [Generate a purchase voucher](#generate-a-purchase-voucher).

Use ISO dates. The command includes selected PE rows whose supplier matches the
purchase header and whose entry date falls within the inclusive range. Each PE
and item pair must be unique. The selected lines pass through the §5.3 purchase
generator, so account dimensions and the net, tax, and total amounts must meet
its rules. It checks selected tax-rate codes against the Table 28/29 catalog.
The §5.3 purchase generator applies the same recovered threshold behavior:
strict document-total comparison, with the 4 UIT minimum converted from MN for
US vouchers using the voucher rate. The manual's threshold wording conflicts
with the recovered handler, so legacy parity remains partial.
Pass the catalog after the optional conversion-rate file; use `-` when
conversion rates are not needed. The catalog is optional when no tax-rate
codes are supplied. The output carries `source_entry_part`, `source_entry_date`,
and `source_entry_item` on each matching voucher line. A PE already present in
those journal columns cannot be posted again.

This CSV boundary replaces the Windows-only link to Real Systems warehouse
software. The recovered manual and binary do not establish the external PE
file schema, item-cost calculation, or exact voucher layout. Those parity
details remain open; the command does not claim to read SISALM or MODCOM DBFs.
The SQL menu's `CTMOVC81` entry exposes this §5.10.3 flow through the
`ctmovc81` command with the same arguments as `ctmovi38`. The recovered SQL
form has purchase header, supplier, currency-conversion, and PE-date controls;
its SQL query and source-field mapping remain unverified.
The optional header columns use the shared voucher conversion rules: M selects
the daily buy rate and V the daily sell rate on the voucher date, C uses
`custom_rate`, and F uses `rate_date` with `rate_selection` set to `buy` or
`sell`. For M, V, and F, pass the rate table immediately before the optional
general-table catalog; use `-` when the rate table is not needed but the
catalog is supplied. Converted output uses `mn_amount` and `us_amount` and
carries the shared conversion metadata. The PE item amounts must already be
valued; this command does not infer warehouse costing or the legacy purchase
calculation.

## Account warehouse entries by document date

The recovered SQL menu exposes CTMOVI48 as “Contabilizacion Entradas Almacen
CB.” Its form has inclusive document-date controls. The `ctmovi48` route uses
the same CSV columns and purchase rules as
[CTMOVI38](#account-for-warehouse-entry-parts), but filters selected PE items
by `document_date`:

```sh
contable ctmovi48 preparar-journal journal.csv > journal-parts.csv
contable ctmovi48 generar purchase-accounts.csv purchase-documents.csv \
  purchase-subjournals.csv purchase-settings.csv accounts.csv annexes.csv \
  document-types.csv subjournals.csv centers.csv areas.csv journal-parts.csv \
  purchase-header.csv warehouse-parts.csv selected-parts.csv \
  2025-01-01 2025-01-31 - general-tables.csv \
  --system-settings CTG.csv > voucher.csv
```

The dates select rows whose `document_date` falls in the inclusive range. The
provider must match the purchase header. The journal records the original PE
number, entry date, and item so it cannot be posted twice through either
warehouse-entry route. Amounts must already be valued; CTMOVI48 does not import
warehouse DBFs or calculate item costs. The recovered form does not establish
the SQL query, source-field mapping, selection details, or exact voucher layout.
The direct CLI regression selects PE items on both date boundaries even when
their entry dates fall outside the range, checks generated amounts and source
references, and confirms input files remain unchanged. Those parts of the
legacy behavior remain unverified.

## Generate an import purchase voucher

The recovered 2027 menu exposes CTMOVI36 as “Comprobante de Importación.” The
2015 manual marks §5.10.4 out of use and gives no current field contract. The
CSV path accepts the common purchase header and detail format, plus one row of
import references:

```csv
customs_declaration,liquidation_type,liquidation_destination,purchase_order,shipment,liquidation_memo
DUA-0001,01,,OC-0001,EMB-0001,Importación de repuestos
```

Replace `01` with an active Table 86 key from the general-table export. The
general-table export is required to resolve the destination. Pass `-` in the
optional rates position when the voucher does not use conversion.

Prepare the journal with columns for those source references, then generate the
voucher through the shared purchase accounting rules:

```sh
contable ctmovi36 preparar-journal journal.csv > journal-import.csv
contable ctmovi36 generar purchase-accounts.csv purchase-documents.csv \
  purchase-subjournals.csv purchase-settings.csv accounts.csv annexes.csv \
  document-types.csv subjournals.csv centers.csv areas.csv journal-import.csv \
  purchase-header.csv purchase-details.csv import.csv rates.csv \
  general-tables.csv --system-settings CTG.csv > voucher.csv
```

`purchase-header.csv` and `purchase-details.csv` use the §5.3 formats. The
import file has exactly the six columns shown above and one row. Liquidation
type, purchase order, and shipment are required. Supply the general-table
export with active Table 86 rows. The liquidation type must exist there.
Contable fills `liquidation_destination` from that row's description; a
supplied description must match. Customs declaration and liquidation memo are
preserved when supplied. Generated rows retain the invoice fields from the
common purchase header. Each generated row also keeps its pre-conversion
amount in `legacy_dimport`. With conversion, the output carries separate
`mn_amount` and `us_amount` values alongside it. The shared generator validates
account, provider, document, currency, tax, conversion, and voucher balance
rules.

This is partial coverage. The command consumes normalized CSV and does not
read ALMOVC, ALIMPCI, or ALIMPDI DBFs. The recovered form opens ALIMPCI and
ALIMPDI when ALMOVC exists, then appends and writes records from its form
inputs; it does not traverse those tables as import sources. The generated
purchase detail amount maps to legacy `DIMPORT`; import tax and liquidation
account mapping, populated legacy comparison, and exact screen parity remain
open.

Generate a cash-purchase voucher (§5.4) through the sample menu module CTMOVI43:

```sh
contable tablas-generales emitir CTG.csv > general-tables.csv
contable ctmovi43 preparar-journal journal.csv > journal-prepared.csv
contable ctmovi43 generar purchase-accounts.csv purchase-documents.csv \
  purchase-subjournals.csv unaffected-accounts.csv purchase-settings.csv \
  accounts.csv annexes.csv document-types.csv subjournals.csv \
  centers.csv areas.csv journal-prepared.csv header.csv purchases.csv \
  extra-details.csv - general-tables.csv other-tax-accounts.csv \
  --cash-subjournals cash-purchase-subjournals.csv > voucher.csv
```

`ctmovi43` follows the recovered menu entry for this workflow. `ctmovi45` is
also accepted as the detail-module name. SQL distribution module `ctmovi70`
uses the same CSV schema and generator.

`header.csv` has one row:

```csv
date,voucher,subjournal,currency,cancellation_account,cancellation_annex,cancellation_cost_center,cancellation_area,cancellation_due_date,cancellation_reference_annex,cancellation_document_type,cancellation_document_number,cancellation_document_date,cancellation_document_reference_2_type,cancellation_document_reference_2_number,cancellation_document_reference_2_date,cancellation_payment_method,cancellation_memo,voucher_description
2025-01-15,000001,08,MN,101101,-,-,-,-,-,VR,000001,2025-01-15,-,-,-,-,Cancelación compra contado,Compras caja chica
```

The header format remains valid without `voucher_description`. Append it after
`cancellation_memo` to set the 30-character general voucher glosa. The
generator repeats it across the generated rows for voucher registration.

`purchases.csv` uses one row per register document. Append the four final
columns to the original or conversion-enabled format to enter the recovered
form's ICBPER and other-tax fields:

```csv
account,unaffected_account,provider,ruc,provider_name,document_type,document_number,document_date,due_date,document_currency,purchase_column,taxable_base,unaffected_base,igv_amount,perception_amount,total_paid,igv_rate,account_tax_rate_type,igv_annex,reference_annex,cost_center,area,document_reference_2_type,document_reference_2_number,document_reference_2_date,payment_method,memo,conversion_type,rate_date,rate_selection,custom_rate,icbper_account,icbper_amount,other_tax_account,other_tax_amount
632101,-,P001,20123456789,-,01,F001-000001,2025-01-10,-,MN,1,5400.00,0.00,972.00,0.00,6372.00,18.00,-,-,-,200,-,-,-,-,-,Suministros,,,,,-,0.00,-,0.00
```

CTMOVI45 rejects document type `RH`. The manual directs honorarios receipts to
the honorarios workflow (§5.4, p.114).

The provider must exist in the annex type configured by `reference_annex_type`;
older settings without that value use P. A named provider uses the annex name
and identifier; the generic provider requires `provider_name` and an
11-character RUC or DNI. Enter a DNI as three leading spaces followed by eight
digits, as specified in §5.4.

Each purchase row's `memo` is its movement glosa. CTMOVI45 copies it unchanged
to each generated line for that document. An empty `memo` uses the automatic
supplier and document-reference glosa. The manual does not specify the
cash-purchase default for an empty movement glosa, so this fallback is a native
choice. Extra-detail rows use their own `memo`, and the cancellation row uses
`cancellation_memo`.

The original 27-column format remains valid. To enable per-document conversion,
append `conversion_type,rate_date,rate_selection,custom_rate`. The voucher
header currency is the posting currency; `document_currency` is the source
currency of that register document. If they match, leave all four conversion
fields empty. If they differ, select M (daily buy), V (daily sell), C (custom
rate), or F (buy/sell on `rate_date`). F also requires `rate_selection` to be
`buy` or `sell`; C uses only `custom_rate`. When any document uses M, V, or F,
pass the rate-table CSV after the optional details CSV. Pass the general-table
catalog after the optional rate-table CSV; use `-` when the conversion-rate
file is not needed. A nonblank `account_tax_rate_type` must match Table 28 or
29 according to the chart account's tax-rate setting. The catalog is optional
when no tax-rate codes are supplied. One voucher may include documents in
either source currency.

The appended columns are `icbper_account,icbper_amount,other_tax_account,
other_tax_amount`. Positive ICBPER requires an existing non-title chart
account. Positive `other_tax_amount` requires its account in
`other-tax-accounts.csv`, created with
`contable ctcomp01 inicializar otros-impuestos`. Add that catalog after the
optional general-table catalog. Use `-` when no other-tax catalog or entries
are needed. Both amounts post on the purchase document's configured side and
are included in `total_paid`. The monthly workpaper reports their sum as
`other_taxes_amount`.

Use `-` for blank optional values. `extra-details.csv` has the same 17-column
format as the §5.3 detail CSV; it may contain only its header when no extra
lines are needed. To preserve the manual's detail-level tax rate and base,
append `tax_rate,tax_base` to that header. The existing 17-column format stays
valid. Supply both fields or neither. They require a nonblank
`account_tax_rate_type`, which is validated against Table 28 or 29 based on the
chart account. Supply the rate from the selected table; the current Table 28/29
catalog validates the code but does not provide its percentage. The rate and
base are stored as purchase metadata on that line; they do not calculate a
detraction amount or create a detraction posting.

The one-row header identifies the voucher and the account that cancels the
cash purchases. `purchases.csv` records the purchase account and register
column, supplier and document identity, taxable and unaffected bases, IGV,
perception, ICBPER, other taxes, total paid, and account dimensions. For an
unaffected base, select an account from `unaffected-accounts.csv`; CTMOVI45
emits it separately from the taxable purchase account. The generator emits
the configured cash-purchase IGV and perception accounts, plus selected
ICBPER and other-tax accounts, on the document type's configured side. It
adds the cancellation row on the opposite side. It requires
`total_paid = taxable_base + unaffected_base + igv_amount + perception_amount
+ icbper_amount + other_tax_amount` in the document currency. For documents
whose currency differs from the voucher, CTMOVI45 converts each of those six
amounts separately through the shared M/V/C/F converter, then recomputes
`total_paid` in voucher currency. It balances the complete journal before
writing output. `extra-details.csv`
uses the standard purchase detail columns for journal lines that should not
appear in the purchase register. The generated register lines retain the
selected purchase column, both base amounts, subtotal, perception, ICBPER,
other tax, total paid, provider, cost center, area, source document currency,
and applied conversion metadata in `cash_purchase_*` journal columns. Register
amount fields are in voucher currency after conversion.

The manual describes exchange conversion for each purchase document, but its
exact component rounding and total calculation are not confirmed against a
populated legacy result. The recovered CTMOVI45 form has ICBPER and other-tax
account and amount controls. It has no detraction number, date, or amount
controls; the manual's minimum detraction setting does not establish cash
purchase detraction postings. Multiple document-side combinations in one
voucher, conversion rounding, tax posting parity, and exact legacy output
remain unverified. The cash-purchase workflow remains partial.

Generate a monthly purchase-register CSV workpaper (§7.7.2) with CTREGC27:

```sh
contable ctmovi43 preparar-journal journal.csv > journal-purchases.csv
contable ctregc27 generar journal-purchases.csv purchase-subjournals.csv \
  unaffected-accounts.csv 2025-01 MN normal > purchases-normal.csv
contable ctregc27 generar journal-purchases.csv purchase-subjournals.csv \
  unaffected-accounts.csv 2025-01 MN sin-recalculo > purchases-2025-01-mn.csv
contable ctregc27 generar journal-purchases.csv purchase-subjournals.csv \
  unaffected-accounts.csv 2025-01 MN normal \
  --cash-document-types cash-purchase-document-types-new.csv \
  > purchases-cash-filtered.csv
contable ctregc27 generar journal-purchases.csv purchase-subjournals.csv \
  unaffected-accounts.csv 2025-01 MN ajustado 0.15 > purchases-adjusted.csv
```

Select `MN` or `US` to match the legacy currency selector. Run the command once
for each currency and write each result to a separate archive file. The
generator selects voucher dates in the requested month and currency. It omits
journal rows marked `_deleted=true`. It includes purchase provisions using the
register column configured for their subjournal and cash purchase documents
using the column saved by CTMOVI45. It reads stored purchase amounts and rates,
separates provision bases using configured unaffected accounts, combines
cash-purchase ICBPER and other-tax amounts as `other_taxes_amount`, and also
preserves each amount in its own `icbper_amount` or `other_tax_amount` column.
It writes one row per document. An empty `unaffected-accounts.csv` contains
only the `account` header. The output marks
every row `partial` and records the source as `provision` or `contado`. It
includes an initially blank `external_service_document_number` field for the
non-domiciled supplier payment document required by the purchase register. It
also carries the configured `pdb_destination` and `external_purchase` flags
required by the PDB Compras workflow.

`sin-recalculo` retains the stored amounts. `normal` transfers up to S/ 10.00
from each purchase's unaffected base to its taxable base. `ajustado
CENTAVOS_AJUSTE` uses the configured cap instead; for example, `0.15` transfers
at most fifteen cents per purchase. In both modes, the sum of the two bases and
the recorded IGV stay unchanged. The manual documents the S/ 10.00 normal cap
and the adjusted cap, but does not specify whether either applies per document,
voucher, account, or month. Contable applies it per purchase document as its
current native interpretation; legacy aggregation parity remains open.

The full legacy monthly DBF layout, PDB/COA exports, cross-currency source
pairing, and complete legacy register schema remain unimplemented. Month
selection uses journal voucher date; legacy selection and calculation parity
remain unverified. This CSV is an intermediate register workpaper, not the
official printed or electronic purchase book.

## Report cash purchases with CTCOMC01

Generate a CSV detail and review report for cash purchases:

```sh
contable ctmovi43 preparar-journal journal.csv > journal-purchases.csv
contable ctcomc01 generar journal-purchases.csv 2025-02 documento proveedor > compras-contado.csv
typst compile --input data=compras-contado.csv reports/ctcomc01.typ compras-contado.pdf
```

Choose `documento` or `comprobante` to select the month by purchase-document
date or voucher date. Choose `proveedor`, `tipo`, `fecha`, or `subdiario` to
order by supplier/document, document type/number, selected date/type/number, or
subjournal/type/number. The report reads cash-purchase metadata from the journal
and writes detail plus MN and US totals as CSV. It keeps the recorded taxable
and unaffected bases, IGV, ISC, perception, ICBPER, other tax, and paid total.
It does not recalculate amounts. The command defaults to document date and
supplier order, matching the recovered form defaults.

The report includes rows marked with `cash_purchase_register_column` and uses
the stored document and voucher dates. The recovered form confirms its month,
date-basis, and sort controls; the decompile does not establish the full SQL
selection, printed columns, or exact layout. The totals are sums of stored CSV
amounts. Treat the report as partial until those rules are compared with a
populated legacy result.

## Maintain the legacy COA purchase archives

Review the selected month's purchase rows for the legacy CTCOA01 process:

```sh
contable ctcoa01 purchases.csv CTG.csv 2025-02 > coa-purchase-preview.csv
```

The CSV keeps voucher, supplier, document, currency, and stored purchase
amounts. Table 06 maps the internal document type to its SUNAT code, which
labels code 07 as a credit note and code 08 as a debit note. Other mapped codes
remain purchase documents, and rows without a mapped code remain unclassified.
The manual marks the COA-SUNAT process as out of use (§11.7,
p.519). This preview does not create X58CPCOA/X68CPCOA or the legacy ASC file:
the recovered handler's other selection rules and several archive-field
mappings remain unverified. It preserves MN and US amounts separately.

The legacy COA invoice and credit-note archives can be brought into CSV and
maintained without CodeBase:

```sh
contable export cp1252 /data/X58CPCOA.DBF > x58-export.csv
contable ctcoa02 importar x58-export.csv > x58-invoices.csv
contable ctcoa02 listar x58-invoices.csv
contable ctcoa02 consultar x58-invoices.csv 1

contable export cp1252 /data/X68CPCOA.DBF > x68-export.csv
contable ctcoa03 importar x68-export.csv > x68-credit-notes.csv
contable ctcoa03 listar x68-credit-notes.csv
```

`ctcoa02` maintains the recovered 16-column X58 invoice schema. `ctcoa03`
maintains the 20-column X68 credit and debit note schema, including the original
document fields. Create a header with `ctcoa02 inicializar` or
`ctcoa03 inicializar`.
For `agregar` and `modificar`, pass a one-row CSV with the matching headers;
leave the record number blank when adding. The command assigns the next number
above the highest imported record number, including deleted DBF records.
`consultar`, `modificar`, and `eliminar` select records by number. Each command
writes a replacement CSV to standard output and leaves its input unchanged.
`importar` removes records marked `_deleted=true` by `contable export`.

The X58 and X68 field layouts come from the recovered CTCOA01 table definitions
and CTCOA02/03 forms. The CTCOA01 CSV preview above is not an X58/X68 archive.
Legacy ASC output, field-level validation rules, and comparison with populated
legacy archives remain unimplemented or unverified. This CSV maintenance
workflow does not claim current SUNAT format compliance.

## Print the X58 invoice archive with CTCOA04

Render the active X58 invoice rows to CSV, then compile the Typst report:

```sh
contable ctcoa04 x58-invoices.csv > x58-report.csv
typst compile --input data=x58-report.csv reports/ctcoa04.typ x58-report.pdf
```

Prepare `x58-invoices.csv` with `ctcoa02 importar`. CTCOA04 preserves each
active source row and all 16 archive fields. The CSV and report mark parity as
partial. They do not group documents or calculate the legacy report totals.
The manual marks all §11.7 options as out of use; the legacy ASC layout and
selection behavior remain unverified.

## Maintain the X61 supplier archive with CTCOA06

Import the legacy provider table and maintain it as CSV:

```sh
contable export cp1252 /data/X61COAPR.DBF > x61-export.csv
contable ctcoa06 importar x61-export.csv > x61-suppliers.csv
contable ctcoa06 listar x61-suppliers.csv
contable ctcoa06 consultar x61-suppliers.csv 1
```

The archive uses `X61NROREG`, `X61NRORUC`, `X61CINTER`, `X61NOMBRE`, and
`X61ESTADO`. `X61NROREG` is assigned when adding a row. Add or modify with a
one-row CSV using those headers; the RUC field must be unique when adding.
Import removes rows marked `_deleted=true`. The manual marks §11.7 as out of
use. Generate a partial supplier archive from the monthly purchase-register
CSV with CTCOA05:

```sh
contable ctcoa05 purchases-2025-01.csv 2025-01 > x61-suppliers.csv
```

CTCOA05 groups the selected month's purchase rows by RUC and preserves the
supplier name. It leaves `X61CINTER` and `X61ESTADO` blank because the recovered
handler does not establish their values. Review those fields with CTCOA06 before
using the archive. Conflicting names for one RUC fail with an error.

Consult, search, and modify the generated purchase archive with CTREGC22:

```sh
contable ctregc22 listar purchases-2025-01.csv 2025-01 MN > purchases-mn.csv
contable ctregc22 buscar purchases-2025-01.csv 2025-01 MN "Proveedor Demo" \
  > purchases-match.csv
contable ctregc22 consultar purchases-2025-01.csv 2025-01 MN \
  2025-01-04 01 000045 20123456789 01 F001-000123 > purchase-row.csv
contable ctregc22 modificar purchases-2025-01.csv 2025-01 MN \
  2025-01-04 01 000045 20123456789 01 F001-000123 igv_amount 18.00 \
  > purchases-corrected.csv
contable ctregc22 modificar purchases-corrected.csv 2025-01 MN \
  2025-01-04 01 000045 20123456789 01 F001-000123 \
  external_service_document_number S001-00001234 > purchases-final.csv
```

The row key uses month, currency, voucher date, subjournal, voucher, provider,
document type, and document number. `buscar` searches matching-month and
currency rows. `modificar` supports `igv_amount` and
`external_service_document_number`; pass `-` to clear the latter. It writes a
complete new archive to standard output and never changes the input file.
Changing IGV leaves the document total unchanged because the manual does not
specify a recalculation rule. The screen's other fields, full legacy selection,
archive persistence and exact behavior remain unverified. Regenerating the
monthly archive discards maintenance edits, as the manual states.

Prepare the PDB Compras supplier and document review for a period:

```sh
contable ctpdb01 purchases-2025-01.csv annexes.csv CTG.csv 2025-01 \
  20100017491 > pdb-compras-review.csv
typst compile --root . --input data=pdb-compras-review.csv \
  reports/ctpdb01.typ pdb-compras-review.pdf

contable ctpdb01 ordenar purchases-2025-01.csv annexes.csv CTG.csv 2025-01 \
  20100017491 > pdb-compras-ordenado.csv
contable ctpdb01 buscar purchases-2025-01.csv annexes.csv CTG.csv 2025-01 \
  20100017491 20100000001 > pdb-compras-proveedor.csv

contable ctpdb01 consistencia purchases-2025-01.csv annexes.csv CTG.csv \
  2025-01 20100017491 > pdb-compras-consistencia.csv
typst compile --root . --input data=pdb-compras-consistencia.csv \
  reports/ctpdb01.typ pdb-compras-consistencia.pdf
```

The command reads purchase document types from active Table 06 rows in
`CTG.csv`; it takes the two-digit SUNAT code from description positions 59–60.
It excludes type `02` honorarios receipts, groups other documents by provider,
currency, PDB destination, and external-purchase flag, and includes document
details plus the `PJSR`, `PNSN`, and `PNSDOC` checks. The native flags mark a
juridical supplier without RUC, a natural supplier missing a paternal surname,
maternal surname, or given names, and a natural supplier without RUC and a
complete identity document. CAO identity checks require the optional
complementary annex import above. Totals remain separated by stored currency;
the command does not convert US amounts to soles or write the legacy PDB text
file. Grouping by currency, destination, and the external-purchase flag
preserves those values; exact legacy grouping remains unverified.
The review preserves taxable base, unaffected base, IGV, ISC, perception, and
other taxes as separate amounts; older purchase archives without an
`other_taxes_amount` field report zero. Its CSV and Typst output are review
workpapers, not PDB submission files.
Type-specific field mapping, legacy conversion date and rate selection, PDB
text layout, exact legacy ordering, and printed parity remain open. `ordenar`
sorts supplier names using Spanish
letter order, then provider code; the exact legacy collation remains unverified.
`buscar` matches the exact supplier RUC or identity-document number and returns
that supplier's summary and document rows. `ordenar` and `buscar` write the
partial CSV workpaper schema. `consistencia` emits one row for each summarized
supplier with a missing identity field or PJSR/PNSN/PNSDOC flag; its Typst
output hides the totals and document tables. It remains a partial review
report, not an official PDB file.

Create a normalized PDB Compras input file from caller-supplied fields:

```sh
contable ctpdb01 plantilla-pdb > pdb-compras-import.csv
mkdir -p output
contable ctpdb01 exportar-pdb pdb-compras-import.csv 2025-01 20100017491 output/
```

Fill one row for each purchase under the generated 30-column header. It covers
the purchase, voucher, supplier identity, currency, destination, amounts,
detraction and retention, and optional reference document.

`exportar-pdb` writes each input row as a pipe-delimited line with a trailing
pipe and CRLF to `output/C20100017491202501.txt`. It prints the created path.
The output directory must already exist, and the command does not overwrite an
existing file. The CSV must use the exact header and field order. The exporter
copies values unchanged and rejects pipes and control characters. It does not
derive rows from the review workpaper or validate PDB codes, dates, amounts,
destination-specific mapping, or reference-document rules. The field layout
and acceptance by the PDB importer remain unverified, so treat the output as a
partial interchange file until it is compared with a populated legacy export
and accepted by the target importer.

Convert the CTPDB01 purchase review to a soles-denominated workpaper:

```sh
contable ctpdb01 soles rates.csv pdb-compras-review.csv \
  > pdb-compras-soles.csv
typst compile --root . --input data=pdb-compras-soles.csv \
  reports/ctpdb01-soles.typ pdb-compras-soles.pdf
```

The converter reads a full CTPDB01 review CSV. It preserves each source amount,
converts MN amounts unchanged, and converts US amounts with the `sell` rate
whose date matches the document date. It requires that rate for every US detail
row. Supplier summaries combine source currencies after conversion and remain
split by PDB destination and external-purchase status. The date and rate side
are native review choices because the recovered generator does not establish
them. The CSV and [Typst report](../reports/ctpdb01-soles.typ) mark parity
partial. They do not generate the PDB text file.

Prepare the PDB Ventas customer and document review for a period:

```sh
contable ctpdb02 sales-register.csv annexes.csv CTG.csv sales-subjournals.csv \
  2025-01 20100017491 > pdb-ventas-review.csv
typst compile --root . --input data=pdb-ventas-review.csv \
  reports/ctpdb02.typ pdb-ventas-review.pdf

contable ctpdb02 ordenar sales-register.csv annexes.csv CTG.csv \
  sales-subjournals.csv 2025-01 20100017491 > pdb-ventas-ordenado.csv
contable ctpdb02 buscar sales-register.csv annexes.csv CTG.csv \
  sales-subjournals.csv 2025-01 20100017491 20100000001 \
  > pdb-ventas-cliente.csv

contable ctpdb02 consistencia sales-register.csv annexes.csv CTG.csv \
  sales-subjournals.csv 2025-01 20100017491 \
  > pdb-ventas-consistencia.csv
typst compile --root . --input data=pdb-ventas-consistencia.csv \
  reports/ctpdb02.typ pdb-ventas-consistencia.pdf
```

The command reads a CTREGV12 sales archive, current customer annexes, active
Table 06 document codes, and the sales-subjournal PDB destination and external
sale settings. It selects the voucher month, excludes zero-total documents from
customer totals while retaining them as excluded detail, and reports PJSR,
PNSN, and PNSDOC checks. CSV and Typst totals preserve stored MN and US fields
separately. The summary groups by customer, PDB destination, and external-sale
flag so the configured destination remains visible. This grouping is a review
choice; exact legacy grouping is not established. CTREGV11 uses the configured
subjournal flag, which the manual defines as identifying exports; it does not
infer external status from voucher rows. It places external sales bases in the
export field and `INAFECTA` sales-account amounts in the unaffected field.
CTPDB02 does not generate the official PDB text file or convert US amounts to
soles. Document serialization, legacy ordering, and printed parity remain open.
`ordenar` sorts customers by Spanish letter order, then customer code; the exact
legacy collation remains unverified. `buscar` matches the exact customer RUC or
identity-document number and returns that customer's summary and document rows.
`ordenar` and `buscar` write the partial CSV workpaper schema.
`consistencia` emits one row for each summarized customer with a missing
identity field or PJSR/PNSN/PNSDOC flag; its Typst output hides the totals and
document tables. It remains a partial review report, not an official PDB file.

Emit a soles-focused PDB Ventas review from the full CTPDB02 workpaper:

```sh
contable ctpdb02 soles pdb-ventas-review.csv > pdb-ventas-soles.csv
typst compile --root . --input data=pdb-ventas-soles.csv \
  reports/ctpdb02-soles.typ pdb-ventas-soles.pdf
```

The command selects the stored `*_mn` amounts from each sales-register row and
keeps supplier summaries grouped by customer, PDB destination, and external-sale
flag. It does not convert the `*_us` amounts. The manual does not map these
fields to PDB columns, so the CSV and
[Typst report](../reports/ctpdb02-soles.typ) label the work partial. The output
is not an official PDB text file.

Prepare the monthly PDB exchange-rate review for CTPDB04:

```sh
contable ctpdb04 rates.csv 2025-01 20100017491 > pdb-tipo-cambio.csv
typst compile --root . --input data=pdb-tipo-cambio.csv \
  reports/ctpdb04.typ pdb-tipo-cambio.pdf
```

The command selects stored `US` rates whose dates fall in the requested month,
orders them by date, and records the filename `{RUC}.tc`. The CSV and Typst
output preserve the stored purchase and sale values. They are review files.
The recovered form contains a currency combo, but the manual instructs the
operator to enter only the month and the export handler explicitly selects
`US`. The combo's effect on the displayed grid is unresolved, so both public
PDB routes remain US-only. The normalized rate CSV omits the legacy
maintenance date `XDATE`.

Generate the PDB exchange-rate text file in an existing output directory:

```sh
contable ctpdb04 exportar rates.csv 2025-01 20100017491 output/
```

The [CTPDB04 exporter](../src/contabilidad/ctpdb04.rs) writes
`output/20100017491.tc` with one `DD/MM/YYYY|buy|sell|` line per stored `US`
rate in January. It rounds values to three decimals using decimal half-up
rounding and writes CRLF line endings. It refuses to replace an existing file.
The recovered handler selects `US` rates and formats both values to three
decimals; the manual names the `{RUC}.tc` file (manual §11.6.3, pp.517–518;
recovered `frmCTPDB04.GrabaFileTXT` and `Proc_347_11`). The row serialization
and higher-precision rounding are native choices because the recovered output
does not establish them. Acceptance by the PDB importer remains unverified.

Emit a partial, readable §7.7.4.1 purchase-register workpaper with CTREGC23:

```sh
contable ctcomp01 inicializar formato-8-1 > purchase-book-format81.csv
contable ctcomp01 configurar-formato-8-1 purchase-book-format81.csv \
  S S S S S S S N S > purchase-book-format81-selected.csv
contable ctregc23 purchases-final.csv 2025-01 MN 1 \
  --format81 purchase-book-format81-selected.csv > purchase-book.csv
typst compile --root . --input data=purchase-book.csv \
  reports/ctregc23.typ purchase-book.pdf
```

Select `MN` or `US` and one of the six recovered orders: `1` subjournal and
voucher with a subjournal break, `2` document date, `3` voucher date, `4`
provider, `5` subjournal and voucher without a break, or `6` subjournal and
document date with a subjournal break. The CSV includes a total row for the
stored bases and tax amounts. Orders 1 and 6 mark each subjournal group start;
Typst renders that marker as a group label rather than a legacy page break.

The Format 8.1 settings file has one row with the nine recovered flags:
`BASCOL1,BASCOL2,BASCOL3,ISC,OTROST,CPAGOND,DETRAC,RETIR15,ICBPER`. Each value
is `S` or `N`, and at least one `BASCOL` flag must be `S`. The initializer uses
the recovered defaults. The command above enables `ICBPER`; CTREGC23 uses the
flags to hide or show the available ISC, other-tax, external-document,
detraction, and ICBPER columns. The archive stores one taxable base, so the
three selected `BASCOL` flags still print one aggregate base. `CPAGOND` uses
the external service-document field, which starts blank and can be filled with
CTREGC22. The archive has no separate `RETIR15` amount; the Typst report marks
that selected field as unavailable.

This is a partial review report, not the official SUNAT book. CTREGC27 does not
preserve the complete reference-document identity, separate all taxable,
non-taxable, and credit-ineligible base categories, or encode the full DUA
reclassification. CTREGC23's optional COA-Sunat output and Excel export are
not implemented. Annex-type ordering, total calculations, and exact layout
remain unverified against legacy output.

Emit the compact internal purchase-register workpaper (§7.7.6.2) with
CTREGC34:

```sh
contable ctregc34 purchases-final.csv 2025-01 MN 1 > purchase-book-small.csv
typst compile --root . --input data=purchase-book-small.csv \
  reports/ctregc34.typ purchase-book-small.pdf
```

Select `MN` or `US` and one of the six order choices recovered from CTREGC34's
form. The manual lists four choices. The report shows document and due dates,
type and number, provider name, purchase column, stored taxable and unaffected
bases, total, and accounting voucher. Its exchange-rate column is blank because
the monthly purchase archive does not store that value. This internal report
is partial; its calculations, ordering details, and printed layout remain
unverified.

Emit the non-Peru Libro de Compras IVA workpaper with CTREGC35:

```sh
contable ctregc35 purchases-final.csv 2025-01 MN 1 > libro-compras-iva.csv
typst compile --root . --input data=libro-compras-iva.csv \
  reports/ctregc35.typ libro-compras-iva.pdf
```

Choose `MN` or `US` and one of the five recovered order choices: subjournal
and voucher with a break, document date, voucher date, provider, or subjournal
and voucher without a break. The workpaper reuses CTREGC23's monthly purchase
fields and stored amount totals. Manual §12.14 says this report group is not for
use in Peru and §12.14.1 does not document CTREGC35's columns or calculations;
those rules and the printed layout remain partial.

Create a partial CTREGC10 project and cost-center workpaper from finalized
journal rows:

```sh
contable ctregc10 states.csv journal.csv accounts.csv annexes.csv centers.csv \
  PROJECT_START PROJECT_END CENTER_START CENTER_END \
  2025-01 2025-12 ES > project-purchases.csv
typst compile --root . --input data=project-purchases.csv \
  reports/ctregc10.typ project-purchases.pdf
```

Project bounds use the configured reference-annex codes in the selected
accounts. Center bounds are inclusive, and the selected months are inclusive.
`ES` or `EN` selects report-language labels. The workpaper verifies finalized
voucher hashes, preserves each matching journal movement, and groups MN and US
debits and credits by reference-annex type and code, center, regular annex type
and code, and account. It currently
includes all matching movements: the recovered Table 93 `TANEP` purchase rule
is not implemented, and the link between the project selector and reference
annex codes is a native interpretation. Legacy purchase criteria, amount
formulas, group breaks, and print layout remain unverified.

Prepare the CTREGC36 PRA purchase workpaper from normalized purchase and
cost-center rows:

~~~
contable ctregc36 PRA_PURCHASES.csv 2025-01 1 0042 > pra-purchases.csv
typst compile --root . --input data=pra-purchases.csv \
  reports/ctregc36.typ pra-purchases.pdf
~~~

The input CSV must contain these columns:

~~~
register_month,subdia,compro,serdoc,numdoc,fecdoc,ruc,nombre,usafec,tipcam,mnigv,dimport,rubro,cuenta,cencos,dxglosa,tipdoc
~~~

Use YYYY-MM for register_month and YYYY-MM-DD for fecdoc. The remaining
values are kept as strings. register_month identifies the month used by the
legacy form; it is required in this normalized input because the recovered
temporary report row does not retain that selection key.

The form accepts an order number and a constancia number; the command carries
those values into the report header. The workpaper includes every input row
for the selected month and sorts by rubro, fecdoc, subdia, and compro, matching
the recovered temporary-table index. The output preserves the source field
names for the purchase amounts and exchange rate instead of converting or
adding them.

Manual §12.14 says Reportes Varios is not for use in Peru. Section §12.14.2
names the PRA report but gives no calculation rules. Recovered code prints
group headings and subtotal lines; its account filters, allocation mapping,
and amount behavior are not fully established. This workpaper therefore does
not reproduce those filters or totals. Legacy selection and printed parity
remain unverified.

Prepare the CTREGC37 financial-control workpaper from normalized journal,
account, annex, exchange-rate, and cheque rows:

~~~
contable ctregc37 PRA_CONTROL.csv 2025-01 42101 > pra-control.csv
typst compile --root . --input data=pra-control.csv \
  reports/ctregc37.typ pra-control.pdf
~~~

The input CSV must contain these columns:

~~~
dfeccom2,dsubdia,dcompro,dcuenta,dcodane,dcodane2,dnumdoc,dtipdoc,dcodmon,dimport,ctipcam,dmnimport,ddh,dxglosa,ch_cnomche,ct_cnumcta,ct_cdescta,ct_cdescor,ct_ccodmon
~~~

Normalize dfeccom2 as YYYY-MM-DD. The command selects rows whose DFECCOM2
month matches YYYY-MM and whose DCUENTA matches the account. It retains the
input order and carries all source fields into the CSV. Amounts, exchange
rates, debit/credit marks, and annex references remain raw strings.

The recovered form asks for year-month and account number. Recovered code
also opens journal, account, annex, currency, exchange-rate, and cheque data.
It includes special handling for selected subjournals and foreign-currency
amounts, but the complete selection and conversion rules are not established.
This report does not reproduce those rules or totals. Manual §12.14 says
Reportes Varios is not for use in Peru; §12.14.2 gives no report calculations
or printed layout. Parity remains partial.

Emit the purchase-register report with deduction details (§7.7.6.3) with
CTREGC44:

```sh
contable ctregc44 purchases-final.csv 2025-01 MN 1 > purchase-deductions.csv
typst compile --root . --input data=purchase-deductions.csv \
  reports/ctregc44.typ purchase-deductions.pdf
```

Select `MN` or `US` and one of six orders recovered from the CTREGC44 form.
The manual lists four choices. The report adds the stored deduction number and
date to purchase rows that match the month and currency. Its total row sums the
stored base, IGV, unaffected, and total columns. It reads these fields from the
existing archive and does not change it. The recovered form also has a
COA-SUNAT option; that output is not included. The archive stores no exchange
rate or provider annex type, so cross-currency conversion and exact
provider-annex ordering are not reproduced. This internal report is partial;
selection, calculations, and printed layout remain unverified.

Prepare the reintegro input for CTREGC45 (§7.7.6.4):

```sh
contable ctregc45 preparar purchases-final.csv 2025-01 > reintegro.csv
```

Enter a reviewed amount in `manual_reintegro_amount` for each purchase with
supporting evidence. Keep the field blank when no amount is available. Emit the
selected month and currency:

```sh
contable ctregc45 emitir purchases-final.csv reintegro.csv 2025-01 MN \
  > purchase-reintegro.csv
typst compile --root . --input data=purchase-reintegro.csv \
  reports/ctregc45.typ purchase-reintegro.pdf
```

The CSV template includes each archive data-row number and purchase identity so
duplicate purchase rows can be annotated separately. The report preserves its
stored base, IGV, and total, then subtotals only reintegro amounts entered in the
template. A blank amount remains unknown and is never treated as zero. A stored
purchase total is emitted only when every selected row has a value for that
field; otherwise its total stays blank.
The manual describes reintegro columns but does not establish eligibility,
calculations, or report controls; this is a manual-entry workpaper, not an
automated tax calculation or a legacy-parity claim.

Prepare the currency annotations for CTREGC04 (§7.7.6.5):

```sh
contable ctregc04 preparar purchases-final.csv 2025-01 US > ctregc04-us.csv
```

For each cross-currency purchase, review and enter `usd_total` and
`exchange_rate`. The template carries a stored US total forward for US-source
rows. Emit the small-format workpaper using one of the six sort keys recovered
from the form. Orders 1 and 6 show a subjournal label at each break:

```sh
contable ctregc04 emitir purchases-final.csv ctregc04-us.csv \
  2025-01 US 1 > purchase-bimoneda.csv
typst compile --root . --input data=purchase-bimoneda.csv \
  reports/ctregc04.typ purchase-bimoneda.pdf
```

The output preserves all monthly archive rows and keeps native totals grouped by
source currency. It does not calculate MN-to-US conversions. The manual's
boleta subtotal option is not reproduced because the available archive does not
expose a verified boleta classification rule. Exchange-rate selection, the
conversion formula, and exact legacy layout remain unverified.

Compare stored purchases by provider with CTLIST14 (§7.7.6.6):

```sh
contable ctlist14 purchases-final.csv 2025-01 2025-12 MN > provider-purchases.csv
typst compile --root . --input data=provider-purchases.csv \
  reports/ctlist14.typ provider-purchases.pdf
```

The report groups archive `total_amount` by provider and accounting month for
the selected currency. Its twelve-month maximum follows the recovered report
structure. The 2015 manual says CTLIST14 stopped being used after the DAOT
Compras process was added. The manual does not define its calculation or layout;
the provider key, amount formula, ordering, and legacy output parity remain
unverified.

Emit the purchase register by category (area) (§7.7.6.7) with CTREGC38:

```sh
contable ctregc38 journal-purchases.csv accounts.csv areas.csv \
  2025-01 MN 001 099 > purchase-by-area.csv
typst compile --root . --input data=../purchase-by-area.csv \
  reports/ctregc38.typ purchase-by-area.pdf
```

The journal needs the `purchase_*` columns written by `ctmovi09` and the
`area` column. The report selects voucher month, currency, and an inclusive
area range. It includes asset and expense accounts configured with
`requires_area=S`. It shows each selected journal amount and keeps debit and
credit totals separate. The document IGV is shown as a reference and is not
allocated to areas. The recovered source does not establish the IGV allocation
formula, exact account selection, or printed layout, so this workpaper remains
partial.

Prepare the DUA reclassification worksheet for §7.7.4.2 with CTREGC28:

```sh
contable ctregc28 preparar purchases-final.csv 2025-01 \
  > dua-reclassification.csv
contable ctregc28 emitir purchases-final.csv dua-reclassification.csv \
  2025-01 MN 1 > purchase-book-dua.csv
typst compile --root . --input data=purchase-book-dua.csv \
  reports/ctregc28.typ purchase-book-dua.pdf
```

The template contains one row for each purchase in the selected month. Enter
the MN and US reclassification amounts from the supporting purchase record;
the report chooses one currency and one of the six CTREGC23 orders. Empty
amounts remain blank and do not count as zero. The total is a subtotal of the
amounts entered. The supplied decompilation shows the report reading
`VT_MNIMPOR` and `VT_USIMPOR`
(`decompiled.vb:478561–478562, 478951–478952`), but the monthly archive does
not preserve those fields, so this workflow keeps them in a separate CSV
instead of deriving values. This is a partial review report, not the official
SUNAT book; the legacy mapping, selection behavior, and printed layout remain
unverified.

Review annual DAOT purchase totals with `daot-compras` (§11.2):

```sh
contable daot-compras 2025 R \
  purchases-2025-01.csv purchases-2025-02.csv purchases-2025-03.csv \
  purchases-2025-04.csv purchases-2025-05.csv purchases-2025-06.csv \
  purchases-2025-07.csv purchases-2025-08.csv purchases-2025-09.csv \
  purchases-2025-10.csv purchases-2025-11.csv purchases-2025-12.csv \
  --annexes annexes.csv \
  > daot-purchases.csv
typst compile --root . --input data=daot-purchases.csv \
  reports/daot-compras.typ daot-purchases.pdf
```

Pass one CTREGC22 monthly archive for each month from January through December.
Use `R` for supplier totals or `D` to include the source documents under each
supplier. The workpaper excludes document types `RL` and `RH` listed in the
manual. With `--annexes`, it joins each provider to a status-`V` type-P annex,
excludes `person_type=D` (non-domiciled), and marks that filter in the CSV.
Missing provider annexes or person types outside `N`, `J`, or `D` are errors.
Without `--annexes`, it keeps the old unfiltered workpaper and records that the
foreign-provider filter was unavailable. It groups by provider and currency,
preserving the stored taxable base, unaffected base, IGV, and total. It does
not convert US amounts or generate PDTCOMP, COSTOS.TXT, or a PDT 3500 file.
Treat this as a partial review workpaper, not a DAOT declaration.

Search the generated workpaper by exact RUC or document number:

```sh
contable daot-compras buscar daot-purchases.csv ruc 20123456789 \
  > daot-search.csv
contable daot-compras buscar daot-purchases.csv document_number F001-123 \
  > daot-search.csv
```

Document-number search requires detail mode (`D`). RUC search returns the
matching supplier totals and their details when present. Document-number search
returns each matching document and its supplier total. The search result adds
`search_field` and `search_value` columns and is for inspection; pass the
original workpaper to the Typst report.

Review the supplier annex consistency checks from CTPDT01 (§11.2):

```sh
contable ctpdt01 consistencia 2025 annexes.csv \
  purchases-2025-01.csv purchases-2025-02.csv purchases-2025-03.csv \
  purchases-2025-04.csv purchases-2025-05.csv purchases-2025-06.csv \
  purchases-2025-07.csv purchases-2025-08.csv purchases-2025-09.csv \
  purchases-2025-10.csv purchases-2025-11.csv purchases-2025-12.csv \
  > ctpdt01.csv
typst compile --root . --input data=ctpdt01.csv reports/ctpdt01.typ ctpdt01.pdf
```

The annex CSV should include complementary CAO fields. The workpaper checks
legal-person RUC and natural-person names and identity-document data using the
manual's PJSR, PNSN, and PNSDOC conditions. It selects suppliers found in the
year's monthly purchase archives and excludes `RL` and `RH` documents. It marks
only suppliers with missing person data, failed checks, unsupported person
types, or archive/current-annex identity conflicts. The normalized annex data
preserves `legacy_cao_atippro`, but this workflow does not interpret its code
or apply the foreign-provider filter. The workpaper does not generate the
legacy PDTCOMP, COSTOS.TXT, or PDT 3500 outputs.

Review annual DAOT sales totals with `daot-ventas` (§11.3):

```sh
contable daot-ventas 2025 R \
  sales-2025-01.csv sales-2025-02.csv sales-2025-03.csv \
  sales-2025-04.csv sales-2025-05.csv sales-2025-06.csv \
  sales-2025-07.csv sales-2025-08.csv sales-2025-09.csv \
  sales-2025-10.csv sales-2025-11.csv sales-2025-12.csv \
  --annexes annexes.csv \
  > daot-sales.csv
typst compile --root . --input data=daot-sales.csv \
  reports/daot-ventas.typ daot-sales.pdf
```

Pass one CTREGV12 monthly archive for each accounting month from January
through December. The report includes rows whose document date falls in the
requested year and groups totals by customer in soles, using the stored MN
amounts from CTREGV12. Detailed rows retain the invoice currency. The report
does not recalculate exchange rates. The archive lacks annex person type, so
the foreign-customer filter cannot be applied without `--annexes`. With that
option, it joins each customer to a status-`V` type-C annex, excludes
`person_type=D` (non-domiciled), and marks the filter in the CSV. Missing
customer annexes or person types outside `N`, `J`, or `D` are errors. Without
`--annexes`, it keeps the old unfiltered workpaper and records that the filter
was unavailable. The report does not maintain annex data or generate PDTVENT,
INGRESOS.TXT, or a PDT file. Treat this as a partial review workpaper.

Review the customer annex consistency checks from CTPDT02 (§11.3):

```sh
contable ctpdt02 consistencia 2025 annexes.csv \
  sales-2025-01.csv sales-2025-02.csv sales-2025-03.csv \
  sales-2025-04.csv sales-2025-05.csv sales-2025-06.csv \
  sales-2025-07.csv sales-2025-08.csv sales-2025-09.csv \
  sales-2025-10.csv sales-2025-11.csv sales-2025-12.csv \
  > ctpdt02.csv
typst compile --root . --input data=ctpdt02.csv reports/ctpdt02.typ ctpdt02.pdf
```

The command reuses the annual sales archive selection from `daot-ventas`, then
checks customer annex identity data with the manual's PJSR, PNSN, and PNSDOC
conditions. The report lists only customers with missing person data, failed
checks, unsupported person types, or archive/current-annex identity conflicts.
It preserves `legacy_cao_atippro` as source data but does not interpret that
code, so the foreign-customer filter remains unapplied. It does not generate
PDTVENT, INGRESOS.TXT, or a PDT 3500 file.

Review annual sales by document type, series, and month with `ctpd3550` (§11.4):

```sh
contable ctpd3550 2025 20123456789 \
  sales-2025-01.csv sales-2025-02.csv sales-2025-03.csv \
  sales-2025-04.csv sales-2025-05.csv sales-2025-06.csv \
  sales-2025-07.csv sales-2025-08.csv sales-2025-09.csv \
  sales-2025-10.csv sales-2025-11.csv sales-2025-12.csv \
  > ctpd3550.csv
typst compile --root . --input data=ctpd3550.csv \
  reports/ctpd3550.typ ctpd3550.pdf
```

Pass twelve CTREGV12 monthly archives in January–December order. Use `-` for a
month with no archive. The workpaper selects rows whose document date is in the
requested year, shows months with no included sales documents, and groups the
stored `VT_MNTOTAL` and `VT_MNAFEC` values by document type, series, and
document month. It also lists the source archive month for each detail row.
The recovered `CTPD3551` code exposes the source fields and the `CTPD3550`
summary key, but not the complete accumulation formula. The workpaper does not
generate the legacy `3550<RUC>.TXT` import file because its exact layout has not
been recovered. Treat the CSV and Typst report as partial review output, not a
PDT import file.

Emit the cash-purchase report (§5.13.7) for a voucher month:

```sh
contable ctcomco1 journal.csv 2025-01 proveedor > purchases.csv
typst compile --root . --input data=purchases.csv \
  reports/ctcomco1.typ purchases.pdf
```

Choose `proveedor` to sort by provider code, document type, and number;
`documento` to sort by type and number; `fecha` to sort by document date, type,
and number; or `subdiario` to sort by subjournal, type, and number. The month
filters by journal voucher date. The report includes rows with a nonempty
`cash_purchase_register_column` and reads the provider name and RUC captured in
`purchase_provider_name` and `purchase_ruc`. It shows document issue and due
dates, voucher, sequence, register column, currency, bases, IGV, perception,
and total paid. CTMOVI45 may repeat the same register values on the taxable and
unaffected rows for one document; matching rows collapse into one report entry
and conflicting copies fail. The report derives IGV as
`cash_purchase_subtotal - taxable_base - unaffected_base` and requires
`total_paid = cash_purchase_subtotal + perception`. The native cash-purchase
workflow does not store per-document exchange rates, and exact legacy output
parity remains unverified.

Emit the bimonetary journal book for a subjournal range:

```sh
contable ctdiar01 journal.csv accounts.csv subjournals.csv 00 99 \
  > ctdiar01.csv
typst compile --root / --input data=/path/to/ctdiar01.csv \
  --input subjournal-start=00 --input subjournal-end=99 \
  reports/ctdiar01.typ ctdiar01.pdf
```

The report shows each voucher line in MN and US debit and credit columns.
Voucher totals default to `S`, matching the checked option in the Concar CB
v2.2 manual. To hide totals, pass `N` after the subjournal range and compile
with `--input voucher-totals=N`. The workpaper accepts `currency,amount` and
`mn_amount,us_amount` journal schemas. The manual does not specify row order or
exact print layout; those remain unverified. Rows marked `_deleted=true` are
omitted.

Emit the single-currency journal report by subjournal:

```sh
contable ctdiar02 journal.csv accounts.csv subjournals.csv MN 00 99 principal \
  S N states.csv > diario.csv
typst compile --root / --input data=/path/to/diario.csv \
  --input company="Example Company" \
  --input company_extended="Example Company S.A.C." \
  reports/ctdiar02.typ diario.pdf
```

Select `MN` or `US`, an inclusive subjournal range, `principal` or
`movimientos` for the glosa, and `S` or `N` for voucher totals and the extended
company name. Pass `-` for states when using movement glosas. The CSV groups
movement, voucher, subjournal, and general totals, omitting `_deleted=true`
journal rows. The report accepts both `currency,amount` and `mn_amount,us_amount`
journal schemas and emits only the selected currency. Before filtering, it
validates journal structure, chart references, and voucher balance. Legacy
order and print layout remain unverified.

Emit the journal summarized by account prefix with the CTDIAR03 workpaper:

```sh
contable ctdiar03 journal.csv accounts.csv MN 2 > diario-resumido.csv
typst compile --root / --input data=diario-resumido.csv \
  reports/ctdiar03.typ diario-resumido.pdf
```

The command selects `MN` or `US` and groups account codes at two, three, or
eight characters, matching the recovered form's account-level choices. It
sums debit and credit amounts for journal lines in the selected currency and
accepts both `currency,amount` and `mn_amount,us_amount` journal schemas. It
omits rows marked `_deleted=true`. CSV and Typst replace the legacy print,
screen, and text outputs. The workpaper is partial. Currency selection,
group-name fallback, ordering, and printed layout have not been compared with
the legacy program.

Create a readable Format 5.1 journal workpaper:

```sh
contable ctlibr51 journal.csv accounts.csv subjournals.csv states.csv \
  MN 00 99 principal S S S 2026-12-06 > formato-51.csv
typst compile --root / --input data=formato-51.csv \
  --input company="Example Company" \
  --input company_extended="Example Company S.A.C." \
  reports/ctlibr51.typ formato-51.pdf
```

Choose `MN` or `US`, an inclusive subjournal range, `principal` or
`movimientos` for the glosa, and `S` or `N` for voucher totals, extended
company name, and print date. Pass `-` for `states.csv` when using movement
glosas. If print date is `N`, pass `-` for the date; otherwise pass an explicit
`YYYY-MM-DD` value. This CSV and PDF are a readable workpaper. Use the `ctple51`
command below to generate official PLE 5.1 text. The journal accepts either
`currency,amount` or `mn_amount,us_amount` columns. A bimonetary row is
included only when it has an amount for the selected currency.

Prepare a partial workpaper for the simplified Libro Diario, Format 5.2:

```sh
contable ctlibr52 periods.csv journal.csv accounts.csv subjournals.csv \
  2025-03 MN 00 ZZ > libro-diario-52.csv
typst compile --root / --input data=libro-diario-52.csv \
  reports/ctlibr52.typ libro-diario-52.pdf
```

The selected month must be consolidated. Choose `MN` or `US` and an inclusive
subjournal range. The CSV and Typst report list matching journal movements
and preserve input row order. The journal accepts either `currency,amount` or
`mn_amount,us_amount` columns. Generate official PLE 5.2 text separately with
`ctple52` below. Legacy selection and report-layout parity remain unverified.

Create the Format 3.2 cash and bank account balance workpaper:

```sh
contable ctlibr32 periods.csv states.csv journal.csv accounts.csv rates.csv \
  bank-accounts.csv 2025-03 101101 105102 MN N > libro-inventarios-3-2.csv
typst compile --root / --input data=/path/to/libro-inventarios-3-2.csv \
  --input month=2025-03 --input currency=MN \
  --input company="Example Company" \
  --input company_extended="Example Company S.A.C." \
  reports/ctlibr32.typ libro-inventarios-3-2.pdf
```

The month must be consolidated. Choose an inclusive ledger-account range,
currency `MN` or `US`, and `S` or `N` for the extended company name. The native
command takes `YYYY-MM` so the year is explicit. It emits account balances from
the consolidated trial balance and detail balances by matching journal annex,
ledger account, and bank currency. Detail amounts come from either
`currency,amount` or `mn_amount,us_amount` journal columns. It includes every
chart account in the range, including accounts without movement. The legacy
report's year selection, bank detail allocation, ordering, and printed layout
remain unverified. Append a
cost-center CSV after the extended-name option when the journal uses centers;
append `--references ANNEXES DOCUMENT_TYPES` after that when chart settings
require those catalogs.

Create the Format 3.3 client balance workpaper:

```sh
contable ctlibr33 periods.csv states.csv journal.csv accounts.csv rates.csv \
  2025-03 121201 133112 MN N DETALLADO \
  --references annexes.csv document-types.csv > libro-inventarios-3-3.csv
typst compile --root / --input data=libro-inventarios-3-3.csv \
  --input month=2025-03 --input currency=MN --input mode=DETALLADO \
  --input company="Example Company" \
  reports/ctlibr33.typ libro-inventarios-3-3.pdf
```

Choose a consolidated month, inclusive account range, currency `MN` or `US`,
extended-company-name flag, and `RESUMEN` or `DETALLADO`. Detailed mode groups
the selected client-annex accounts by client and emits the signed balance;
summary mode emits signed balances by chart account. The report uses the annex
RUC as document number and displays document type `1` for an eight-digit
number or `6` for an eleven-digit number. This mapping and summary grouping
are not established as exact legacy rules.
Both outputs are partial. Append a cost-center CSV before `--references` when
the journal uses centers; the annex CSV is required for client identity, and
the document-type CSV may be `-` when it is not needed for consolidation.

Create the Format 3.4 shareholder and personnel balance workpaper:

```sh
contable ctlibr34 periods.csv states.csv journal.csv accounts.csv rates.csv \
  2025-03 141101 142202 MN N DETALLADO \
  --references annexes.csv document-types.csv > libro-inventarios-3-4.csv
typst compile --root / --input data=libro-inventarios-3-4.csv \
  --input month=2025-03 --input currency=MN --input mode=DETALLADO \
  --input company="Example Company" \
  reports/ctlibr34.typ libro-inventarios-3-4.pdf
```

The command uses the same period, range, currency, extended-name, and
summary/detail filters as Format 3.3. It includes chart accounts in the range
that have an annex type configured, then matches each movement to that annex
type and code. Eight-digit identifiers display document type `1`; eleven-digit
identifiers display type `6`. The manual shows those types for DNI and RUC but
does not define every identifier mapping or summary grouping. The report is
partial pending those comparisons. Use `--references ANNEXES DOCUMENT_TYPES`
after an optional cost-center CSV; pass `-` for document types when
consolidation does not need them.

Create the partial Format 3.5 third-party summary:

```sh
contable ctlibr35 periods.csv states.csv journal.csv accounts.csv rates.csv \
  2025-03 161101 168101 MN N RESUMEN \
  --references annexes.csv document-types.csv > libro-inventarios-3-5.csv
typst compile --root / --input data=libro-inventarios-3-5.csv \
  --input month=2025-03 --input currency=MN --input mode=RESUMEN \
  --input company="Example Company" \
  reports/ctlibr35.typ libro-inventarios-3-5.pdf
```

CTLIBR35 groups selected account balances by annex identity and emits the
manual's third-party columns, including a blank payment-voucher date column.
Use `DETALLADO` instead of `RESUMEN` to emit the shared third-party balance
rows, and pass `--input mode=DETALLADO` when compiling the Typst report. The
manual mentions a second option but does not describe its rows or source date.
Exact detail grouping and the payment-voucher date remain unverified; identity
mapping and grouping are partial. The annex CSV is required; pass `-` for
document types if consolidation does not need them.

Create the partial Format 3.6 provision summary:

```sh
contable ctlibr36 periods.csv states.csv journal.csv accounts.csv rates.csv \
  2025-03 191101 191299 MN N RESUMEN \
  --references annexes.csv document-types.csv > libro-inventarios-3-6.csv
typst compile --root / --input data=libro-inventarios-3-6.csv \
  --input month=2025-03 --input currency=MN --input mode=RESUMEN \
  --input company="Example Company" \
  reports/ctlibr36.typ libro-inventarios-3-6.pdf
```

CTLIBR36 emits the consolidated signed balance by account for the selected
range and currency. `DETALLADO` emits third-party balances grouped by annex for
selected accounts with annex types configured; use `--input mode=DETALLADO`
when compiling Typst. The manual mentions a second option but does not describe
its rows or the provision calculation. Account selection, detail grouping,
identity mapping, and provision formulas remain open. Treat both modes as
partial workpapers, not a calculated allowance report.

Maintain Format 3.9 intangible account mappings:

```sh
contable ctlibr89 cuentas crear > intangible-book-accounts.csv
contable ctlibr89 cuentas listar intangible-book-accounts.csv accounts.csv
contable ctlibr89 cuentas consultar intangible-book-accounts.csv 01 accounts.csv
contable ctlibr89 cuentas agregar intangible-book-accounts.csv 01 341101 accounts.csv \
  > intangible-book-accounts.new.csv
contable ctlibr89 cuentas modificar intangible-book-accounts.csv 01 341102 accounts.csv \
  > intangible-book-accounts.new.csv
contable ctlibr89 cuentas eliminar intangible-book-accounts.csv 01 \
  > intangible-book-accounts.new.csv
```

Each line is a separate command example. For an edit, pass the latest saved
CSV as input and save the command output as its replacement.

The CSV has `column,account` rows. Column `01` assigns book value; `02`
assigns accumulated amortization. Each account must exist in the chart, must
not be a title account, and must use annex type `I`. `crear`, `agregar`,
`modificar`, and `eliminar` write a complete replacement CSV to standard
output. Review that output and move it into place before running a report.
The Format 3.9 report requires both columns.

Create the Format 3.9 intangible balance workpaper:

```sh
contable ctlibr89 emitir periods.csv states.csv journal.csv accounts.csv rates.csv \
  intangible-book-accounts.csv intangible-types.csv intangible-annexes.csv \
  2025-03 001 099 MN --references annexes.csv document-types.csv \
  > libro-inventarios-3-9.csv
typst compile --root / --input data=libro-inventarios-3-9.csv \
  --input month=2025-03 --input currency=MN \
  --input company="Example Company" \
  reports/ctlibr89.typ libro-inventarios-3-9.pdf
```

`intangible-book-accounts.csv` contains `column,account` rows for `01` (book
value) and `02` (accumulated amortization). The maintenance commands above
validate each account against the chart. `intangible-types.csv`
contains `code,name` rows from Table L2. `intangible-annexes.csv` contains
`code,name,start_date,intangible_type` rows; start dates use `YYYY-MM-DD`.
The report filters a consolidated month, an inclusive intangible-annex code
range, and currency `MN` or `US`. It computes book value as debit less credit,
accumulated amortization as credit less debit, and net value as book value less
amortization. The manual names the two configured columns but does not specify
these sign and net formulas; verify them against a legacy report before claiming
parity. Append a cost-center CSV before `--references` when needed.

Create the Format 3.11 remuneration payable workpaper:

```sh
contable ctlibr311 periods.csv states.csv journal.csv accounts.csv rates.csv \
  2025-03 411101 415102 MN N --references annexes.csv document-types.csv \
  > libro-inventarios-3-11.csv
typst compile --root / --input data=libro-inventarios-3-11.csv \
  --input month=2025-03 --input currency=MN \
  --input company="Example Company" \
  --input company_extended="Example Company S.A.C." \
  reports/ctlibr311.typ libro-inventarios-3-11.pdf
```

The report filters a consolidated month, inclusive account range, currency,
and extended-company-name setting. It groups signed balances by chart account
and worker annex, then emits worker code, name, document type and number, each
account subtotal, and the final total. Document type `1` is inferred for an
eight-digit identity number and `6` for an eleven-digit number. This mapping,
row order, zero-balance selection, and report layout remain partial. Append a
cost-center CSV before `--references` when the journal uses centers.

Create the Format 3.12 provider workpaper:

```sh
contable ctlibr312 periods.csv states.csv journal.csv accounts.csv rates.csv \
  2025-03 421101 424102 MN N DETALLADO --references annexes.csv document-types.csv \
  > libro-inventarios-3-12.csv
typst compile --root / --input data=libro-inventarios-3-12.csv \
  --input month=2025-03 --input currency=MN --input mode=DETALLADO \
  --input company="Example Company" \
  --input company_extended="Example Company S.A.C." \
  reports/ctlibr312.typ libro-inventarios-3-12.pdf
```

The report filters a consolidated month, inclusive account range, currency,
and extended-company-name setting. It supports the manual's summary and
detailed choices. Summary groups by chart account; detail groups by provider
annex and includes its identity fields. The manual does not specify grouping,
balance signs, zero-balance selection, identity-document mapping, or exact
presentation. The CSV marks both modes partial. Append a cost-center CSV before
`--references` when the journal uses centers.

Create the Format 3.13 other payables workpaper:

```sh
contable ctlibr313 periods.csv states.csv journal.csv accounts.csv rates.csv \
  2025-03 461101 469102 MN N DETALLADO --references annexes.csv document-types.csv \
  > libro-inventarios-3-13.csv
typst compile --root / --input data=libro-inventarios-3-13.csv \
  --input month=2025-03 --input currency=MN --input mode=DETALLADO \
  --input company="Example Company" \
  --input company_extended="Example Company S.A.C." \
  reports/ctlibr313.typ libro-inventarios-3-13.pdf
```

The report filters a consolidated month, inclusive account range, currency,
and extended-company-name setting. It supports summary by chart account and
detail by each account's configured annex type and code. The manual does not
specify annex assignment, grouping, sign, identity mapping, zero-balance
selection, or exact presentation. The CSV marks both modes partial. Append a
cost-center CSV before `--references` when the journal uses centers.

Create the Format 3.14 workers' social benefits workpaper:

```sh
contable ctlibr314 periods.csv states.csv journal.csv accounts.csv rates.csv \
  2025-03 471101 479102 MN --references annexes.csv document-types.csv \
  > libro-inventarios-3-14.csv
typst compile --root / --input data=libro-inventarios-3-14.csv \
  --input month=2025-03 --input currency=MN \
  --input company="Example Company" \
  reports/ctlibr314.typ libro-inventarios-3-14.pdf
```

The report filters consolidated worker-annex balances by month, inclusive
account range, and currency. It emits worker identity, account subtotals, and a
final total. The manual page does not list a company-name or summary/detail
control, so this command uses the regular company name and emits worker detail.
Worker-annex assignment, sign, document mapping, zero-balance selection, and
legacy presentation remain partial.

Configure the Format 3.15 account level and emit its workpaper:

```sh
contable ctlibr315 configuracion crear > deferred-gains-accounts.csv
contable ctlibr315 configuracion listar deferred-gains-accounts.csv accounts.csv
contable ctlibr315 configuracion consultar deferred-gains-accounts.csv 491101 accounts.csv
contable ctlibr315 configuracion agregar deferred-gains-accounts.csv 491101 2 accounts.csv \
  > deferred-gains-accounts.new.csv
contable ctlibr315 configuracion modificar deferred-gains-accounts.csv \
  491101 491102 3 accounts.csv \
  > deferred-gains-accounts.new.csv
contable ctlibr315 configuracion eliminar deferred-gains-accounts.csv 491101 \
  > deferred-gains-accounts.new.csv
```

Each line is a separate command example. For an edit, pass the latest saved
CSV as input and save the command output as its replacement. The CSV has
`account,level` rows. Accounts must exist in the chart, belong to account 49,
and not be title accounts. Level `2` reports account balances; Level `3` also
requires an annex type in the chart and reports annex/document balances. The
workpaper command requires at least one account.

```csv
account,level
491101,2
491102,3
```

```sh
contable ctlibr315 periods.csv states.csv journal.csv accounts.csv rates.csv \
  deferred-gains-accounts.csv 2025-03 MN \
  --references annexes.csv document-types.csv > libro-inventarios-3-15.csv
typst compile --root / --input data=libro-inventarios-3-15.csv \
  --input month=2025-03 --input currency=MN \
  --input company="Example Company" \
  reports/ctlibr315.typ libro-inventarios-3-15.pdf
```

Each configured account uses Level `2` for cumulative account totals or Level
`3` for cumulative balances grouped by configured annex, document type, and
document number. Configuration rows must name account 49 codes; Level 3
accounts must have an annex type. The manual establishes these two levels but
does not specify document key composition, balance signs, zero-balance
selection, ordering, or report layout. These remain partial.

Summarize the journal by subjournal and account prefix with CTDIAR04:

```sh
contable ctdiar04 journal.csv accounts.csv subjournals.csv MN 00 99 2 S \
  2026-12-06 > resumen-diario.csv
typst compile --root / --input data=resumen-diario.csv \
  reports/ctdiar04.typ resumen-diario.pdf
```

Choose currency, an inclusive subjournal range, account level (2, 3, or 8),
and whether to show a report date. Pass `-` as the date when the option is
`N`; supplying the date explicitly keeps the report reproducible. The report
separates debit and credit totals by subjournal and account, omitting rows
marked `_deleted=true`. It accepts `currency,amount` and
`mn_amount,us_amount` journal schemas. Currency conversion, grouping labels,
order, and layout remain partial.

Summarize one month's journal by subjournal and account prefix with the SQL
CTDIAR05 form:

```sh
contable ctdiar05 journal.csv accounts.csv subjournals.csv MN 2026-12 \
  00 99 2 standard S > resumen-diario-mensual.csv
typst compile --root / --input data=resumen-diario-mensual.csv \
  reports/ctdiar05.typ resumen-diario-mensual.pdf
```

Choose `MN` or `US`, an inclusive subjournal range, account digits `2`, `3`,
or `12`, `standard` or `5.1` headings, and `S` or `N` for separate subjournal
pages. The native report filters the selected month using journal `date`, keeps
debit and credit totals separate, and omits rows marked `_deleted=true`. The
report accepts `currency,amount` and `mn_amount,us_amount` journal schemas.
The legacy checkbox is screen-only; Typst interprets it as page breaks. The
legacy date field, SQL query and collation, accumulator rules, heading fields, and
printed layout remain unverified; the output marks parity partial.

Emit the Format 3.17 inventory and balance trial balance:

```sh
contable ctlibr317 periods.csv states.csv journal.csv accounts.csv rates.csv \
  2025-03 MN N --references annexes.csv document-types.csv \
  > libro-inventarios-3-17.csv
typst compile --root / --input data=libro-inventarios-3-17.csv \
  --input month=2025-03 --input currency=MN --input include_order=N \
  --input company="Example Company" \
  reports/ctlibr317.typ libro-inventarios-3-17.pdf
```

The report emits cumulative account movements and debit/credit balances for
the selected month and currency. Set Include Order Accounts to `S` to retain
chart accounts of type `O`, or `N` to omit them. The manual documents these
filters; official grouping and presentation parity remain partial.

Maintain the Format 3.16 yearly capital details as CSV and emit the report:

```sh
contable ctlibr316 configuracion capital crear > capital.csv
contable ctlibr316 configuracion capital listar capital.csv
contable ctlibr316 configuracion capital consultar capital.csv 2025
contable ctlibr316 configuracion capital agregar capital.csv 2025 10.00 1000 800 2 \
  > capital.new.csv
contable ctlibr316 configuracion capital modificar capital.csv 2025 2025 10.00 \
  1000 800 2 > capital.new.csv
contable ctlibr316 configuracion capital eliminar capital.csv 2025 > capital.new.csv

contable ctlibr316 configuracion accionistas crear > shareholders.csv
contable ctlibr316 configuracion accionistas listar shareholders.csv annexes.csv \
  share-types.csv
contable ctlibr316 configuracion accionistas consultar shareholders.csv SH001 \
  annexes.csv share-types.csv
contable ctlibr316 configuracion accionistas agregar shareholders.csv SH001 01 600 \
  annexes.csv share-types.csv > shareholders.new.csv
contable ctlibr316 configuracion accionistas modificar shareholders.csv SH001 SH002 \
  02 400 annexes.csv share-types.csv > shareholders.new.csv
contable ctlibr316 configuracion accionistas eliminar shareholders.csv SH001 \
  > shareholders.new.csv
```

Each line is a separate command example. For an edit, pass the latest saved CSV
as input and save the command output as its replacement. The capital CSV has
`year,nominal_value_per_share,shares_subscribed,shares_paid,shareholder_count`
columns. The shareholder CSV has `annex_code,share_type,share_count` columns.
Shareholder rows must reference an existing type `A` annex and a code in Table
L4. The report requires a capital row for the selected year and a shareholder
count that matches the shareholder CSV.

```csv
year,nominal_value_per_share,shares_subscribed,shares_paid,shareholder_count
2025,10.00,1000,800,2
```

```csv
annex_code,share_type,share_count
SH001,01,600
SH002,02,400
```

```sh
contable ctlibr316 periods.csv states.csv journal.csv accounts.csv rates.csv \
  capital.csv shareholders.csv share-types.csv 2025 MN \
  --references annexes.csv document-types.csv > libro-inventarios-3-16.csv
typst compile --root / --input data=libro-inventarios-3-16.csv \
  --input year=2025 --input currency=MN --input company="Example Company" \
  reports/ctlibr316.typ libro-inventarios-3-16.pdf
```

`share-types.csv` contains `code,name` rows for Table L4. Shareholder codes
must resolve to annex type `A`; account 50 ledger accounts must also use annex
type `A`. The report lists configured shares and the matching cumulative
ledger balance per shareholder. Legacy allocation and exact report composition
remain partial.

Summarize one subjournal by account, annex, and optional cost center with
CTDIAR06:

```sh
contable ctdiar06 journal.csv accounts.csv subjournals.csv 03 fecha \
  2025-01-01 2025-01-31 cuenta-anexo-centro > subjournal-annex-summary.csv
typst compile --root / --input data=subjournal-annex-summary.csv \
  reports/ctdiar06.typ subjournal-annex-summary.pdf
```

The summary skips journal rows marked `_deleted=true`.
It accepts `currency,amount` and `mn_amount,us_amount` journal schemas and
keeps MN and US totals separate.

## User-defined ratios

Create the ratio catalog and define its items in sequence. `B` operands refer
to Table 10 rubrics, `F` and `N` to Tables 11 and 13, `C` to chart accounts,
`V` to numeric constants, and `I` to earlier items in the same ratio. Formulas
support parentheses and `+`, `-`, `*`, and `/`.

```sh
contable ratios crear > ratios.csv
contable ratios agregar ratios.csv liquidez "Liquidez corriente" 01 B1101 "Caja y bancos" > ratios.next.csv && mv ratios.next.csv ratios.csv
contable ratios agregar ratios.csv liquidez "Liquidez corriente" 02 B1201 "Cuentas por cobrar" > ratios.next.csv && mv ratios.next.csv ratios.csv
contable ratios agregar ratios.csv liquidez "Liquidez corriente" 03 I01/I02 "Relación de caja y cuentas por cobrar" > ratios.next.csv && mv ratios.next.csv ratios.csv
```

Use `listar`, `consultar`, `modificar-item`, `eliminar-item`, and `eliminar` to
maintain the CSV. Each maintenance command writes the complete catalog to
standard output; write to a new file before replacing the input.

Emit the configured formulas for a consolidated month and currency:

```sh
contable ratios emitir ratios.csv periods.csv states.csv journal.csv accounts.csv rates.csv formats.csv \
  2025-12 MN > ratios-report.csv
typst compile --root / --input data=ratios-report.csv --input month=2025-12 \
  --input currency=MN --input company="Example Company" reports/ratios.typ ratios.pdf
```

When journal rows use cost centers or document references, append the matching
catalog paths after `MN`: the optional cost-center catalog first, then
`--references annexes.csv document-types.csv`.

Contable currently resolves `C` from debit less credit balance, `B` from
Table 10 debit less credit balance, and `F`/`N` from accumulated debit less
credit activity through the selected month. Item references must point to an
earlier item. The manual does not specify the period controls, operand signs,
accumulation boundaries, or spreadsheet layout; this workpaper and report are
partial until compared with a legacy result.

Choose one subjournal, an inclusive voucher-number or date range, and a total
level: `cuenta`, `cuenta-anexo`, or `cuenta-anexo-centro`. The workpaper keeps
debit and credit totals separate in both currencies. It omits net totals because
the legacy sign formula is not established. Voucher ranges compare the CSV
voucher strings, and summary rows sort by account, annex, and center code; these
ordering choices and the print layout remain unverified against CONCAR.

Maintain the omission register used when an earlier journal entry is
regularized in a later month:

```sh
contable ctple531 crear > omissions.csv
contable ctple531 agregar omissions.csv journal.csv subjournals.csv \
  2025-03 03 000145 2025-02-18 - > omissions-next.csv
contable ctple531 listar omissions-next.csv 2025-03
contable ctple531 eliminar omissions-next.csv 2025-03 03 000145 \
  > omissions-clean.csv
```

The record stores the month being reported, the correcting voucher key, its
real date, and its real period. `-` uses the month from the real date; pass an
explicit period when the operator changes the default. Adding a record checks
that the correcting voucher exists in the selected report month. This CSV is a
partial register for the later PLE workflow; it does not generate an electronic
book. Deletion by voucher key is a Contable maintenance operation.
The recovered menu exposes this same register as `CTPLE531` and `CTPLM531`;
`ctplm531` uses the same CSV contract as `ctple531`.
The Caja y Bancos omission menu entry is `CTPLEA11`. Use a separate CSV file
with `ctplea11` until its distinct legacy fields are recovered:

```sh
contable ctplea11 crear > cash-bank-omissions.csv
contable ctplea11 agregar cash-bank-omissions.csv journal.csv subjournals.csv \
  2025-03 03 000145 2025-02-18 - > cash-bank-omissions-next.csv
```

This route uses the common partial omission fields above. It does not claim
parity with CTPLEA11's SQL storage or book-specific selection rules.

Maintain the additional 14.1 sales records used for PLE omissions and
corrections with CTCPL510:

```sh
contable ctcpl510 crear > sales-additionals.csv
contable ctcpl510 agregar sales-additionals.csv entry.csv > sales-next.csv
contable ctcpl510 listar sales-next.csv 2025-03
contable ctcpl510 consultar sales-next.csv 2025-03 05 010001 M 001
contable ctcpl510 buscar sales-next.csv "Cliente Demo"
```

`entry.csv` uses the header emitted by `crear` and contains one row. The key is
the declaration period, voucher subjournal and number, sequence type, and
sequence. The manual uses subjournals 05 or 06, defaults the sequence type to
`M`, and uses state 8 for an omission or 9 for a correction. The rectified
period is derived from the document date. Credit and debit notes require all
four reference-document fields. `total_amount` is calculated from ISC, exports,
IGV, taxable base, other taxes, exempt sales, and unaffected sales; leave it
blank in a new entry. `modificar` takes an entry CSV with the existing key;
`eliminar` accepts the same key fields as `consultar`. The optional
`customer_identity_number` stores the customer's DNI or RUC for PLE export; use
eight digits with identity type `1` or eleven digits with type `6`. Older
30-column addition files remain readable, and new output adds this column.

The native register marks each row partial and keeps the legacy fields in CSV
for PLE 14.1 generation. Legacy field mapping and validation parity remain
open.

The recovered SQL menu also names this maintenance flow `CTPLEC01` (PLE 4.0)
and `CTPLE501` (PLE 5.2). The `ctplec01` and `ctple501` commands expose the
same canonical CSV operations under those module names. Version-specific SQL
storage and exact legacy field parity remain unverified.

Maintain purchase corrections for the PLE 8.1 register with CTCPL530:

```sh
contable ctcpl530 crear > purchase-additions.csv
contable ctcpl530 agregar purchase-additions.csv entry.csv \
  > purchase-additions-next.csv
contable ctcpl530 listar purchase-additions-next.csv 2025-02
contable ctcpl530 consultar purchase-additions-next.csv \
  2025-02 03 202502-000145 M 001
contable ctcpl530 buscar purchase-additions-next.csv "Proveedor Demo"
```

`entry.csv` uses the header from `crear` and contains one row. Its declaration
period is explicit because the legacy form takes it from the currently selected
working month rather than storing it with the record. The rectified period is
derived from the document date, which must precede the declaration month. The
manual limits this screen to corrections (state 9); omitted, undeclared
documents are entered as ordinary purchase vouchers. Sequence defaults to
movement (`M`). Credit and debit notes require the referenced document fields.
For reference type 50 or 52, set `reference_customs_office` to the referenced
customs office code. `crear` adds this field at the end of the CSV; commands
also accept the previous 42-column schema and emit the current header.
The current total sums the three base/IGV pairs, unaffected value, ISC, other
taxes, and ICBPER; exact legacy total and rate-selection formulas remain open.
Supply the exchange rate in the entry CSV until its legacy date and rate-side
selection are recovered. `modificar` takes an entry with the existing key;
`eliminar` accepts the same rectified month, original subjournal, voucher,
sequence type, and sequence as `consultar`. The CSV is marked partial. CTCPL533
consumes state-9 rows for the supported portion of PLE 8.1.

The SQL menu names this maintenance flow `CTPLEC03` (PLE 4.0) and `CTPLE503`
(PLE 5.2). The `ctplec03` and `ctple503` commands expose the same canonical
CSV operations under those module names. SQL persistence and version-specific
field parity remain unverified.

Generate a partial PLE 8.1 purchase register with CTCPL533:

```sh
contable ctcpl533 purchases-2025-02.csv purchase-additions.csv \
  voucher-map.csv purchase-ple-metadata.csv 2025-02 MN 20123456789 ./ple
# Optional account-based goods/services default:
contable ctcpl533 purchases-2025-02.csv purchase-additions.csv \
  voucher-map.csv purchase-ple-metadata.csv 2025-02 MN 20123456789 ./ple \
  --journal journal.csv --accounts accounts.csv
typst compile --root . --input data=./ple/LE20123456789202502000801000001111-review.csv \
  --input month=2025-02 --input ruc=20123456789 \
  reports/ctcpl533.typ purchase-ple-review.pdf
```

The SQL menu's `CTLIB581` 8.1 PLE 5.2 export uses the same supported generator
under `ctlib581`, with the same CSV inputs and options. SQL loading and legacy
selection details remain unverified.

Generate the PLE 4.0 purchase register exposed by SQL menu module CTPLEC33:

```sh
contable ctplec33 purchases-2025-02.csv purchase-additions.csv \
  voucher-map.csv purchase-ple-metadata.csv 2025-02 MN 20123456789 ./ple-40
typst compile --root . --input data=./ple-40/LE20123456789202502000801000001111-review.csv \
  --input month=2025-02 --input ruc=20123456789 \
  reports/ctplec33.typ purchase-ple-40-review.pdf
```

CTPLEC33 uses the 41-field 8.1 structure in [SUNAT Resolution 361-2015,
Annex 2](https://www.sunat.gob.pe/legislacion/superin/2015/anexo2-361-2015.pdf).
It combines the current archive's ICBPER and other-tax amounts in field 22 and
keeps the payment-method indicator in field 40. Use a separate output
directory from the PLE 5.2 export because both versions use the same official
filename pattern. SQL loading, selection details, and printed legacy parity
remain unverified.

The command reads the CTREGC22 monthly archive, CTCPL530 state-9 additions, and
the shared PLE voucher map. It emits a 42-field PLE 8.1 text file and a CSV
review copy. The Typst report replaces the legacy spreadsheet review. The
voucher map uses the columns documented under `ctple51` and supplies the CUO
for each original voucher. The PLE metadata supplies a document-specific entry
number because CTREGC27 does not preserve that field; CTCPL530 supplies it for
correction rows. With both optional account inputs, CTCPL533 matches selected
archive purchases to active journal rows by voucher date, subjournal, voucher,
currency, supplier RUC, and purchase document identity. A single configured
goods/services type among those posting accounts supplies a blank metadata
value. An explicit metadata value wins. No configured value or conflicting
values require an explicit metadata value. The journal must contain the
CTMOVI09 `purchase_*` fields. The manual does not specify how CONCAR resolves a
purchase voucher that uses multiple account classifications, so this fallback
is a partial native rule.

`purchase-ple-metadata.csv` makes archive fields that CTREGC27 does not store
explicit. Its columns, in order, are `voucher_date`, `subjournal`, `voucher`,
`provider`, `document_type`, `document_number`, `currency`, `entry_number`,
`base_field`, `state`, `exchange_rate`, `payment_method_indicator`, `dua_year`,
`reference_date`, `reference_type`, `reference_series`,
`reference_customs_office`, and `reference_number`. A 19-column form appends
`goods_service_type` for PLE 8.3. Each selected archive row needs one matching
record. `base_field` is `14`,
`16`, or `18` from SUNAT's Format 8.1 schema. `state` is `0`, `1`, `6`, or `7`
and must match the document date and registration period. `entry_number` is the
document-specific field 3 value and must be unique with its period and CUO.
`exchange_rate` is required for US archive rows; CTCPL530 corrections use their
stored rate. `payment_method_indicator` is blank or `1`. For Format 8.1
document types 50 and 52, `dua_year` supplies the DUA/DSI issue year; the
series in `document_number` supplies the customs-office code. Format 8.3 has no
issue-year field and does not require `dua_year`. Other document types leave
`dua_year` blank. For credit/debit notes, `reference_date`, `reference_type`,
`reference_series`, and `reference_number` supply the referenced document;
`reference_customs_office` applies when that reference type is 50 or 52. Leave
unneeded values blank. The prior 12-column, 13-column, and 18-column metadata
schemas remain valid where their omitted values are not needed.

The generator maps MN to PEN and US to USD, uses the stored purchase base, IGV,
unaffected value, ISC, total, and detraction fields, and rejects records whose
stored total does not match those mapped fields. Ordinary archive rows must
identify an RUC supplier and use a `SERIES-NUMBER` document number. Format 8.1
DUA/DSI rows require the customs-office series and explicit issue year in the
PLE metadata. Credit/debit note rows require the reference fields
above. The archive amounts are copied as stored; this path does not derive note
amounts. Perceptions and other values the monthly archive cannot map remain
unsupported. CTCPL530 additions carry the three taxable-base/IGV pairs and
reference details and are emitted with state `9`.

This is a partial generator based on the 42-field structure in [SUNAT RS
108-2020, Anexo IV, Format 8.1](https://www.sunat.gob.pe/legislacion/superin/2020/anexos-108-2020.pdf).
The archive classification and state are explicit metadata rather than values
derived from unavailable legacy settings. CTCPL534 adds a partial Format 8.3
path. The COA-Sunat output, remaining document categories, exchange-rate
selection, and exact CONCAR selection/output parity remain open. Validate the
text with SUNAT's PLE before filing.

Generate PLE 8.3, or the supported CTCPL534 8.1 path with its RER option:

```sh
contable ctcpl534 purchases-2025-02.csv purchase-additions.csv \
  voucher-map.csv purchase-ple-metadata.csv 2025-02 MN 8.3 GENERAL \
  20123456789 ./ple
typst compile --root . \
  --input data=./ple/LE20123456789202502000803000001111-review.csv \
  --input month=2025-02 --input ruc=20123456789 \
  --input format=8.3 --input regime=GENERAL \
  reports/ctcpl534.typ purchase-ple-simplified-review.pdf
```

CTCPL534 accepts `8.1` or `8.3` and `GENERAL` or `RER`. It writes the SUNAT
text file and a same-field CSV review. The Typst view labels the report as
partial. For 8.3, the current CTREGC27 archive must have separate
`icbper_amount` and `other_tax_amount` values. The 8.3 mapping is limited to
taxable acquisitions: it rejects nonzero second/third base pairs, unaffected
amounts, document types 02, 04, 07, 08, 91, 97, and 98, and fields the 8.3
format cannot represent. Types 87 and 88 use the supported reference fields.
DUA/DSI records use the customs-office code as the series and their document
number as the number; Format 8.3 has no separate issue-year field. ISC and
other taxes are combined into the 8.3 other-tax field while ICBPER stays
separate. RER mode derives its sequence from the metadata entry number; state-9
rows are rejected because their original monthly sequence is not available.
These restrictions avoid guessing where the archive or decompilation does not
establish a mapping. Exact selection, RER, and output parity remain open;
validate generated text with SUNAT's PLE before filing.

The current CTREGC27 purchase archive appends `icbper_amount` and
`other_tax_amount` after `other_taxes_amount`. Readers retain compatibility
with earlier combined-tax archives for PLE 8.1. PLE 8.3 rejects older selected
rows only when their combined tax amount is nonzero, because the split cannot
be recovered from that value. The 8.3 field layout is based on [SUNAT RS
108-2020, Anexo IV, Format 8.3](https://www.sunat.gob.pe/legislacion/superin/2020/anexos-108-2020.pdf).

The recovered SQL menu names the simplified PLE 8.3 export `CTLIB582`. Its
`ctlib582` route fixes the format to 8.3 and accepts an explicit `GENERAL` or
`RER` regime because the legacy default is not recovered:

```sh
contable ctlib582 purchases-2025-02.csv purchase-additions.csv \
  voucher-map.csv purchase-ple-metadata.csv 2025-02 MN GENERAL \
  20123456789 ./ple
```

It uses the same partial inputs, restrictions, and 8.3 CSV/Typst review as
CTCPL534. The SQL selection path and regime default remain unverified.

Review the purchase register with its additional PLE documents using CTCPL535:

```sh
contable ctcpl535 purchases-2025-02.csv purchase-additions.csv 2025-02 MN 1 \
  > purchase-register-check.csv
typst compile --root . --input data=./purchase-register-check.csv \
  reports/ctcpl535.typ purchase-register-check.pdf
```

The command combines the selected month and currency from CTREGC22 with
matching CTCPL530 additions. It sorts the combined CSV and includes separate
archive/addition counts and totals. Order 1 breaks on subjournal. Orders 2 and 3
use document and voucher dates. Order 4 sorts by provider code for archive rows
and supplier identity for additions. Order 5 omits the subjournal break. Order
6 breaks by subjournal and document date. The manual lists four orders; the
recovered CTCPL535 interface exposes six. An addition without a matching
archive voucher uses its document date when order 3 needs a voucher date, and
the CSV marks that fallback.

The CSV preserves the source amount fields for both row types. The Typst output
is a review view, not a substitute for the official PLE file from CTCPL533.
Selection, sort keys for additions, formulas, and printed layout have not been
compared with a populated legacy result.

Generate the non-cumulative monthly sales archive from CTMOVI12 sales vouchers
with CTREGV11:

```sh
contable ctregv11 journal.csv receivable-accounts.csv sales-documents.csv \
  sales-subjournals.csv sales-accounts.csv 2025-03 none - states.csv \
  sales-settings.csv > sales-register.csv
```

Use `normal` to add up to S/10 of unclassified base to the taxable base when
the voucher has an `INAFECTA` line:

```sh
contable ctregv11 journal.csv receivable-accounts.csv sales-documents.csv \
  sales-subjournals.csv sales-accounts.csv 2025-03 normal - states.csv \
  sales-settings.csv > sales-register.csv
```

Use `adjusted` with a cap from `0.00` to `0.99` for the inafecto-cent
adjustment. `none` leaves recalculated fields blank. The older `S` and `N`
values remain aliases for `adjusted` and `none`; `S` uses the default cap of
`0.20` when the adjustment argument is `-`.

```sh
contable ctregv11 journal.csv receivable-accounts.csv sales-documents.csv \
  sales-subjournals.csv sales-accounts.csv 2025-03 adjusted 0.20 states.csv \
  sales-settings.csv > sales-register.csv
```

This interim generator uses the persisted sales metadata, configured register
column, and subjournal's external-sale flag. It supports D-side and H-side
document configurations, taxable vouchers from ordinary subjournals,
`EXONERADA` and `INAFECTA` lines from ordinary subjournals, and export vouchers
from subjournals marked external. D-side documents require H-side sales lines
and a D-side receivable line. H-side documents require D-side sales lines and
an H-side receivable line; their register amounts are negative. It writes
those bases to `VT_*AFEC`, `VT_*INAF`, and `VT_*EXPO`, respectively. The
recovered archive combines `EXONERADA` and `INAFECTA` in `VT_*INAF`, so the
source category cannot be distinguished in the archive or downstream PLE
output. External export sales may use blank or `EXPORTACION` sales-account
types. Native-currency vouchers populate only their configured currency fields.
Converted vouchers require both persisted currency buckets and the optional
`sales-settings.csv` argument; the generator classifies the converted journal
lines with its configured sales, tax, discount, and ICBPER accounts. It copies
the stored exchange rate to `VT_TIPCAM`. Converted lines that do not map to
those roles are rejected. In `normal` mode, a positive difference between the
stored sales base and the classified sales-account lines is added to the
recalculated taxable base, up to S/10, when an `INAFECTA` line exists. A detail
total above the stored base is an error. In `adjusted` mode, the generator
adds the lesser of the configured cap and the fractional cents on explicitly
configured `INAFECTA` lines to the taxable base. The default cap for `S` is
`0.20`; the accepted range is `0.00`–`0.99`. The recorded `VT_*AFEC` and
`VT_*INAF` values stay unchanged. Recalculated IGV and exact legacy behavior
remain open.
The register column must fit the recovered one-character `VT_COLUM` field.
The sales document number is split at `-`; without one, the first three
characters are treated as its series. This series rule is provisional for
sales input. Pass `states.csv` to match the recovered generator's
finalized-voucher filter. The command then includes only `status=F` vouchers
whose date matches the status row, and verifies each finalized hash and
currency balance. A sales voucher without a matching status row is an error.
The status file is required, so pending vouchers are always excluded.

Consult and modify an already generated monthly sales register with CTREGV12:

```sh
contable ctregv12 listar sales-register.csv
contable ctregv12 consultar sales-register.csv 01 B001 000123
contable ctregv12 buscar sales-register.csv "Cliente Demo"
contable ctregv12 modificar sales-register.csv 01 B001 000123 entry.csv \
  > sales-register-next.csv
```

`sales-register.csv` is the CSV export for the month selected from the legacy
monthly archive. The format keeps the 57 recovered `VT_*` columns in DBF order;
date fields use `YYYY-MM-DD`. `entry.csv` uses the same header and contains one
complete replacement row. The lookup key is document type, series, and number,
matching the recovered CTREGV12 index. Keep the generated source until the new
CSV is reviewed. The manual says that generating the month again replaces its
manual edits (§7.6.3, pp.279–280).

The recovered CTREGV14 form exposes consultation and modification modes for
the monthly register archive. Use its legacy name for those operations:

```sh
contable ctregv14 consultar sales-register.csv 01 B001 000123 \
  > sales-register-entry.csv
contable ctregv14 modificar sales-register.csv 01 B001 000123 \
  sales-register-entry.csv > sales-register-next.csv
```

CTREGV14 currently uses CTREGV12's 57-column CSV archive and whole-row
replacement interface. The recovered form enables field editing in
modification mode, but its persisted field mapping and validation rules are
not recovered, so this interface does not claim screen parity. The 2015 manual
explicitly retires §7.6.6.1's standard emission format (p.291). Recovered
CTREGV14 is archive consultation/modification, not that retired report; the
active standard report is documented separately in §7.6.6.2.

CTREGV11 emits the 57-field archive from CTMOVI12 journal metadata and omits
journal rows marked `_deleted=true`. Hash validation uses every raw voucher
row, including tombstones; currency balance checks use active rows. The
configured document side validates voucher lines. D-side documents require
H-side sales lines and a D-side receivable line. H-side documents require
D-side sales lines and an H-side receivable line. CTREGV11 writes H-side
document amounts as negative values, following the recovered accumulator's
debit/credit treatment. Populated archive output has not been compared. The
command consumes persisted currency-conversion rows and supports the capped
inafecto-cent adjustment for recalculated base fields. Normal base
recalculation, recalculated IGV, and their exact legacy behavior remain open.
It maps
`EXONERADA` and `INAFECTA` lines from ordinary subjournals to `VT_*INAF`; the
recovered archive field and report column combine these categories, so their
source distinction is lost. The manual identifies external-sale subjournals
as exports, whose persisted base maps to `VT_*EXPO`. It copies persisted ICBPER
into the selected currency's `VT_MNICBPER` or `VT_USICBPER` field and checks
that amount in the stored voucher total; journals without
`sales_icbper_amount` continue to emit zero. Converted ICBPER rows also require
the persisted `sales_icbper_account` so the opposite-currency journal line can
be classified. CTREGV11 does not calculate ICBPER or exchange rates. Its
converted amounts come from CTMOVI12's persisted MN/US journal rows, and the
stored rate is written to `VT_TIPCAM`; rates with more precision than that
field supports are rejected by the archive schema. Exact legacy amount
classification, recalculation, row selection, and printed parity remain
unverified.

Prepare the manual's 14.1 sales-register workpaper and readable report with
CTREGV13:

```sh
contable ctregv13 sales-register.csv 2025-03 MN 2 S S \
  "Example Company" "Example Company S.A.C." S > sales-report.csv
typst compile --root / --input data=sales-report.csv \
  reports/ctregv13.typ sales-report.pdf
```

`sales-register.csv` is the generated monthly archive selected for the given
month. Choose currency `MN` or `US` and order `1` through `5`: document key,
document date, voucher date, annex, or subjournal plus document date. The
recovered form only enables totals by document date with order `2`. The optional
subjournal summary follows the detail rows. The report reads persisted amount
fields and keeps recalculated base, recalculated IGV, discount, and ICBPER
separate. It does not recalculate or convert currencies. It omits a row when
the selected currency's fields are all blank, as happens for opposite-currency
rows in a native-only CTREGV11 archive. The workpaper and Typst report mark
parity partial; monthly generation outside its supported subset, amount
classification, summary placement, and exact printed layout remain open.

Emit the export sales register with CTREGV21:

```sh
contable ctregv21 sales-register.csv 2025-03 MN 2 \
  "Example Company" "Example Company S.A.C." S > export-sales.csv
typst compile --root / --input data=export-sales.csv \
  reports/ctregv21.typ export-sales.pdf
```

Provide the generated CTREGV12 archive. Choose currency `MN` or `US` and one of
the five recovered sort keys: document key, document date, voucher date,
customer, or subjournal plus document date. Date totals require order `2`.
Choose whether to print the extended company name. The report preserves the
archive's stored export amount and does not convert currencies. The manual does
not specify CTREGV21-specific row selection or columns; the workpaper follows
the monthly register behavior until that detail is recovered, so its export
selection and printed layout remain partial.

Emit the internal small-format sales register with CTREGV15:

```sh
contable ctregv15 sales-register.csv 2025-03 MN 1 S N S \
  "Example Company" > sales-small.csv
typst compile --root / --input data=sales-small.csv \
  reports/ctregv15.typ sales-small.pdf
```

Choose currency `MN` or `US` and one of the five recovered sort keys: document
key, document date, voucher date, customer, or subjournal plus document date.
Set the voucher-number, emission date-time, and subjournal-summary options to
`S` or `N`. The timestamp uses UTC. The report reads the stored monthly sales
archive and leaves currency conversion and amount recalculation untouched. The
small-format columns are partial because no populated legacy output is
available for comparison.

Emit the IGV-assumed sales register with CTREGV16:

```sh
contable ctregv16 sales-register.csv 2025-03 MN 2 S \
  "Example Company" > sales-igv-assumed.csv
typst compile --root / --input data=sales-igv-assumed.csv \
  reports/ctregv16.typ sales-igv-assumed.pdf
```

Choose currency `MN` or `US` and one of the five recovered sort keys: document
key, document date, voucher date, customer, or subjournal plus document date.
Date totals require order `2`. The workpaper shows the stored IGV and
recalculated IGV amounts without converting currency. An [earlier IGV-rate
update note](https://ru.scribd.com/doc/251066128/Manual-IGV) describes a fixed
subjournal summary, which this report includes. The current manual does not
explain how CTREGV16 identifies the operations or amount for which the State
assumes IGV, or which columns it prints. Those rules remain partial and are not
inferred from the register fields.

Emit the legacy SUNAT export sales register with CTREGV17:

```sh
contable ctregv17 sales-register.csv 2025-03 MN 2 S \
  "Example Company" "Example Company S.A.C." S > sales-export-register.csv
typst compile --root / --input data=sales-export-register.csv \
  reports/ctregv17.typ sales-export-register.pdf
```

Choose currency `MN` or `US`, one of the five recovered sort keys, and whether
to total by document date. The extended company name is optional. An [earlier
IGV-rate update note](https://ru.scribd.com/doc/251066128/Manual-IGV) describes
a fixed subjournal summary, which this report includes. The manual identifies
this as the export-register specification in effect through June 2010, but
does not define row selection or report columns. The workpaper keeps stored
export amounts and does not infer which operations belong in that register;
the CSV/Typst output does not reproduce the legacy print, screen, text, or
spreadsheet options. Row selection, layout, and output parity remain partial.

Emit the bimonetary sales register with CTREGV18:

```sh
contable ctregv18 sales-register.csv 2025-03 2 S S N \
  "Example Company" > sales-bimonetary.csv
typst compile --root / --input data=../sales-bimonetary.csv \
  reports/ctregv18.typ sales-bimonetary.pdf
```

Provide the generated CTREGV12 archive for the selected month. Choose one of
the six manual sort keys: document key, document date, voucher date, customer,
subjournal plus document date, or document type. Order `6` sorts by document
type and preserves archive order within each type because the manual does not
specify a tie-break. Document-date totals require order `2`. The voucher number
and UTC emission timestamp are optional. The report uses stored MN and US
amounts without conversion; if a currency is absent from any row, its detail
amounts and totals remain blank. The exact columns, totals, and printed layout
remain partial.

Emit the Libro de Ventas IVA workpaper with CTREGV19:

```sh
contable ctregv19 sales-register.csv 2025-03 MN 2 S S \
  "Example Company" > libro-iva.csv
typst compile --root / --input data=libro-iva.csv \
  reports/ctregv19.typ libro-iva.pdf
```

Choose currency `MN` or `US`, one of the five recovered sort keys, and whether
to total by document date. Date totals require order `2`; the UTC emission
timestamp is optional. `sales-register.csv` is the 57-column CTREGV12 export
for the selected month. The workpaper reuses CTREGV13's archive fields because
manual §12.14.1 lists this report without describing its source columns or
layout. Order `5` also emits subjournal totals, matching the recovered
handler's subjournal grouping. The manual says the §12.14 reports are not for
use in Peru. CTREGV19's columns, calculations, and printed layout remain
unverified.

Emit the small-format export sales register with CTREGV20:

```sh
contable ctregv20 sales-register.csv 2025-03 MN 2 S "Example Company" \
  > sales-export-small.csv
typst compile --root / --input data=sales-export-small.csv \
  reports/ctregv20.typ sales-export-small.pdf
```

Choose currency `MN` or `US` and one of the five recovered sort keys. Date
totals require order `2`. The Typst report shows the subjournal column only for
order `5`, matching the recovered handler. The compact workpaper preserves the
archive's stored export amount and total, but the manual does not define
CTREGV20's exact columns or which rows qualify as exports. It therefore retains
the monthly source rows without claiming export-only selection. CSV and Typst
are the supported outputs; the legacy print, screen, text, and spreadsheet
formats remain unimplemented.

Emit the standard sales and income register through CTREGV33:

```sh
contable ctregv33 sales-register.csv 2025-03 MN 2 S S \
  "Example Company" "Example Company S.A.C." S > sales-income.csv
typst compile --root / --input data=sales-income.csv \
  reports/ctregv33.typ sales-income.pdf
```

CTREGV33 uses the same five recovered sort keys and monthly archive as
CTREGV13. The manual supports month, currency, date totals, subjournal summary,
and extended company name; date totals require order `2`. The recovered form
uses the CTREGV33 caption and a separate output-layout branch, but its exact
columns, totals, and printed parity have not been compared with a populated
legacy report. Its workpaper and Typst output therefore remain partial.

Compare monthly sales by customer with CTLIST13 (§7.6.6.9):

```sh
contable ctlist13 MN 2025-01 2025-03 \
  sales-2025-01.csv sales-2025-02.csv sales-2025-03.csv \
  > sales-by-customer.csv
typst compile --root / --input data=sales-by-customer.csv \
  reports/ctlist13.typ sales-by-customer.pdf
```

Provide one CTREGV12 monthly archive for each month in the inclusive range, in
month order. The report uses the selected currency's persisted monthly total
and makes one row per customer key. It groups by annex type and code, then
falls back to RUC, lowercased name, or document identity when those
fields are missing. It fills months with no activity with zero and shows a
period total. These grouping and layout choices are native behavior: the
manual does not specify the comparison key or printed columns, and no
populated legacy output is available. The CSV and Typst report mark parity
partial; the command performs no currency conversion or amount recalculation.
The `ventas-por-cliente` command remains an alias for the same workflow.

Review the monthly register together with PLE omissions and corrections using
CTPLEC22:

```sh
contable ctplec22 sales-register.csv sales-additionals.csv 2025-03 MN 2 S S \
  "Example Company" "Example Company S.A.C." S > sales-check.csv
typst compile --root / --input data=sales-check.csv \
  reports/ctplec22.typ sales-check.pdf
```

The command reads the monthly CTREGV12 archive and CTCPL510 additions for the
selected declaration month. It accepts the recovered order indexes `1`, `2`,
`4`, and `5`; their recovered keys are document type/series/number/date, date
then document identity, identity type/number then document, and subjournal
prefix/date/document. Date totals require order `2` and follow each date group.
The report keeps source rows and combines date, subjournal, and grand totals
across both sources. It does not convert amounts. Amount fields unavailable in
either source stay blank in combined totals. Customer identity numbers from the
optional CTCPL510 field appear on addition rows; older rows without that value
stay blank. The workpaper and Typst report mark parity partial; exact option
labels, date rules, tax-field mapping, and printed parity remain unverified.

## Generate PLE 14.1 and 14.2 sales files

### Generate the PLE 14.1 sales file

```sh
mkdir -p ./ple
contable ctcpl514 sales-register.csv ple-vouchers.csv sales-additions.csv \
  2025-03 20123456789 ./ple
typst compile --root / --input data=./ple/LE2012345678920250300140100001111-review.csv \
  --input month=2025-03 --input ruc=20123456789 \
  reports/ctcpl514.typ sales-ple-review.pdf
```

To generate RER output, append `RER` and pass `-` for the voucher map when
there are no state 8/9 additions:

```sh
contable ctcpl514 sales-register.csv - sales-additions.csv \
  2025-03 20123456789 ./ple RER
```

`sales-register.csv` is the CTREGV11 archive for the selected month. General
mode uses the voucher-map columns documented under `ctple51`. The optional
final argument selects `GENERAL` or `RER`; `GENERAL` is the default. RER output
uses the monthly number in field 2 and `M-RER` in field 3, as required by
SUNAT's PLE schema. Ordinary rows use `VT_CSECUE` for field 2; empty or zero
values become `1`. RER maps need `subjournal`, `voucher`, and `cuo`; state 8/9
additions require a row keyed by subjournal and voucher. Its `cuo` must hold
the nonzero numeric omitted-period monthly number. The `entry_number` column
is optional and ignored for RER. Pass `-` as
the map path when the selected month has no additions. The RER field mapping follows
[SUNAT RS 108-2020, Anexo 1](https://www.sunat.gob.pe/legislacion/superin/2020/anexos-108-2020.pdf).
For base archive notes that reference type `12`, the portable RER exporter
uses `VT_REFMAQ`; other references use `VT_REFSER`. The recovered handler also
checks a legacy code lookup that this CSV input contract does not model, so the
type-12 mapping is provisional. CTCPL510 additions use their supplied
`reference_series`. Sequence ordering, normalization, and reference formatting
remain unverified against populated legacy output.
`sales-additions.csv` is the CTCPL510 catalog; create an empty one with
`contable ctcpl510 crear > sales-additions.csv` when that month has no
correction or omission rows. The command writes the official 35-field PLE
text file and a same-field CSV review copy into the existing output directory.
It refuses to overwrite either file.

This slice accepts MN and US invoice type `01` and sales-receipt type `03` rows
when the archive has an eight-digit DNI or eleven-digit RUC and a customer
name. It also accepts type `07` credit notes that reference type `01`, `03`, or
`12` documents and adjust only taxable base and IGV. The archive must store
those amounts and the total as negative values. A credit note needs its
reference date, type, series, and number. When the referenced document date is
in the selected month, the exporter places the negative base and IGV in fields
14 and 16. When the referenced date is earlier, it places them in discount
fields 15 and 17. The 14.2 simplified command supports same-period credit
notes; it rejects earlier-period notes because that format has no discount
fields.

Type `08` debit notes also require a reference to type `01`, `03`, or `12`.
Their supported base and tax amounts must be nonnegative, with a positive
combined base. The exporter uses the invoice fields and writes a source base
discount as a negative PLE value. The stored total must equal those components.
The 14.2 command accepts debit notes only when their amounts fit its smaller
field set.
Both formats keep the note's reference date, type, series, and number in the
official reference fields.
SUNAT lists invoice, sales-receipt, and machine-ticket types `01`, `03`, and
`12` as valid documents for notes to modify
([SUNAT FAQ](https://emprender.sunat.gob.pe/node/151)). See also
[SUNAT RS 108-2020, Anexo 1](https://www.sunat.gob.pe/legislacion/superin/2020/anexos-108-2020.pdf).
The credit-note path handles taxable base and IGV only. Credit notes with
export, exempt, unaffected, discount, ISC, ICBPER, or other-tax amounts remain
unsupported.

The exporter maps CTREGV11 taxable, export, and unaffected amounts to the
corresponding PLE fields. Since CTREGV11 combines `EXONERADA` and `INAFECTA` in
`VT_*INAF`, this generator cannot distinguish or separately map those source
categories. It emits
`VT_MDESCT` or `VT_UDESCT` as a negative PLE base discount, limited to the
taxable base. MN archive rows use the MN amount fields, currency `PEN`, and
exchange rate `1.000`. US rows use the corresponding US amount fields, currency
`USD`, and `VT_TIPCAM`, normalized to the PLE `#.###` format. PLE 14.1 field 27
requires a positive rate in `#.###` format when field 26 contains a currency
([SUNAT RS 108-2020, Anexo 1](https://www.sunat.gob.pe/legislacion/superin/2020/anexos-108-2020.pdf)).
Base archive rows accept an eight-digit DNI or an eleven-digit RUC in `VT_RUC`.
For a DNI, the exporter trims the three leading spaces used in the sales
archive and writes identity type `1`; for an RUC, it writes identity type `6`
([SUNAT identity catalog](https://www.sunat.gob.pe/legislacion/superin/2021/anexo-026-2021.pdf)).
For invoice, sales-receipt, and debit-note rows, the stored total must equal
the three bases minus that discount plus the mapped taxes. The base tie-out
follows CTREGV11 generation: it classifies voucher detail as `AFEC`, `EXPO`, and
`INAF`, then checks those amounts against the stored sales base. Discount
allocation and sign parity with legacy output remain unverified. It also emits
selected-month CTCPL510 state-8 and state-9 records.
MN additions use rate `1.000`; USD additions use the stored positive rate,
normalized to the PLE `#.###` format. Rates that cannot be represented in that
format are rejected.
Those records use the rectified document period. General mode takes the CUO
and entry number from the voucher map; RER mode uses the monthly number from
that map as described above. The customer's identity number comes from
`customer_identity_number` when supplied; otherwise it must come from exactly
one matching CTREGV11 voucher, sequence, and document. State 8/9 records must
use a period before the report month, as required by the PLE 14.1 schema. Other
document and tax categories and exact legacy field mapping remain unverified.
The field layout follows the current
35-field schema from [SUNAT RS 108-2020, Anexo 1](https://www.sunat.gob.pe/legislacion/superin/2020/anexos-108-2020.pdf).
SUNAT requires credit-note amounts to be negative and the original document to
be referenced. Its [SUNAT guidance](https://emprender.sunat.gob.pe/node/151)
describes the same-period and prior-period field rules.
The installed module is labelled PLE 5.2 in the recovered menu; exact version
and legacy mapping remain unverified. The manual documents text output and
requires the monthly sales archive first (§7.6.5.2, pp.288–289). The Typst
report reviews the CSV copy, including credit-note references and separate base
and IGV discounts; it does not alter the official PLE file.

### Generate the PLE 14.2 simplified sales file

Generate the supported subset of the simplified PLE 14.2 sales-book file with
CTCPL514:

```sh
mkdir -p ./ple
contable ctcpl514-simplificado sales-register.csv ple-vouchers.csv \
  sales-additions.csv 2025-03 20123456789 ./ple
typst compile --root / \
  --input data=./ple/LE2012345678920250300140200001111-review.csv \
  --input month=2025-03 --input ruc=20123456789 \
  reports/ctcpl514-simplificado.typ sales-ple-simplificado-review.pdf
```

The inputs and optional `GENERAL|RER` mode match the 14.1 command above. The
RER field mapping described above also applies. The command writes the 26
declared 14.2 fields to the PLE text file and a
same-field CSV review copy. It supports MN and US records whose taxable base,
IGV, ICBPER, other taxes, and total map directly to 14.2. It rejects records
with export sales, discounts, exempt or unaffected sales, ISC, or rice tax
values because 14.2 has no corresponding fields. The base archive path accepts
invoice type `01`,
sales-receipt type `03`, and type `08` debit notes when they reference type
`01`, `03`, or `12` and fit the available fields. It also accepts same-period
credit-note type `07` when it references type `01`, `03`, or `12` and only
adjusts taxable base and IGV. It rejects earlier credit-note references because
that format has no discount fields.
Selected-month CTCPL510 state-8 and state-9 additions are accepted only when
their values fit the same field set. Base archive rows are written with
state 1 because the source has no verified annulment flag; check that no
annulled document is present before using the text file. The payment-method
indicator stays blank because the source archive does not expose a verified
value for it. General-regime rows use CUO and entry number values from the
supplied voucher map.
The field layout follows [SUNAT RS 108-2020, PLE 14.2]
(https://www.sunat.gob.pe/legislacion/superin/2020/anexos-108-2020.pdf). Exact
legacy mapping and output parity remain unverified. The Typst report shows the
supported reference fields, labels this slice partial, and does not alter the
official PLE file.

The SQL menu names these exports `CTPLE514` and `CTPLE515`. Use `ctple514` for
PLE 14.1 or `ctple515` for simplified PLE 14.2. Both commands accept the same
CSV inputs and options as `ctcpl514`.

The SQL menu also exposes the 14.1 PLE 4.0 schema as `CTPLEC11`:

```sh
contable ctplec11 sales-register.csv ple-vouchers.csv sales-additions.csv \
  2025-03 20123456789 ./ple-40
typst compile --root / --input data=./ple-40/LE2012345678920250300140100001111-review.csv \
  --input month=2025-03 --input ruc=20123456789 \
  reports/ctplec11.typ sales-ple-40-review.pdf
```

CTPLEC11 uses the 34-field 14.1 structure in [SUNAT Resolution 361-2015,
Annex 1](https://www.sunat.gob.pe/legislacion/superin/2015/anexo1-361-2015.pdf).
It combines ICBPER and other-tax amounts in field 23. It shares the CSV input,
regime selection, and supported sales rows with `ctcpl514`; SQL loading,
legacy selection, and printed output parity remain unverified. Use a separate
output directory from PLE 5.2 because both versions use the same official
filename pattern.

Maintain voucher-number counters against the same catalog. The SQL edition's
CTNUME01 module name provides the same CSV workflow. The original
`numeracion-comprobantes` command remains available with identical arguments:

```sh
contable ctnume01 agregar numbering.csv subjournals.csv \
  2026-03 A1 0000 > numbering-new.csv
contable ctnume01 modificar numbering-new.csv subjournals.csv \
  2026-03 A1 0012 > numbering-updated.csv
contable ctnume01 eliminar numbering-updated.csv subjournals.csv \
  2026-03 A1 > numbering-deleted.csv
contable ctnume01 listar numbering-deleted.csv
```

Numbering rows must reference an imported or maintained subjournal code, or one
of the manual-reserved system codes. Add, modify, and delete validate every
existing counter against the catalog before writing output. Listing remains
available without the catalog so an invalid file can still be inspected.
Automatic voucher registration validates the existing counters and the assigned
subjournal against the same catalog before producing output.
Read the real last voucher shown for a month and subjournal from a `CTCOMC`
CSV export:

```sh
contable ctnume01 ultimo-real CTCOMC.csv 2026-03 A1
```

The export needs `CFECCOM2`, `CSUBDIA`, and `CCOMPRO` columns. When `_deleted`
is present, deleted DBF rows are excluded. The command filters active rows by
date month and subjournal, then reports the greatest voucher code. If no row
matches, `message` is `No Hay Comprobantes`. Output includes a `parity` value
of `partial`. The recovered CTNUME01 handler uses these same fields and an
index grouped by date month, subjournal, and voucher. Pending/finalized status,
exact SQL ordering, SQL table storage, and comparison with a populated SQL
result remain unverified.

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
remain readable even when their native number or report order is blank. For a
new dataset, `contable cuentas-bancos crear > bank-accounts.csv` emits only the
native header row; this setup operation is not documented as a legacy workflow.

Apply the bank-account entries in a CTUTIL50 equivalence plan:

```sh
contable cuentas-bancos aplicar-equivalencias bank-accounts.csv \
  parameter-updates.csv pcge-equivalences.csv prior-accounts.csv \
  current-accounts.csv > bank-accounts-pcge.csv
```

For `bank_accounts` references, use the bank-account code as `record_key` and
`ledger_account` as `parameter_field`. The command checks the current ledger
account against `source_account`, verifies the target through CTUTIL22 and both
charts, and writes the full registry with its `legacy_*` fields preserved. It
skips other groups in the CTUTIL50 plan. This applies the normalized PCU
mapping; legacy CTUTIL50 field-selection parity remains unverified.

The same bank-account commands are available under the SQL menu module name:

```sh
contable ctcheq07 importar PCU01.csv > bank-accounts.csv
contable ctcheq07 listar bank-accounts.csv
contable ctcheq07 importar-sincronizado PCU01.csv annexes.csv annex-types.csv \
  bank-setup
```

`importar-sincronizado` imports PCU and synchronizes type-0 bank annexes into a
new `bank-setup` directory containing `bank-accounts.csv` and `annexes.csv`.
The directory is published only after both files are written.

`ctcheq07` also accepts `crear`, `agregar`, `modificar`, `eliminar`, and
`aplicar-equivalencias` with the arguments shown above. Manual §4.8,
pp.76–77, requires the type-0 bank annex table to be updated with bank-account
maintenance. The separate `agregar` and `modificar` commands still emit only
the bank-account CSV. Use their synchronized forms to produce both tables in
one output directory:

```text
contable ctcheq07 agregar-sincronizado BANK_ACCOUNTS.csv ACCOUNTS.csv \
  ANNEXES.csv ANNEX_TYPES.csv OUTPUT_DIR CODE DESCRIPTION BANK_NAME \
  ACCOUNT_NUMBER MN|US ENTITY REPORT_TYPE REPORT_ORDER|- LEDGER_ACCOUNT
contable ctcheq07 modificar-sincronizado BANK_ACCOUNTS.csv ACCOUNTS.csv \
  ANNEXES.csv ANNEX_TYPES.csv OUTPUT_DIR CODE DESCRIPTION BANK_NAME \
  ACCOUNT_NUMBER MN|US ENTITY REPORT_TYPE REPORT_ORDER|- LEDGER_ACCOUNT
contable ctcheq07 eliminar-sincronizado BANK_ACCOUNTS.csv ANNEXES.csv \
  ANNEX_TYPES.csv OUTPUT_DIR CODE
```

Each command applies the bank-account change, synchronizes matching type-0
annex rows, and creates `OUTPUT_DIR/bank-accounts.csv` and
`OUTPUT_DIR/annexes.csv`. It stages both files in a new sibling directory and
publishes that directory with one rename. `OUTPUT_DIR` must not already exist.
The operation preserves existing annex reference, RUC, and legacy columns and
sets the synchronized annex status to active `V`.
`eliminar-sincronizado` removes the bank account and its matching type-0 annex
from the two staged files in the same way.

After importing a PCU CSV, or when syncing an existing registry, synchronize
the active bank accounts into a new annex CSV:

```sh
contable ctcheq07 sincronizar bank-accounts.csv annexes.csv annex-types.csv \
  > annexes-new.csv
```

The command matches annex type `0` by bank-account code and sets the annex name
and currency from the bank description and currency. It rejects bank rows whose
preserved legacy status is not `V` or blank. The supplied PCU/CAN examples
confirm the code, name, currency, and active-status mapping for bank codes
`011` and `012`. SQL storage and interactive legacy parity remain unverified.

Import the bank voucher movement setup from CodeBase tables CBC and CBD:

```sh
contable export cp1252 /data/CBC01.DBF > CBC01.csv
contable export cp1252 /data/CBD01.DBF > CBD01.csv
contable subdiarios importar-bancos CTG.csv > bank-subjournals.csv
contable comprobantes bancos movimientos importar CBC01.csv \
  > bank-movements.csv
contable comprobantes bancos detalles importar CBD01.csv \
  > bank-movement-details.csv
```

The master columns are `movement_type,movement_code,description,document_type,legacy_created_at,legacy_modified_at,legacy_user`. The detail columns are `movement_type,movement_code,sequence,description,account,side,line_type`.
The importer reads CBC `CTIPMOV`, `CCODMOV`, `CDESMOV`, and `CTIPDOC` plus its
creation metadata. It maps CBD `DTIPMOV`, `DCODMOV`, `DSECUE`, `DDESCRI`,
`DCUENTA`, `DDH`, and `DTIPLIN`. It drops deleted DBF rows and rejects duplicate
keys.

Apply the `bank_movements` accounts from a CTUTIL50 plan to the detail file:

```sh
contable comprobantes bancos detalles aplicar-equivalencias \
  bank-movement-details.csv parameter-updates.csv \
  pcge-equivalences.csv source-accounts.csv target-accounts.csv \
  > bank-movement-details-pcge.csv
```

Use `movement_type/movement_code/sequence` as `record_key` and `account` as
`parameter_field`. The command checks each source account, updates the keyed
detail row, and validates every resulting account against the target chart.
The normalized key and field do not verify legacy CTUTIL50 field selection.

Create native setup CSVs or add and maintain rows in the imported files:

```sh
contable comprobantes bancos movimientos inicializar > bank-movements.csv
contable comprobantes bancos detalles inicializar > bank-movement-details.csv
contable comprobantes bancos movimientos agregar bank-movements.csv \
  document-types.csv E 01 "INTERESES FINANCIEROS" EN > movements-new.csv
contable comprobantes bancos detalles agregar bank-movement-details.csv \
  movements-new.csv accounts.csv E 01 1 INTERESES 772101 H S > details-new.csv
contable comprobantes bancos movimientos consultar movements-new.csv
contable comprobantes bancos detalles consultar details-new.csv E 01
contable comprobantes bancos detalles modificar details-new.csv \
  movements-new.csv accounts.csv E 01 1 INTERESES 772101 H S > details-updated.csv
contable comprobantes bancos detalles eliminar details-updated.csv E 01 1 \
  > details-deleted.csv
contable comprobantes bancos movimientos eliminar movements-new.csv \
  details-deleted.csv E 01 > movements-deleted.csv
```

Movement types are `E` (entry) or `S` (exit). The document type must exist in
Table 15. Detail sequences are one digit, descriptions are at most ten
characters, and the account must be an active posting account in the chart.
Entry details use side `H`; exit details use `D`. The manual screenshot shows
line type `S` as “UNA LINEA”; the recovered setup offers `V` as “VARIAS
LINEAS” (`decompiled.vb:352181–352187`). `S` accepts at most one concept per
detail sequence. `V` accepts multiple concepts for that sequence. Deleting a
movement is blocked while it has detail rows. The supplied CBC/CBD tables are
empty, so populated configuration behavior and legacy screen parity remain
unverified.

The recovered modules are also available by their legacy menu names. CTMANB01
accepts the same movement and detail maintenance arguments shown above; CTMANB04
accepts the same eleven input paths as `comprobantes bancos generar`:

```sh
contable ctmanb01 movimientos importar CBC01.csv > bank-movements.csv
contable ctmanb01 detalles importar CBD01.csv > bank-movement-details.csv
contable ctmanb04 RECEIPT.csv CONCEPTS.csv JOURNAL.csv ACCOUNTS.csv \
  BANK_ACCOUNTS.csv MOVEMENTS.csv DETAILS.csv SUBJOURNALS.csv \
  BANK_SUBJOURNALS.csv DOCUMENT_TYPES.csv RATES.csv > bank-voucher.csv
```

The aliases keep the legacy dependency names while sharing the CSV data and
voucher logic described above. The populated-configuration and generated-
voucher parity gaps remain the same.

`ctmanb04` emits a CSV voucher draft; the separate `registrar-auto` command
writes its generated rows into new journal, state, and numbering files. It does
not reproduce the interactive `frmCTMANB04` form's number assignment or save
behavior.

Generate a bank voucher template from a receipt header and its concepts:

```csv
date,subjournal,voucher,bank_account,movement_type,movement_code,conversion_type,rate_date,rate_selection,custom_rate,document_number,document_date,reference_annex,cost_center,area,payment_method,memo,voucher_description
2025-01-31,90,AUTO,011,E,01,M,,,,001234,2025-01-31,,,,,INTERESES,Intereses del banco
```

```csv
movement_sequence,amount_mn
1,150.00
```

```sh
contable comprobantes bancos generar \
  bank-receipt.csv bank-concepts.csv journal.csv accounts.csv \
  bank-accounts.csv bank-movements.csv bank-movement-details.csv \
  subjournals.csv bank-subjournals.csv document-types.csv rates.csv \
  > bank-voucher.csv
contable comprobantes registrar-auto \
  periods.csv states.csv journal.csv bank-voucher.csv accounts.csv numbering.csv \
  journal-new.csv states-new.csv numbering-new.csv subjournals.csv \
  cost-centers.csv annexes.csv document-types.csv
```

The receipt file has exactly one row and the shown columns. `voucher_description`
is optional; when supplied, the generator repeats it across the voucher rows so
registration stores it as the header glosa. `memo` remains the bank-line glosa.
Use `AUTO` with `registrar-auto`, or supply a voucher number for manual
registration. Each concept names a one-digit CBC/CBD detail sequence and a
positive `amount_mn`. Bank-line and concept `memo` values are limited to 30
printable characters, matching the detail glosa limit in manual §5.1 (p.103).
A concept may also include native journal columns for document references,
annex, cost center, area, or payment method. The selected bank subjournal must
exist in Tables 02 and 42. The bank ledger account must be
configured for Table 15. `JOURNAL.csv` can use either `currency,amount` or
`mn_amount,us_amount`; the generator emits bimonetary voucher rows for either
input schema.
`payment_method` must be present exactly when the selected chart account has
that requirement, for both the bank line and each configured concept account;
the journal must include the column when any selected account requires it, and
the generator rejects a value on accounts without the setting.
The generator writes the bank line first, then the concept lines. Entry
movements debit the bank and credit their configured accounts; exit movements
credit the bank and debit their configured accounts. It rejects detail line
types other than `S` or `V`. A configured `S` sequence accepts at most one
concept; a `V` sequence accepts several, in input order.

Conversion `M` or `V` uses the voucher-date buy or sell rate. `F` requires a
rate date and `buy` or `sell`. `C` requires a custom rate. All concept amounts
start in MN. The result replaces `amount` with `mn_amount,us_amount` and can
feed the standard registration command. The manual does not establish concept
aggregation, generated line order, rounding, or exact output parity. The
supplied CBC/CBD tables have no active rows, so those behaviors remain
unverified.

Generate a manual cheque-voucher template through the legacy-named
`ctcheq01` command. The grouped `comprobantes cheques` command remains an alias.
Use one cheque header and its counter-account lines:

```csv
date,subjournal,voucher,bank_account,cheque_number,bank_document_type,currency,area,cost_center,payment_method,reference_annex,payee_annex_type,payee_annex,payee_name,concept,amount,conversion_type,rate_date,rate_selection,custom_rate
2025-01-31,02,AUTO,011,000123,CH,MN,,,,,P,001234,,Pago factura F001-12,250.00,M,,,,
```

```csv
account,annex,side,amount,document_type,document_number,document_date,memo
4212,,D,250.00,01,F001-12,2025-01-15,Pago factura
```

```sh
contable ctcheq01 generar \
  cheque.csv cheque-details.csv journal.csv accounts.csv bank-accounts.csv \
  subjournals.csv document-types.csv rates.csv > cheque-voucher.csv
contable comprobantes registrar-auto \
  periods.csv states.csv journal.csv cheque-voucher.csv accounts.csv numbering.csv \
  journal-new.csv states-new.csv numbering-new.csv subjournals.csv \
  - annexes.csv document-types.csv
```

The receipt is one row. The currency must match the bank account. The bank
document type must be an active Table 15 credit type. The cheque number must
not already appear for that bank account in the journal. Detail lines use
positive amounts and `D` or `H`; the bank line is `H`. The generator assigns
four-digit sequences, applies the receipt conversion to all lines, and rejects
the template unless it balances in MN and US. A payee annex is applied to
detail accounts with a matching chart annex type. A non-empty `payee_name`
requires that column in the journal so the value is retained. The manual form
enables the bank-line `payment_method` only when the bank account's chart
account requires it. Counter-lines use their own `payment_method` detail value
when their chart account requires it; they do not inherit the bank-line value.
The journal must include the column when any selected account requires it.
The generator rejects values on accounts without the setting. The manual form
does not expose a bank document-type field; the CSV requires an active Table 15
credit type because the legacy mapping is unknown. The manual's cheque print
format, cheque clearing, and legacy result parity remain open.

Use the legacy-named `ctcheq08` route for automatic cheque vouchers. The
grouped `comprobantes cheques-auto` command remains an alias.

```sh
contable export cp1252 /data/CTG01.DBF > CTG01.csv
contable ctcheq08 conceptos importar CTG01.csv accounts.csv \
  > cheque-concepts.csv
contable ctcheq08 conceptos consultar \
  cheque-concepts.csv accounts.csv
```

The importer keeps active Table 60 rows in `code,account,side,name` form. It
reads the account from description characters 1–14, the D/H side from
character 15, and the concept from character 25 onward. The account must exist
in the chart, be a posting account, and use manual registration. Imported keys
keep their original codes; the manual help describes `CTAxx`, while the supplied
company contains `CON01`.

Initialize or maintain the native catalog with add, modify, delete, and query:

```sh
contable ctcheq08 conceptos inicializar \
  > cheque-concepts.csv
contable ctcheq08 conceptos agregar \
  cheque-concepts.csv accounts.csv CTA01 141301 D "Entrega a rendir" \
  > cheque-concepts-new.csv
```

Native codes contain one to eight letters or digits. The account must be a
manual posting account, the side is `D` or `H`, and the concept name contains
one to 36 characters.

Apply the `automatic_cheques_60` entries from a CTUTIL50 equivalence plan:

```sh
contable ctcheq08 conceptos aplicar-equivalencias \
  cheque-concepts.csv parameter-updates.csv pcge-equivalences.csv \
  source-accounts.csv target-accounts.csv > cheque-concepts-pcge.csv
```

Use the Table 60 concept code as `record_key` and `account` as
`parameter_field`. The command checks the existing source account and validated
CTUTIL22 map, then checks every concept against the target chart. It skips other
plan groups and leaves the input unchanged. The normalized key and field do not
verify the legacy CTUTIL50 Table 60 mapping.

Generate a cheque voucher from Table 60 concepts:

```csv
concept_code,amount
CON01,250.00
```

```sh
contable ctcheq08 generar \
  cheque.csv cheque-concept-lines.csv cheque-concepts.csv journal.csv \
  accounts.csv bank-accounts.csv subjournals.csv document-types.csv rates.csv \
  > cheque-voucher.csv
contable comprobantes registrar-auto \
  periods.csv states.csv journal.csv cheque-voucher.csv accounts.csv numbering.csv \
  journal-new.csv states-new.csv numbering-new.csv subjournals.csv \
  - annexes.csv document-types.csv
```

The receipt uses the manual cheque header schema above. Each selected concept
supplies a positive amount; the catalog supplies its account and debit/credit
side. The concept name becomes the detail memo unless the detail CSV supplies
one. Detail CSVs may also contain native journal fields such as annex and
document references. The generator uses the same rate selection, cheque
uniqueness check, and bimonetary balancing path as manual cheques.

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
credit as expense. It adds bank and grand totals by currency. It skips rows
marked `_deleted=true`. The report records the selected dates, bank range,
order, and zero-row setting in its criteria row, so the Typst output can show
the applied filters. The report workflow is implemented by
[ctbanc02.rs](../src/contabilidad/ctbanc02.rs) and
[ctbanc02.typ](../reports/ctbanc02.typ).

Generate the issued-cheque report from an exported PCH01 or PCH02 table:

```sh
contable export cp1252 /data/PCH02.DBF > PCH02.csv
contable ctcheq02 PCH02.csv bank-accounts.csv \
  2025-01-01 2025-01-31 011 099 S > issued-cheques.csv
typst compile --root / \
  --input data=/path/to/issued-cheques.csv \
  reports/ctcheq02.typ issued-cheques.pdf
```

The date and bank-code ranges are inclusive. Use `S` to include the cheque
concept and `N` to omit it. The report reads `CH_DFECCHE`, `CH_CNUMCTA`,
`CH_CNUMCHE`, `CH_CNOMCHE`, `CH_CSUBDIA`, `CH_CNUMCOM`, `CH_NIMPOCH`,
`CH_CCODMON`, `CH_CESTADO`, and `CH_CCONCEP` from the exported cheque table.
The recovered routine searches the literal `EA` for the one-character
`CH_CESTADO` value and suppresses the concept for states `E` and `A`. Their
meaning remains unknown. The workpaper keeps the raw state and source currency
code. Legacy state handling and printed layout remain partial. The workflow is
implemented by
[ctcheq02.rs](../src/contabilidad/ctcheq02.rs) and
[ctcheq02.typ](../reports/ctcheq02.typ).

Generate the creditor cheque report from an exported PCH01 or PCH02 table and
the native annex list:

```sh
contable export cp1252 /data/PCH02.DBF > PCH02.csv
contable ctcheq09 PCH02.csv annexes.csv \
  2025-01-01 2025-01-31 ANNEX_TYPE_START ANNEX_CODE_START \
  ANNEX_TYPE_END ANNEX_CODE_END > creditor-cheques.csv
typst compile --root / \
  --input data=/path/to/creditor-cheques.csv \
  reports/ctcheq09.typ creditor-cheques.pdf
```

Use `annexes.csv` from the annex import steps above. The date and annex ranges
are inclusive. Annexes are ordered by type and code; both endpoints must exist
in `annexes.csv`. The report reads
`CH_DFECCHE`, `CH_CNUMCHE`, `CH_CSUBDIA`, `CH_CNUMCOM`, `CH_CNOMCHE`,
`CH_CCONCEP`, `CH_NIMPOCH`, `CH_CCODMON`, `CH_CVANEXO`, `CH_CCODIGO`, and
`CH_CESTADO` from the exported cheque table. It skips deleted and undated rows,
and excludes the one-character states `E` and `A`, following the recovered
`InStr("EA", CH_CESTADO)` condition. Their meaning and exact printed parity
remain unverified. The Typst report marks this result as partial.
The workflow is implemented by
[ctcheq09.rs](../src/contabilidad/ctcheq09.rs) and
[ctcheq09.typ](../reports/ctcheq09.typ).

Query cheques for one bank account:

```sh
contable export cp1252 /data/PCH01.DBF > PCH01.csv
contable ctcheq10 PCH01.csv bank-accounts.csv 011 > bank-cheques.csv
typst compile --root / \
  --input data=/path/to/bank-cheques.csv \
  reports/ctcheq10.typ bank-cheques.pdf
```

The selected account must exist in `bank-accounts.csv`. The recovered grid
fields are `CH_CNUMCTA`, `CH_DFECCHE`, `CH_CNUMCHE`, `CH_NIMPOCH`,
`CH_CNOMCHE`, and `CH_CESTADO`, in that order. The inquiry skips deleted rows
and keeps blank dates visible. The account currency and ledger account come
from the bank-account catalog. Rows retain source order because the legacy row
order within one account is not established. The Typst report marks this
workflow partial. Use
[ctcheq10.rs](../src/contabilidad/ctcheq10.rs) and
[ctcheq10.typ](../reports/ctcheq10.typ).

Print manual cheque vouchers for an inclusive cheque-number range:

```sh
contable export cp1252 /data/PCH01.DBF > PCH01.csv
contable ctcheq06 PCH01.csv bank-accounts.csv journal.csv annexes.csv \
  011 000001 000010 > /data/manual-cheque-vouchers.csv
typst compile --root / \
  --input data=/data/manual-cheque-vouchers.csv \
  reports/ctcheq06.typ manual-cheque-vouchers.pdf
```

Both cheque endpoints must exist for the selected bank account. The command
skips deleted rows and selects cheque numbers inclusively. It sorts by cheque
year and number, matching the recovered lookup index within the selected bank
account. It joins `CH_CSUBDIA` and `CH_CNUMCOM` to journal `subjournal` and
`voucher`, and includes the linked journal lines and currency totals. It resolves
the cheque annex through `annexes.csv` and shows the cheque payee. It keeps
`CH_CESTADO` and `CH_CSITUAC` as raw values; the recovered annulment condition
does not identify their field mapping. Exact field mapping and print layout
remain partial. See [ctcheq06.rs](../src/contabilidad/ctcheq06.rs) and
[ctcheq06.typ](../reports/ctcheq06.typ).

Maintain the cheque-voucher field layout:

```sh
contable export cp1252 /data/FORMATC.DBF > FORMATC.csv
contable ctcheq04 importar FORMATC.csv > cheque-format.csv
contable ctcheq04 listar cheque-format.csv NOMCHE
contable ctcheq04 modificar cheque-format.csv txtNOMCHE row 054 \
  > cheque-format-updated.csv
contable ctcheq04 agregar cheque-format-updated.csv txtOBS 056 022 T - 12 V H \
  "Observación" > cheque-format-new.csv
contable ctcheq04 eliminar cheque-format-new.csv txtOBS \
  > cheque-format-clean.csv
```

The importer skips deleted records and maps `FCAMPO`, `FFILA`, `FCOLUMNA`,
`FTIPFORM`, `FFORMATO`, `FLONCAM`, `FESTCAM`, `FTIPCAM`, and `FTEXTO` to
the native CSV columns. `listar` matches a control name or label. `consultar`
selects one exact control. `modificar` changes one field; use `-` to clear an
optional value. Rows and columns use three-digit values from `000` to `999`.
The CSV preserves the state and kind codes without inferring their meaning.
The manual reserves format changes for a consultant. The formatted cheque
printer that consumes this layout is not implemented yet.
See [ctcheq04.rs](../src/contabilidad/ctcheq04.rs).

Print a custom cheque-voucher layout for an inclusive cheque range:

```sh
contable ctcheq05 PCH01.csv bank-accounts.csv journal.csv annexes.csv \
  accounts.csv cheque-format.csv 011 000001 000010 12 > custom-cheques.csv
contable ctcheq05 texto custom-cheques.csv > custom-cheques.txt
typst compile --root / \
  --input data=custom-cheques.csv \
  reports/ctcheq05.typ custom-cheques.pdf
```

`cheque-format.csv` uses the native columns created by `ctcheq04 importar`.
The command reuses the manual cheque range selection and journal joins. It
positions supported cheque, voucher, account, annex, and detail values using
the format row and column fields. Set printer density to 10, 12, 15, or 20
characters per inch; it defaults to 12. The CSV includes source text lines and
lists visible controls whose values are not recovered. The Typst output marks
parity partial. `ctcheq05 texto` writes the positioned `line_text` rows as
UTF-8 plain text, one line per row; keep the CSV for its partial-parity and
unmapped-control metadata. Amount-in-words, company name, exchange conversion,
printer control sequences, and exact layout behavior remain unverified. See
[ctcheq05.rs](../src/contabilidad/ctcheq05.rs) and
[ctcheq05.typ](../reports/ctcheq05.typ).

Generate bank balances for a selected date and currency:

```sh
contable ctbanc01 journal.csv accounts.csv bank-accounts.csv \
  2025-01-31 MN > bank-balances.csv
typst compile --root / \
  --input data=/path/to/bank-balances.csv \
  reports/ctbanc01.typ bank-balances.pdf
```

The currency is `MN`, `US`, or `XX` for every bank-account currency. The report
matches journal rows by bank `annex` and ledger account, then emits MN and US
balances side by side. It reads converted amounts from `mn_amount` and
`us_amount`; when both are blank, it places `amount` in the currency named by
`currency`. It calculates prior balances through the day before the selected
date, selected-day debit income and credit expense, and current balances in
each currency. It skips rows marked `_deleted=true`. The currency filter selects
registered bank accounts; it does not hide the other currency balance. The
recovered report prints both currency columns and reads `DMNIMPOR` and
`DUSIMPOR`. Exact arithmetic and printed layout parity remain unverified. See
[ctbanc01.rs](../src/contabilidad/ctbanc01.rs) and
[ctbanc01.typ](../reports/ctbanc01.typ).

Emit native corporate totals from the registered bank accounts for a balance
date:

```sh
contable ctbanc03 journal.csv accounts.csv bank-accounts.csv \
  2025-01-31 XX > corporate-bank-balances.csv
typst compile --root / \
  --input data=/path/to/corporate-bank-balances.csv \
  reports/ctbanc03.typ corporate-bank-balances.pdf
```

The command reuses CTBANC01's account selection and balance calculations, then
sums the MN and US balances across the selected registered bank accounts. The
currency filter selects accounts by their registered bank currency. CSV rows
carry `parity_status=partial`; the report also marks parity partial. The menu
lists CTBANC03 as “BANCOS - SALDOS CORPORATIVOS,” but the supplied manual does
not describe its selection or aggregation rules. This native summary does not
claim legacy parity. See [ctbanc03.rs](../src/contabilidad/ctbanc03.rs) and
[ctbanc03.typ](../reports/ctbanc03.typ).

Emit compact bank-account balances with CTBANC04:

```sh
contable ctbanc04 journal.csv accounts.csv bank-accounts.csv \
  2025-01-31 XX > compact-bank-balances.csv
typst compile --root / \
  --input data=/path/to/compact-bank-balances.csv \
  reports/ctbanc04.typ compact-bank-balances.pdf
```

The command reuses CTBANC01 account selection and balances, then keeps each
bank account's current MN and US balances in a compact CSV/Typst report. The
currency filter selects accounts by their registered bank currency. CSV and
Typst output mark parity partial because the recovered menu lists CTBANC04 as
“BANCOS - SALDOS X CTA CTE-CHIC,” but the supplied manual and local recovery
files do not define its columns or selection rules. See
[ctbanc04.rs](../src/contabilidad/ctbanc04.rs) and
[ctbanc04.typ](../reports/ctbanc04.typ).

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

Maintain bank statement import models with CTFOES01:

```sh
contable ctfoes01 listar CTFOES.csv CTTABL.csv > bank-models.csv
contable ctfoes01 crear CTFOES.csv CTFESC.csv CTFESD.csv CTTABL.csv \
  M03 "New bank model" 02 /data/bank-statement.csv user 2026-12-16 new-model
contable ctfoes01 modificar CTFOES.csv CTFESC.csv CTFESD.csv CTTABL.csv \
  M03 "Updated bank model" 02 /data/bank-statement.csv user 2026-12-17 edited-model
contable ctfoes01 configurar-mapeo CTFOES.csv CTFESC.csv CTFESD.csv M03 \
  M03-formats.csv M03-conditions.csv user 2026-12-18 configured-model
contable ctfoes01 validar-preliminar configured-model/CTFOES.csv \
  configured-model/CTFESC.csv M03 > preview-readiness.csv
contable ctfoes01 copiar CTFOES.csv CTFESC.csv CTFESD.csv \
  M01 M02 "Main bank format copy" user 2026-12-16 copied-model
contable ctfoes01 eliminar copied-model/CTFOES.csv \
  copied-model/CTFESC.csv copied-model/CTFESD.csv M02 without-model
contable ctfoes01 importar CTFOES.csv CTFESC.csv CTFESD.csv \
  ESTADOSCTABCO.SQL imported-models > import-count.csv
```

`listar` joins each model's `FS_CENTFIN` to Table S3 and sorts by bank code and
model code. Its CSV includes the bank name, model name, file type, and a
`parity` column. `crear` requires an existing CSV, XLS, XLSX, or ODS input file
and an active Table S3 bank. It stores the file extension, supplied creator and
date, then adds the recovered default header and detail format rows: C01/C02
and D01-D07. `modificar` updates the model name, bank, path, type, modifier, and
date while preserving its CTFESC/CTFESD mapping rows. If an existing model has
no format rows, `modificar` restores the default C/D rows. `copiar` creates a
model row with the supplied name, user, and date, then copies the source model's
`CTFESC` and `CTFESD` rows under the new code. `eliminar` removes the selected
model and its format and detail rows.
`configurar-mapeo` reads full-schema CTFESC and CTFESD draft files containing
only the selected model's rows. Use a header-only CTFESD draft when the model
has no conditions. The command requires at least one C and one D mapping row,
validates block, sequence, numeric position, and condition fields, drops
conditions for D rows whose `FC_CCONDIC` flag is off, clears condition
consolidation when `FC_CCONSOL` is off, updates the modifier/date, and writes
the replacement tables to a new directory. CTFESD conditions require search
text and either a column (`COL`) or literal value (`DAT`).
`validar-preliminar` mirrors the recovered model-editor check: every D mapping
row needs a nonblank `FC_CNROCOL`. It emits the selected model's readiness and
any missing detail sequences as CSV.
`importar` reads one-line SQL `INSERT INTO ... VALUES` statements for CTFOES,
CTFESC, and CTFESD. It accepts UTF-8 or Windows-1252 input and normalizes
day/month/year dates to ISO form. Existing named models and their child rows
are replaced; unrelated rows remain. When an exported DBF CSV has an
`_deleted` metadata column, imported rows receive `_deleted=false`. The command
writes the imported model count as CSV.

Create, modify, mapping, copy, delete, and import write all three CSVs into a
new output directory. The directory must not exist. These commands store dates
without a time. The legacy grid interaction and preview, SQL execution and
persistence, and populated-result comparison remain open.
See [ctfoes01.rs](../src/contabilidad/conciliacion/ctfoes01.rs).

Import a bank CSV that has already been normalized to the statement fields:

```csv
date,reference,document_type,document_number,charge,credit,itf_key,consolidate_itf
2025-01-03,Cheque 1234,CH,001234,50.25,,,
2025-01-12,Depósito,EN,DEP-1,,300.00,,
```

```sh
contable ctfoes02 importar bank-accounts.csv document-types.csv \
  statements.csv statement-movements.csv 011 000101 001234 1250.00 \
  bank-source.csv statements-imported.csv statement-movements-imported.csv
```

Collect source errors before creating the statement and movement files:

```sh
contable ctfoes02 validar bank-accounts.csv document-types.csv \
  011 001234 bank-source.csv > bank-issues.csv

typst compile --root . --input data=../bank-issues.csv \
  reports/ctfoes02-inconsistencias.typ bank-issues.pdf
```

Validate an Excel or CSV bank statement against its CTFESC/CTFESD model and
report the source workbook cells:

```sh
contable ctfoes02 validar-workbook bank-accounts.csv document-types.csv 011 \
  bank-workbook.xlsx CTFESC.csv CTFESD.csv BANK01 \
  --sheet Movimientos > bank-issues.csv

typst compile --root . --input data=bank-issues.csv \
  reports/ctfoes02-inconsistencias.typ bank-issues.pdf
```

The workbook validator reads the account number from the C block and movements
from the D block. Its V002–V006 findings use the mapped Excel column and row.
For a missing cheque number, the recovered CONCAR report points to the document
type cell. The validator follows that location. A CSV-only validation reports
the normalized column name and record number. Invalid-date rows with movement
data are included up to the configured invalid-row stop count; empty trailing
rows are skipped.

The validator accumulates account-number mismatch, invalid date, missing or
unregistered document type, missing document number, invalid amount sides,
and ITF consolidation errors. ITF checks use the default consolidation mode;
pass `--sin-consolidar-itf` to validate rows as separate movements. Its CSV
contains `code,source_column,source_row,description`. A header-only issue CSV
means no supported import errors were found.

Show the recovered row-level date and document checks for one movement:

```sh
contable ctfoes043 validar document-types.csv 12 3 2025-01-03 CH "" \
  > movement-issues.csv
```

The command writes the row and sequence passed by the caller with the recovered
Spanish detail messages for an invalid date, a required document type, an
unregistered Table 15 type, or a missing cheque number. It returns a
header-only CSV when the row has none of those issues. The batch validator also
checks account numbers, amount sides, and ITF grouping. Legacy date display and
populated-result parity remain unverified. See
[ctfoes043.rs](../src/contabilidad/conciliacion/ctfoes043.rs).

The command creates a new statement header and its movement rows. The selected
six-digit statement number must be at least `000100` and must not already exist
for the bank. It compares the supplied source account number with the selected
bank-account row, checks each date and Table 15 document type, and maps a
charge to bank credit or a credit to bank debit. Exactly one amount side must
be positive. The statement dates are the earliest and latest movement dates;
the opening balance comes from the command line. Header charges and credits
sum rows with a nonempty reference, matching the legacy `CTESTC` totals. The
statement CSV preserves the opening balance and both totals for this imported
date range.

Type `CH` requires a numeric document number with at least four digits; the
importer stores its last four digits for reconciliation. Other types may have
a blank document number, matching the recovered SQL bank-import rule.
References and nonblank document numbers are limited to 20 characters. ITF
consolidation of `CH` rows is rejected because the native reconciliation
format requires a four-digit cheque number. An ITF group that combines charge
and credit rows is rejected because one native movement cannot represent both
sides. The imported rows receive sequential item numbers and situation `P`.
When a cheque number is longer than four digits, the movement CSV also carries
the original value in `source_document_number`. Native reconciliation uses the
last four digits in `document_number`; `ctfoes02 proyectar-sql` uses the
preserved source value for `ED_NUMDOCB`. Map a bank balance column as
`running_balance` to preserve it in the movement CSV as `source_running_balance`.
That value is informational; it is not part of the SQL insert. Other bank
workflows can ignore these optional columns.
The source CSV can start with the columns
`date,reference,document_type,document_number,charge,credit`. Optional
`itf_key`, `consolidate_itf`, and `running_balance` columns may follow in this
form. To map a bank CSV with different header names, pass a `--column-map` file:

```csv
field,source_column,start_position,end_position,transform
date,Fecha operación,,,identity
reference,Descripción,1,40,extract_text
document_type,Tipo,,,identity
document_number,Número,,,extract_number
charge,Cargo,,,absolute_amount
credit,Abono,,,absolute_amount
running_balance,Saldo,,,identity
```

```sh
contable ctfoes02 importar bank-accounts.csv document-types.csv \
  statements.csv statement-movements.csv 011 000101 001234 1250.00 \
  bank-source.csv statements-imported.csv statement-movements-imported.csv \
  --column-map bank-columns.csv
```

Each required field appears once. Optional `itf_key`, `consolidate_itf`, and
`running_balance` fields may also be mapped. Source headers must be unique. The
map uses header names, so source columns may appear in any order; unmapped
columns are ignored. `validar` and `importar` accept the same map. The
two-column `field,source_column` and four-column maps remain supported. In the
four-column form, `start_position` and `end_position` select a 1-based inclusive
character range from the source field. Blank or zero start uses the first
character; blank or zero end uses the end of the field. The five-column form
adds `transform`: `identity`, `legacy_text`, `extract_number`, `extract_text`,
`absolute_amount`, `absolute_amount_legacy`, `signed_charge`, or
`signed_credit`.
All transforms except `identity` clean source text before slicing. They remove
control and special characters filtered by the recovered `fValidaTextoExcel`
routine.
`absolute_amount` converts a dot-decimal amount to its absolute value, matching
RSLIB04 sequence 07. `absolute_amount_legacy` removes commas before taking the
absolute amount, matching the recovered sequence 05 and 06 handling for
separate amount columns. When both sequences share one source column,
`signed_charge` maps negative amounts to charge and `signed_credit` maps
nonnegative amounts to credit. The extraction transforms reproduce
`FExtraerNumero`:
they collect from a digit through the next ASCII or nonbreaking space and return
either the collected characters or the remaining text. Its outer loop stops at
the penultimate character, so an otherwise unconsumed final character is
dropped. Different slices or transforms may use the same source column.
Generate the column map from a fixed `CTFESC` D block:

```sh
contable ctfoes02 extraer-mapeo bank-workbook.xlsx CTFESC.csv BANK01 \
  --sheet Movimientos \
  > bank-columns.csv
```

The selected workbook sheet's Excel row 1 supplies the source headers. The
command maps `Fecha`, `Referencia`, `Tipo Documento`, `Numero Documento`,
`Monto cargo (-)`, `Monto abono (+)`, and optional `Saldo` to the bank import
fields. Sequence 04
without a position range uses the recovered number extraction. Sequences 05 and
06 use `absolute_amount_legacy` when they have separate source columns. When
they share a column, the map uses `signed_charge` and `signed_credit`, routing
negative values to charge and nonnegative values to credit. Sequence 07 uses
`absolute_amount`. For a bank CSV export, use that CSV with
`--column-map bank-columns.csv`. Use `extraer-movimientos` to read the workbook
directly and produce the standard import CSV.

The generated map rejects D-block rows with `FC_CCONDIC=S` or `FC_CCONSOL=S`.
Use `extraer-movimientos` to apply the worksheet's conditional D-block rules:

```sh
contable ctfoes02 extraer-movimientos bank-workbook.xlsx CTFESC.csv CTFESD.csv \
  BANK01 --sheet Movimientos --tables CTTABL.csv > bank-source.csv
```

The command accepts worksheet CSV exports and Excel/OpenDocument workbooks.
It reads workbooks in Rust without starting Microsoft Excel. By default it
uses the first sheet; pass `--sheet NAME` to select another. It keeps Excel
row and column coordinates, including leading blank rows and columns. Date
cells with a workbook date format become ISO date or datetime text. Other
values use their stored cell values. It applies `FC_CVALDEF` defaults, evaluates
CTFESD keyword and optional second-column matches in correlation order, and
applies source-column slices or fixed values. It maps signed sequence 05/06
amounts, sets ITF consolidation fields from matching CTFESD rows, and writes
the importer's standard CSV columns. When the selected format has no
`FC_CCONDIC=S` D-block rows, pass `-` and the command does not read CTFESD.
Otherwise, `CTFESD.csv` must include `FD_CCOLVAL` and `FD_CPALAB2` when it has
matching condition rows. For M03 and M04, a nonzero amount in column H emits an
ND/0909 movement before the mapped row in the default mode. Pass
`--sin-consolidar-itf` to add column H to the mapped charge instead. The
generated row keeps the source workbook row number. Pass
`--tables CTTABL.csv` loads the row with `TCOD=93,TCLAVE=CNTLINEA`. The
extractor parses `TDESCRI`'s first five characters with the recovered `Val`
conversion and rounds to an integer. A missing or zero value uses five. Without
the file, the default is five. Pass `--max-invalid-date-rows N` to override the
table value. Passing zero uses five.

When a separate `ctfoes02 importar` command consumes this output, pass the same
`--sin-consolidar-itf` setting to both commands. M03/M04 column H is transformed
during extraction.

Use `bank-source.csv` with `ctfoes02 validar` or `ctfoes02 importar`. The
extractor scans the whole input without the legacy prompt after each 30-row
window. Locale-specific number display, formula recalculation, the interactive
30-row search, template-specific running-balance formulas, and populated
legacy-output comparison remain partial.

Import a supported bank workbook directly into the native statement CSVs:

```sh
contable ctfoes02 importar-workbook bank-accounts.csv document-types.csv \
  statements.csv statement-movements.csv 011 000101 bank-workbook.xlsx \
  CTFESC.csv CTFESD.csv BANK01 \
  statements-imported.csv statement-movements-imported.csv \
  --sheet Movimientos --tables CTTABL.csv
```

The command reads the source account number and opening balance from the
selected format's C block. It extracts movement rows through the same D-block,
condition, and `CNTLINEA` rules as `extraer-movimientos`, then validates and
imports them through the same bank account and Table 15 checks as `importar`.
Pass `-` for `CTFESD.csv` when the selected format has no conditional rows.
`--max-invalid-date-rows` overrides the Table 93 value, and
`--sin-consolidar-itf` keeps flagged ITF rows separate. The command writes two
new CSV files and does not leave an intermediate movement CSV.

Extract the fixed account and opening balance from the model's C block:

```sh
contable ctfoes02 extraer-parametros bank-workbook.xlsx CTFESC.csv BANK01 \
  --sheet Movimientos \
  > bank-parameters.csv
```

`CTFESC.csv` must include its legacy `FC_CCODIGO`, `FC_CBLOQUE`,
`FC_CSECUEN`, `FC_CNROFIL`, `FC_CNROCOL`, `FC_CPOSINI`, and `FC_CPOSFIN`
columns. CSV input treats its first record as Excel row 1. Workbook input keeps
the selected sheet's physical Excel coordinates. `FC_CNROCOL` accepts an Excel
column name such as `A` or `AA`, or a 1-based numeric column. The command reads
only `FC_CBLOQUE=C`: sequence `01`
without a position range extracts the account number with the legacy number
routine, sequence `02` extracts the opening balance, and other configured
sequences use the configured cell slice for the account number. The output
contains `source_account_number` and `opening_balance`; pass those values to
`ctfoes02 importar`.

This projects the fixed C block only. It does not apply CTFESD conditions or
all template-specific source-balance rules. CTFOES04's recovered review
formula is implemented in the preview command; other source-balance behavior
and output parity remain open.

Build the CTFOES03 workbook preview directly from the configured model:

```sh
contable ctfoes03 previsualizar bank-accounts.csv document-types.csv \
  011 bank-statement.xlsx CTFESC.csv CTFESD.csv M01 > bank-preview.csv
typst compile --root . --input data=bank-preview.csv \
  reports/ctfoes03.typ bank-preview.pdf
```

The command extracts the source account and opening balance from the C block,
then applies D-block mappings and conditions to workbook movements. It checks
the source account against the selected bank and validates movement types
against Table 15. It preserves workbook row numbers, source order, and optional
ITF consolidation. For M03 and M04, a nonzero column H amount becomes an
ND/0909 movement before the mapped row. `--sin-consolidar-itf` adds that amount
to the mapped charge. The balance starts at the configured opening balance and
subtracts charges before adding credits. Use `--sheet` to select a workbook
sheet and `--tables` to load the invalid-date row limit from Table 93.

If the C block has no opening balance, M03 and M04 read cell I26. Other formats
derive it from the first movement's source balance plus charge minus credit.
The report labels selection and layout parity as partial. See
[ctfoes03.rs](../src/contabilidad/conciliacion/ctfoes03.rs).

Validate the same workbook with the CTFOES03 Validate action:

```sh
contable ctfoes03 validar bank-accounts.csv document-types.csv \
  011 bank-statement.xlsx CTFESC.csv CTFESD.csv M01 > bank-validation.csv
typst compile --root . --input data=bank-validation.csv \
  reports/ctfoes02-inconsistencias.typ bank-validation.pdf
```

The validator checks account, date, document type and number, amount side, and
ITF findings. It includes workbook cell coordinates when the mapping provides
them. The CTFOES03 button delegates these checks to the CTFOES02 validation
routine, so this route keeps that dependency. Its calculations and issue layout
remain partial against legacy output.

Build the CTFOES04 preliminary statement view from the extracted movement CSV:

```sh
contable ctfoes04 previsualizar bank-accounts.csv document-types.csv \
  011 001234 1250.00 2025 bank-movements.csv > bank-preview.csv
typst compile --root . --input data=bank-preview.csv \
  reports/ctfoes04.typ bank-preview.pdf
```

The command checks the source account against the selected bank account and
validates movement types and sides against Table 15. It filters rows to the
selected four-digit accounting year, keeps source order, places each grouped
ITF row at its last source row, and groups flagged rows by key and document
type by default. It calculates the running balance as opening balance minus
charge plus credit. Use
`--sin-consolidar-itf` to retain flagged rows individually. The report marks
legacy selection and presentation parity partial. The preview recomputes the
balance from the opening balance; it does not use a source `running_balance`
column. See [ctfoes04.rs](../src/contabilidad/conciliacion/ctfoes04.rs).

List imported bank statements for one account and accounting period:

```sh
contable ctfoes041 listar bank-accounts.csv statements.csv 011 2025-02 \
  > bank-statements.csv
typst compile --root . --input data=bank-statements.csv \
  reports/ctfoes041.typ bank-statements.pdf
```

The command reads the normalized statement headers and validates the selected
bank account. It filters by the selected statement end-date year and month,
then orders rows by statement number, start date, and end date. This follows
the recovered SQL handler's `frmCTFOES041` query, whose grid balance is
`opening_balance - charges + credits`. The released e-CONCAR PRO form instead
loads statements by bank without a period filter and calculates
`opening_balance + charges + credits`; no populated output resolves this
version conflict. Statement status is not stored in the current CSV header,
and populated legacy comparison is still needed. A selection with no matching
statements emits only the CSV header; Typst displays the legacy no-records
message. See
[ctfoes041.rs](../src/contabilidad/conciliacion/ctfoes041.rs).

Show one bank statement's movement detail:

```sh
contable ctfoes042 consultar bank-accounts.csv document-types.csv \
  statements.csv statement-movements.csv 011 000101 > statement-detail.csv
typst compile --root . --input data=statement-detail.csv \
  reports/ctfoes042.typ statement-detail.pdf
```

The command selects one statement by bank account and statement number. It
shows the account number, statement totals, and movement reference, document,
charge, credit, and running balance. Table 15 side `H` reduces the balance;
side `D` increases it. With no movements, the report shows a no-movements
message. The summary balance uses the statement header totals.
The statement CSV accepts optional trailing `legacy_ec_user`, `legacy_ec_date`,
and `legacy_ec_tipori` columns from a CTESTC export. Statement maintenance
preserves these values. CTFOES042 displays the user and date and maps origin
`A` to `AUTOMATICO`; any other present origin maps to `MANUAL`. Native statement
imports do not supply these legacy columns, so their metadata stays unavailable.
The movement CSV accepts an optional trailing `legacy_ed_ca` column from a
CTESTD export. Stored `D` and `H` values drive movement sides even when Table 15
now maps that document type differently. Movement maintenance preserves the
stored side while the document type stays the same. Blank or absent legacy
sides fall back to Table 15, and other values are rejected.
The report remains partial because native imports lack this metadata and exact
legacy print layout has not been compared. See
[ctfoes042.rs](../src/contabilidad/conciliacion/ctfoes042.rs).

Maintain and list the bank import reference rules:

```sh
contable ctfoes044 crear > CTFESD.csv
contable ctfoes044 agregar CTFESD.csv document-types.csv ABC \
  "NRO OPERACION" 01 C > CTFESD-updated.csv
contable ctfoes044 modificar CTFESD-updated.csv document-types.csv ABC \
  "NRO OPERACION" 01 D > CTFESD-configured.csv
contable ctfoes045 listar CTFESD-configured.csv ABC > bank-references.csv
```

`ctfoes044` stores a document-type match as CTFESD D-block sequence `03` and
an optional document-number source column as sequence `04`. The document type
must exist in Table 15. `-` or `NINGUNO` omits the number-column rule; when
modifying, that value leaves an existing sequence `04` rule unchanged. The
commands preserve other CTFESD columns and rows. `ctfoes045` lists sequence
`03` in correlation order, matching the legacy reference grid. This native
workflow accepts the reference keyword and column directly, so it does not
start Excel. The recovered update prompts and workbook-header selection have
not been compared with populated legacy results, so legacy parity remains
partial. See
[ctfoes044.rs](../src/contabilidad/conciliacion/ctfoes044.rs) and
[ctfoes045.rs](../src/contabilidad/conciliacion/ctfoes045.rs).

Flagged rows group by key and document type. They use the latest date, set the
reference to `CONSOLIDADO ITF`, and set the document number to `0`. The
`itf_key` column must be present and nonempty when a flagged row is
consolidated. ITF grouping is enabled by default. Pass
`--sin-consolidar-itf` to keep flagged rows separate. The command writes two
new files: a full replacement statement CSV and a full replacement movement
CSV. Output paths must be different and must not already exist; input files
remain unchanged. A mapped running balance is retained as
`source_running_balance`; consolidation retains the balance of the latest-dated
source movement in each group.

Project one imported statement into the fields passed to the recovered SQL
insert routine:

```sh
contable ctfoes02 proyectar-sql bank-accounts.csv document-types.csv \
  statements-imported.csv statement-movements-imported.csv \
  011 000101 operator 2025-01-31 CTESTC.csv CTESTD.csv
```

The command emits the 16 `EC_*` fields passed to the `CTESTC` insert and the
22 `ED_*` fields passed to the `CTESTD` insert. The selected statement must be
numbered `000100` or later and have pending movement rows. Supply the legacy
user and creation date explicitly because the normalized CSV model does not
store those audit values. `EC_SIT` and `ED_ESTADO` are `F` and `P`; the source
sets `EC_TIPORI` to `A`, writes `EC_FECSAL` from the start date, maps
`ED_CA` from the Table 15 side, and leaves the posting and reconciliation
fields blank or zero. The six-character date fields use the recovered
`YYMMDD` encoding; CSV date fields use `YYYY-MM-DD`.

The statement CSV is also the registry for sequence and duplicate-period
checks. If another bank already uses the selected six-digit statement number,
the projection assigns one greater than the highest existing number to both
output files. If the same bank already has the selected start and end dates,
the command stops at the legacy confirmation prompt; pass
`--allow-duplicate-period` to confirm and continue. The selected number in the
input CSV is still used to find the source rows, while the output records carry
the assigned number.

The projection refuses an over-width bank, reference, document type, document
number, or movement amount. It uses `source_document_number` when the imported
movement CSV preserves the full bank document number. Both output files must be
new paths; input files remain unchanged. This is a CSV projection of the
insert values, not a direct SQL Server or DBF writer. The complete physical
`CTESTC` schema, database field encoding, runtime date/user formatting,
locale-specific workbook coercion, and populated SQL comparison remain open.

The `importar` command accepts normalized CSV. The three extraction commands
read worksheet CSV or workbook files through the Rust spreadsheet reader.
`extraer-parametros` reads fixed C-block fields, `extraer-mapeo` builds a column
map from fixed D-block entries, and `extraer-movimientos` applies the recovered
conditional CTFESC/CTFESD rules. The import column map supports header matching,
direct character slices, and recovered text, number, and amount transforms.
Locale-specific date and number parsing, formula recalculation,
template-specific balance formulas, legacy report display, and exact legacy
report layout remain open. See
[ctfoes02.rs](../src/contabilidad/conciliacion/ctfoes02.rs).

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
do not change the header's charge or credit totals. Run
`contable conciliacion estados verificar`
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
item order. Movement `side` comes from Table 15 (`D` or `H`). A blank document
number is valid for non-cheque types. Initial statements without movements
still appear with their opening balance.

The statement columns are
`bank,number,start_date,end_date,balance_date,charges,credits,opening_balance`.
`balance_date` must equal `end_date` for both initial and monthly statements.

Movement item numbers are positive and unique within a statement. Movement
dates must fall inside the statement period. Only Table 15 types `EN`, `CH`,
`NA`, `ND`, `XA`, and `XC` are accepted. `D` types add to credits and `H`
types add to charges. Cheque document numbers contain their last four digits.
Amounts must be positive with at most two decimal places. The check report
shows stored opening balances, header totals, movement totals and differences.
It exits with status 1 when a monthly total differs and status 2 for invalid
input.

This validates and maintains statement headers and bank-reported movements. It
does not calculate the legacy monthly final balance, accumulate accounting
bank movements, match entries, apply Table 16 categories, or perform
reconciliation.

The legacy menu names these statement functions `CTCONE01` through
`CTCONE05`. Their command aliases use the same arguments as the workflows
above: `ctcone01` registers headers and movements, `ctcone02` consults or
searches headers, `ctcone03` emits the statement relation, `ctcone04` emits
statement details, and `ctcone05` changes a movement between pending and manual
reconciliation. The SQL menu's `CTCONE13` statement relation accepts the same
number-or-bank range, date range, and currency selection through `ctcone13`:

```sh
contable ctcone13 relacion bank-accounts.csv statements.csv numero \
  000101 000201 2025-01-01 2025-02-28 MN > statement-relation.csv
```

It uses the same CSV output and Typst report as `ctcone03`.

The SQL menu's CTCONE12 uses the matching `Consulta Estado Cuenta` title from
the recovered CTMENUW CTCONE22 entry, whose handler opens `frmCTCONE02`. Use
the SQL module name with the same lookup and search data contract:

```sh
contable ctcone12 buscar BANK_ACCOUNTS.csv STATEMENTS.csv 000201
contable ctcone12 consultar BANK_ACCOUNTS.csv STATEMENTS.csv 011 000101
```

The SQL menu dump contains only the generic menu form for CTCONE12. Its SQL
filters, persistence, and exact screen behavior remain unverified.

### Import a BBVA statement with CTCONC10

The SQL `frmCTCONC10` form selects a bank statement file and offers a
`Consolidar ITF` checkbox. The Rust command accepts a normalized CSV using the
`ctfoes02 importar` source columns. Supply bank, statement, source-account, and
opening-balance values explicitly:

```sh
contable ctconc10 importar bank-accounts.csv document-types.csv \
  statements.csv statement-movements.csv 011 000101 001234567890 500.00 \
  bank-source.csv statements-new.csv statement-movements-new.csv \
  --consolidar-itf
```

Omitting the ITF option keeps flagged rows separate. Pass
`--sin-consolidar-itf` to state that mode explicitly. The form metadata does
not establish the checkbox's initial value. The BBVA raw-file mapping, SQL
persistence, and populated legacy comparison remain unverified.

### Import a BCP statement with CTBCP10

The SQL `frmCTBCP10` form selects a bank statement file and offers a
`Consolidar ITF` checkbox. The Rust command accepts normalized CSV using the
shared CTFOES02 source columns. Supply the selected bank, statement,
source-account, and opening-balance values:

```sh
contable ctbcp10 importar bank-accounts.csv document-types.csv \
  statements.csv statement-movements.csv 002 000101 001234567890 500.00 \
  bank-source.csv statements-new.csv statement-movements-new.csv \
  --consolidar-itf
```

Omitting the ITF option keeps flagged rows separate. Pass
`--sin-consolidar-itf` to state that mode explicitly. The form metadata does
not establish the checkbox's initial value. The BCP raw-file mapping, SQL
persistence, and populated legacy comparison remain unverified.

### Import a Citibank statement with CTCIBK10

The SQL `frmCTCIBK10` form selects a bank statement file and offers a
`Consolidar ITF` checkbox. The Rust command accepts normalized CSV using the
shared CTFOES02 source columns. Supply the selected bank, statement,
source-account, and opening-balance values:

```sh
contable ctcibk10 importar bank-accounts.csv document-types.csv \
  statements.csv statement-movements.csv BANK STATEMENT \
  SOURCE_ACCOUNT_NUMBER OPENING_BALANCE \
  bank-source.csv statements-new.csv statement-movements-new.csv \
  --consolidar-itf
```

Omitting the ITF option keeps flagged rows separate. Pass
`--sin-consolidar-itf` to state that mode explicitly. The form metadata does
not establish the checkbox's initial value. The Citibank raw-file mapping,
SQL persistence, and populated legacy comparison remain unverified.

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

The maintenance screen's print action writes all validated entries for a
Typst report:

```sh
contable ctconp08 imprimir initial-entries.csv > initial-print.csv
typst compile --root / --input data=/path/to/initial-print.csv \
  reports/carga-inicial-conciliacion.typ initial-print.pdf
```

Without bank or date inputs, the Typst report includes every row and labels
both ranges as unrestricted.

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
`ledger_account`. For `currency,amount` journals, the journal currency must
match the bank account currency. For `mn_amount,us_amount` journals,
accumulation selects the matching bank-currency column and rejects a row that
has only the other currency. Currency conversion is not available. The Table 15
side must match the journal side, and the document type must be one of `EN`,
`CH`, `NA`, `ND`, `XA`, or `XC`.

The output carries the voucher date and document date separately, plus the
voucher key, sequence, bank, account, document reference, side, currency and
amount. Rows marked `_deleted=true` are omitted; when sequence is absent, row
positions still include those deleted lines. The journal must contain
`document_type` and `document_number` columns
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
contable ctconp04 comparar \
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

CTCONP06 maintains these selections as a one-statement CSV. Start a new file
with `-`, then pass each emitted file as the next input. These commands write a
complete replacement to standard output and do not modify the input file:

```sh
contable ctconp06 seleccionar - 011 000101 1 01 000002 0001 \
  > manual-pairs.csv
contable ctconp06 seleccionar manual-pairs.csv 011 000101 5 01 000004 0001 \
  > manual-pairs-next.csv
contable ctconp06 listar manual-pairs-next.csv 011 000101 \
  > selected-pairs.csv
contable ctconp06 deseleccionar manual-pairs-next.csv 011 000101 1 \
  > manual-pairs-final.csv
```

`seleccionar` and `deseleccionar` reject duplicate statement items and
accounting movements. `comparar` later verifies that each selector exists,
remains unmatched automatically, and has the same amount and side. Search a
comparison CSV by any displayed field with `ctconp06 buscar COMPARISON.csv
QUERY`; this helps locate either a statement item or accounting movement before
selecting a pair:

```sh
contable ctconp06 buscar reconciliation-preview.csv 000002 \
  > matching-rows.csv
```

Manual pairs are applied first and reported as `CONCILIADO`, `CANCELADO`,
`MANUAL`. The automatic matcher then runs on the remaining movements. The
command rejects a manual pair if the automatic matcher would already cancel
either movement. It reads the CSV and does not store the pairs, so supply it
again on each run.

The manual matches cheques by bank, last four document digits and amount. For
other document types, the matcher compares statement movement date with
accounting `document_date`. It also includes document type and debit or
credit side in the match key. The legacy prompt accepts `1` for month matching
or `2` for exact-date matching. `DATE_MODE` exposes this choice on preview and
definitive commands; it defaults to `2` for existing command lines. The mode
applies only to other document types. The matcher is in
[proceso.rs](../src/contabilidad/conciliacion/proceso.rs). Exact report and
interaction parity remain unverified. The manual names `P` and `D`
preliminary/definitive process modes; `comparar` implements the repeatable
preview and does not change reconciliation state. The `ctconp04` command maps
to the menu's CTCONP04 process entry and supports both preview and definitive
modes; generic `conciliacion` routes remain available. Pass the history file
after the manual-pairs argument to include pending rows from the latest
definitive run:

```sh
contable conciliacion comparar \
  bank-accounts.csv document-types.csv statements.csv statement-movements.csv \
  accounting-bank-movements.csv 011 000102 - reconciliation-history.csv \
  > reconciliation-preview.csv
```

For `comparar`, append `DATE_MODE` after the optional manual-pairs, history, and
initial-entry paths. For `definitivo`, append it after the required history and
the optional manual-pairs and initial-entry paths. Pass `-` for each skipped
path. Mode `1` groups other-document dates by year and month; mode `2` requires
the exact date. For example:

```sh
contable conciliacion comparar \
  bank-accounts.csv document-types.csv statements.csv statement-movements.csv \
  accounting-bank-movements.csv 011 000102 - - - 1 \
  > reconciliation-preview.csv
contable ctconp06 comparar \
  bank-accounts.csv document-types.csv statements.csv statement-movements.csv \
  accounting-bank-movements.csv 011 000102 manual-pairs.csv - - 1 \
  > reconciliation-preview.csv
contable conciliacion definitivo \
  bank-accounts.csv document-types.csv statements.csv statement-movements.csv \
  accounting-bank-movements.csv 011 000102 reconciliation-history.csv - - 1 \
  > reconciliation-history-new.csv
```

Pending statement items carry forward with a `CF:`-prefixed item identifier
that includes their original reconciliation month, statement and item. The
identifier remains stable while the item stays pending; source statement items
must not begin with `CF:`. Pending accounting rows retain their original
voucher date and key. A definitive run reads the same history automatically.

The reconciliation process also accepts these menu names:

- `CTCONP01` (`ctconp01`): accumulate bank movements.
- `CTCONP02` (`ctconp02 consultar`): query reconciliation control.
- `CTCONP03` (`ctconp03 corregir`): correct an accumulated movement.
- `CTCONP04` (`ctconp04 comparar` or `definitivo`): compare or finalize a
  statement.
- `CTCONP05` (`ctconp05 desconciliar`): undo a definitive run.
- `CTCONP06` (`ctconp06 comparar`): compare with manual pairs.
- `CTCONP07` (`ctconp07 eliminar`): remove one month's accumulated rows.
- `CTCONP08` (`ctconp08 listar`, `imprimir`, `agregar`, `modificar`, or
  `eliminar`): maintain initial entries and prepare the full print listing.
- `CTCONP09` (`ctconp09 carga-inicial`, `pendientes`, `estado-cuenta`, or
  `manuales`) and `CTCONP10` (the same verbs under `ctconp10`): emit document
  reports.

The recovered SQL form `frmCTCONP10` shows these four choices and the bank/date
selectors. The SQL menu maps the title to CTCONP10; the older CTMENUW menu
snapshot maps the same title to CTCONP09. Both aliases use the same report
workflows while that legacy module mapping remains unresolved.

Each alias takes the file paths and filters used by its corresponding workflow
above. `ctconp06 comparar` requires a manual-pairs CSV and emits the same
preview as `ctconp04 comparar`; it does not write definitive history. Both
commands accept the optional `DATE_MODE` documented above. These routes expose
the menu names, while legacy screen state and output parity remain unverified.

`ctconp01 JOURNAL ACCOUNTS BANK_ACCOUNTS DOCUMENT_TYPES YYYY-MM` selects bank
ledger movements dated in the requested month and emits them as CSV. Optional
cost-center and annex files follow the month. The
[CTCONP01 module](../src/contabilidad/conciliacion/ctconp01.rs) delegates to the shared
[movement accumulator](../src/contabilidad/conciliacion/movimientos_contables.rs).
The recovered SQL form has additional reconciliation controls and state. See
the [SQL coverage entry](sql-coverage.csv) for this route's limits.

The recovered `frmCTCONP02` form reads `CL_CONNRO` for its locked next-number
field. Its grid reads `CO_CONTIP`, `CO_CONNRO`, `CO_CONFEC`, `DTOC(CO_CONPRO)`,
`CO_HORAI`, `CO_HORAF`, and `CO_USER` in that order
(`decompiled.vb:431929-431932,432086-432092`). The public route takes a
one-row `NEXT_CONTROL` CSV with `next_reconciliation` and a `HISTORY` CSV with
`operation,number,closing_date,process_date,start_time,end_time,user`:

```sh
contable ctconp02 consultar next-control.csv control-history.csv [QUERY]
```

The output is one CSV with a `NEXT` row carrying the locked number, followed by
`HISTORY` rows for the grid. An optional query performs a case-insensitive
substring filter over the displayed history fields. The route preserves both
input files and history CSV order. Search matching, result ordering, native
DBF-to-CSV mapping, and populated-result parity remain unverified.

The recovered SQL `frmCTCONP03` form exposes consultation, search, and modify
controls over accumulated movements. `ctconp03 corregir` accepts the movement
CSV and selected movement key, then emits the corrected CSV to standard
output. It supports changes to document type, document number, or document
date. The SQL row-selection and persistence behavior remains unverified.

`ctconp05 desconciliar HISTORY BANK ultima|todas KEEP_MANUAL:S|N` writes a new
reconciliation-history CSV. `ultima` removes the bank's latest definitive run;
`todas` removes every definitive run. `S` retains manual matches from the
removed runs for reuse. The
[CTCONP05 route](../src/contabilidad/conciliacion/ctconp05.rs) delegates to
the shared history implementation. SQL update timing, displayed run metadata,
and populated legacy comparison remain unverified.

The report, query, and year-transfer entries also use their menu names:

- `CTCONR01` through `CTCONR05` expose the corresponding cancellation,
  accounting-movement, reconciliation-summary, pending-by-category, and
  pending-comparison workflows. `CTCONR04` retains its existing rubric report.
- `CTCONC01` and `CTCONC02` expose the accounting-movement and statement
  queries by bank.
- `CTCONM01` exposes the prior-year pending-transfer command.

These aliases accept the filters and optional inputs documented for each
workflow. The manual does not settle several report periods, formulas, or
layouts; those choices remain partial.

`ctconr02 PERIODS STATES JOURNAL ACCOUNTS RATES BANK_ACCOUNTS MN|US` exposes
the SQL menu's accounting-movement report. The recovered form has a currency
selector. The route uses the latest selected period from `periods.csv`; period
selection and printed layout parity remain unverified.

`ctconr03 HISTORY BANK_ACCOUNTS MN|US BANK_START BANK_END` emits the
reconciliation summary. It selects the latest history month and the latest run
for each bank in that month. The recovered form exposes currency and bank
bounds; legacy month selection, formulas, and printed layout remain unverified.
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
contable ctconp04 definitivo \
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

List definitive runs and search the normalized reconciliation history by a
bank, month, run, or statement substring. This generic history summary is
separate from the recovered CTCONP02 control grid described above:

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
contable ctconm01 reconciliation-history.csv 011 2025 \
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
contable ctconr01 reconciliation-history.csv bank-accounts.csv MN 011 099 \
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
contable ctconr05 reconciliation-history.csv bank-accounts.csv MN 011 099 \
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
period selection and visual parity remain unverified.

`Pendientes por Rubro` groups the selected banks' latest pending rows using
Table 16:

```sh
contable ctconr04 reconciliation-history.csv bank-accounts.csv MN 011 099 \
  > pending-by-rubric.csv
typst compile --root / \
  --input data=/path/to/pending-by-rubric.csv \
  --input currency=MN --input bank-start=011 --input bank-end=099 \
  reports/pendientes-rubro.typ pending-by-rubric.pdf
```

The report assigns pending cheques, debit notes, and credits/deliveries to the
corresponding Table 16 rubros. It also maps extorno abono/cargo rows to the
matching canceled-note rubros. The CSV retains the comparison source, statement
situation, movement date, and any stored accounting document date, and keeps
debit and credit separate. The comparison history does not preserve the
original description or rubric assignment, and cannot distinguish canceled
cheques (012) or manual regularizations (092). The latest-run choice, category
mapping for exceptional cases, and printed layout remain unverified; the Typst
report marks these gaps.

List accumulated bank-accounting movements with their latest definitive
reconciliation situation:

```sh
contable ctconc01 bank-movements.csv reconciliation-history.csv [QUERY] \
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
contable ctconc02 bank-accounts.csv document-types.csv statements.csv \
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

## Load annexes from another company with CTANEX07

Pass the source company's `CANxx.DBF`, the current native annex CSV, and the
annex type catalog. The command defaults to the DBF's CP1252 encoding; pass
`cp850` when that source uses CP850:

```sh
contable ctanex07 cargar /other/Concar80/CAN31.DBF \
  current-annexes.csv annex-types.csv loaded/
contable ctanex07 cargar /other/Concar80/CAN31.DBF \
  current-annexes.csv annex-types.csv loaded-cp850/ cp850
```

The command exports active DBF rows through the annex type catalog, writes
`loaded/ANEXOS.csv`, and leaves all three inputs unchanged. It appends rows
whose `(type, code)` key is missing from the current annexes; existing rows
remain unchanged. It unions the source and current CSV columns so source legacy
fields remain available. The output directory must not already exist.

The recovered CTANEX07 handler also copies CAO profile fields when present, but
the supplied manual describes selecting only `CANxx.DBF`, whose schema has no
CAO profile fields. This route imports the CAN table only; paired CAO selection
and transfer, exact destination table behavior, and populated-result parity
remain unverified. The earlier normalized-CSV form remains available as
`cargar-csv`; its previous `cargar` spelling is also accepted:

```sh
contable ctanex07 cargar-csv source-annexes.csv current-annexes.csv loaded/
contable ctanex07 cargar source-annexes.csv current-annexes.csv loaded/
```

The normalized-CSV form requires identical source and current columns.

### Import native annex CSVs with CTANEX08

The SQL menu's CTANEX08 loads annexes from an Excel workbook. The recovered
form shows template export, validation, and import actions, but its workbook
columns and SQL update rules are unknown. Use the native CSV format instead:

```sh
contable ctanex08 plantilla > source-annexes.csv
contable ctanex08 validar source-annexes.csv current-annexes.csv annex-types.csv
contable ctanex08 importar source-annexes.csv current-annexes.csv annex-types.csv loaded/
```

`plantilla` writes the base `type,code,name,reference,ruc,currency,status`
header. The importer also accepts the recognized person, contact, pension,
provider, and `legacy_*` columns supported by the native annex format. It
checks source and current rows against the annex type catalog, rejects
duplicate keys, and writes `loaded/ANEXOS.csv` with the union of both schemas.
Current rows win on matching `(type, code)` keys; only missing source keys are
appended. Both input files remain unchanged. This CSV contract and append rule
are native behavior; the legacy workbook schema, SQL side effects, and
populated-result parity remain unverified.

### Maintain native annexes with CTANEX01

Maintain the native annex CSV against the imported type catalog. The legacy
CTANEX01 command name is available for this maintenance workflow; the shared
`anexos` command remains available to other workflows:

```sh
contable ctanex01 agregar annexes.csv annex-types.csv C 20100000001 "Cliente de prueba" - 20100000001 MN V > annexes-new.csv
contable ctanex01 listar annexes-new.csv annex-types.csv prueba
contable ctanex01 modificar annexes-new.csv annex-types.csv 2 C 20100000001 "Cliente de prueba S.A." - 20100000001 MN V > annexes-updated.csv
contable ctanex01 eliminar annexes-updated.csv annex-types.csv 1 > annexes-deleted.csv
```

`listar` adds a one-based `row` column sorted by type and code. Use that row for
modify and delete. Commands write CSV to standard output and leave their inputs
unchanged. Deletion is a native command; the manual's maintenance description
does not establish legacy deletion behavior. The optional
`--complementary CAO.csv` import preserves CAO fields as `legacy_cao_*`
columns and maps `ATIPTRA`, `APATERNO`, `AMATERNO`, `ANOMBRE`, `ADOCIDE`, and
`ANUMIDE` to native person columns. It maps `ATELEFO`, `ADIRECC`, `APROVIN`,
`ADEPART`, `APAIS`, and `AZONPOS` to native contact columns. The source fields
remain available for review. When an older annex CSV lacks these native
columns, the matching maintenance command adds them and copies the imported CAO
values first.

The recovered e-CONCAR CTANEX01 batch loader can use a portable CSV template:

```sh
contable ctanex01 plantilla-carga > carga-anexos.csv
contable tablas-generales emitir CTG.csv > general-tables.csv
contable ctanex01 importar-csv carga-anexos.csv annexes.csv annex-types.csv \
  general-tables.csv > annexes.next.csv
```

The source columns match the recovered 15-column template. The importer checks
annex types, duplicate source keys, identity document formats, Table R2
nationality codes, residency fields, and the 2,000-row limit before it writes
any output. For domiciled people it resolves the Table R2 code whose name is
`PERUANO`. It maps person fields into the native annex profile, sets status to
`V`, and maps non-RUC identity numbers to the legacy ARUC slot while retaining
the identity document fields. Existing `(type, code)` rows keep their main
annex values. The importer fills a missing person profile and includes new
annexes in the replacement CSV. Use a separate output file and replace the
current dataset only after the command succeeds.

The portable dataset stores the old CTANCO and AFP profile values in the
annex CSV; it does not write the legacy companion DBF tables. Legacy audit
user/date fields, exact validation messages, workbook formatting, and SQL
side-effect parity remain unverified.

List and maintain these person details:

```sh
contable ctanex01 personas listar annexes.csv
contable ctanex01 personas modificar annexes.csv P PROV001 N "Pérez" "Rojas" \
  "Ana María" DNI 12345678 PERU NATIONAL_FOREIGN_CODE non_domiciled \
  > annexes-updated.csv
```

Pass the exact person-type code from `CAO.ATIPTRA`; `-` clears a value.
Surname and given-name fields are limited to 20 characters, person type to 1,
identity-document type to 2, document number to 15, nationality to 4, and the
national/foreign type code to 1. `national_foreign_type_code` maps CAO `ATIPPRO`;
the manual distinguishes national and foreign but does not document the stored
code values, so the field retains the raw code. `nationality` maps `ANACIO`.
For a natural person
(`N`) in annex types C, P, or H, the manual requires both surnames and given
names. Set `tax_residency_status` to `domiciled` or `non_domiciled`; `-` clears
it to unknown. CAO import leaves this native field blank; imported CAO fields
remain available under `legacy_cao_*`. The identity fields drive CTPDB01
checks. Voucher details carry annex codes and validate them when the annex
catalog is supplied; deletion does not scan every historical journal.

Create a person annex with CTANEX03 from a one-row entry CSV:

```csv
type,code,name,reference,ruc,person_type,paternal_surname,maternal_surname,given_names,identity_document_type,identity_document_number,national_foreign_type_code
C,20100000001,María Pérez Rojas,-,20100000001,N,Pérez,Rojas,María,1,12345678,N
```

```sh
contable ctanex03 agregar annexes.csv annex-types.csv person-annex.csv \
  > annexes-new.csv
```

The command checks the Table 07 type, duplicate annex key, RUC, and person
fields, then writes the new active annex with its person profile. Person type
is `N`, `J`, or `D`; the national/foreign type code is `N` or `E`. Identity
document types are `0`, `1`, `2`, `3`, `4`, `6`, `7`, or `A`. Type `D` sets
`tax_residency_status=non_domiciled`; other types leave it unknown. Currency
starts empty. The RUC must be present, but checksum validation parity is
unverified. Creation date, time, and user metadata are not stored.

List or maintain the contact fields available in CAO:

```sh
contable ctanex01 contacto listar annexes.csv
contable ctanex01 contacto modificar annexes.csv P PROV001 555-0100 \
  "Av. Ejemplo 123" Lima Lima Perú 15001 > annexes-updated.csv
```

The person columns map `ANACIO` to `nationality` along with the identity and
name fields. The contact columns map `ATELEFO` to `phone`, `ADIRECC` to
`address`, `APROVIN` to `province`, `ADEPART` to `department`, `APAIS` to
`country`, and `AZONPOS` to `postal_code`. Contact text limits follow the CAO
field capacities (30, 50, 30, 30, 30, and 10 characters). Pass `-` to clear a
field. `AFNACI` is mapped separately for honorarios pension calculations.

List and maintain the service-provider fields described in manual §4.2.1:

```sh
contable ctanex01 prestadores listar annexes.csv
contable ctanex01 prestadores modificar annexes.csv H H001 SEX YYYY-MM-DD \
  NATIONALITY EMAIL ESSALUD DOMICILE_CODE ROAD_TYPE ROAD_NAME NUMBER INTERIOR \
  ZONE_TYPE ZONE_NAME REFERENCE UBIGEO SITUATION DOUBLE_TAX_TREATY \
  > annexes-updated.csv
```

The profile columns are `provider_sex,provider_birth_date,nationality,
provider_email,provider_essalud_vida,provider_domicile_code,provider_road_type,
provider_road_name,provider_road_number,provider_interior,provider_zone_type,
provider_zone_name,provider_reference,provider_ubigeo,provider_situation,
provider_double_tax_treaty`. Widths follow the CAO DBF field definitions.
For annex type `H`, maintenance requires sex, birth date, nationality,
EsSalud Vida, and situation. For a non-domiciled provider, it also requires
`provider_road_type`, `provider_road_name`, `provider_road_number`,
`provider_interior`, `provider_zone_type`, `provider_zone_name`, and
`provider_reference`. The manual makes these address fields optional for a
domiciled provider. The validator recognizes person type `D` or
`tax_residency_status=non_domiciled`. `-` clears optional fields. The importer
keeps the raw CAO fields under `legacy_cao_*` and maps them to these typed
fields. The manual does not define the stored domicile, sex, EsSalud,
situation, or treaty codes; code-value parity and legacy screen behavior remain
unverified.

List or maintain the honorarios pension profile stored with each annex:

```sh
contable ctanex01 pensiones listar annexes.csv
contable ctanex01 pensiones modificar annexes.csv H H001 1980-09-01 02 0005 \
  FLUJO 12345678901 > annexes-pension-updated.csv
```

The profile columns are `provider_birth_date,pension_system,pension_institution,
commission_type,cuspp`. Use system `01` for ONP and `02` for AFP. AFP requires
`MIXTA` or `FLUJO`; ONP has no commission type or CUSPP. Use `-` to clear a
value. The importer retains the raw CAO and pension-table fields for review.

Emit the menu-mapped CTANEX06 report for one type or all types:

```sh
contable ctanex06 annexes.csv annex-types.csv C nombre 2 S > annex-report.csv
typst compile --root / --input data=annex-report.csv \
  reports/ctanex06.typ annex-report.pdf
```

Pass `-` as the type to select all annexes, matching the manual's `SIN ANEXO`
choice. Select `codigo` or `nombre` order, spacing `1` or `2`, and page by type
with `S` or `N`. Page-by-type output starts each selected type on a new page.
The report displays the native identity fields and ignores preserved legacy
columns. Its options follow §4.2.2 (manual p.35); exact spacing and printed
layout parity remain unverified.

Create a journal with columns
`date,subjournal,voucher,currency,account,side,amount`. Add the optional
`cost_center`, `area`, `annex`, `reference_annex`, `memo`, `document_type`,
`document_number`, `bank_reference`, `document_date`, `due_date`,
`document_reference_2_type`,
`document_reference_2_number`, `document_reference_2_date`, and
`payment_method` columns when needed. Dates use `YYYY-MM-DD`. Each voucher uses
one date within a subjournal. Side is `D` or `+` for debit, and `H` or `-` for
credit. Amounts have at most two decimal places. Keep each company and
accounting year in separate files.

Use the recovered menu names for these chart workflows: `ctplan01` for
maintenance, `ctplan05` for account lookup, `ctplan02` for automatic-only
accounts, `ctplan06` for chart-report range selection, and `ctplan07` for
format-assigned lists. The shared `plan-cuentas` commands remain available.

CTPLAN05 consults the chart in general or by an account query, as described in
manual §4.1.2 p.26. CTPLAN01 also exposes its `Consultar` and `Buscar` actions
through the same portable lookup:

```sh
contable ctplan05 accounts.csv > accounts-list.csv
contable ctplan05 accounts.csv Caja > accounts-match.csv
contable ctplan01 consultar accounts.csv 101 > accounts-match.csv
contable ctplan01 buscar accounts.csv Caja > accounts-match.csv
```

The command returns `code,name` rows sorted by account code. A query matches a
case-insensitive substring in the code or name. The manual and recovered forms
do not establish the legacy result fields, exact matching, ordering, or
selection behavior. The CSV lookup remains partial.

Create an account by writing a new chart file:

```sh
contable ctplan01 agregar accounts.csv 101103 "Caja chica" A > accounts-new.csv
```

The command accepts a one-to-eight-digit code and rejects duplicate codes. It
leaves the input file unchanged. Write output to a different file; shell
redirection to the input file would erase it before the command reads it.

Change or delete an account by writing a new chart file:

```sh
contable ctplan01 modificar accounts.csv journal.csv 101103 "Caja principal" A > accounts-new.csv
contable ctplan01 eliminar accounts.csv journal.csv 101103 > accounts-new.csv
```

The supplied journal is checked for account references. Rows marked
`_deleted=true` do not count as references; when the marker column is absent,
every row is active. A referenced account cannot be deleted or changed to type
`X`. An account with posting settings also cannot be changed to type `X`. The
commands only check that journal; include every journal that can reference the
chart in the supplied file. Write the output to a different file from the
inputs.

Configure fixed destinations, cost-center requirements, and manual registration
mode:

```sh
contable ctplan01 configurar accounts.csv 601101 true M - - > accounts-new.csv
contable ctplan01 configurar accounts.csv 601101 false M 921101 791101 > accounts-new.csv
```

The command adds missing settings columns and preserves existing chart fields.
Use `-` for an empty destination. Destination codes must exist and cannot be
title accounts or the source account itself. Manual §4.1 says an account marked
as requiring a cost center must not also have fixed debit or credit destinations.
The command rejects that combination, and consolidation also rejects it when
found in imported chart data. A fixed-destination account may target an account
that requires a cost center. In that case, the generated destination row carries
the source center, which must be present; otherwise the generated row clears the
center. This propagation remains unverified against legacy output.

Set or clear a company's external-account reference shown by the recovered
CTPLAN01 form:

```sh
contable ctplan01 configurar-externa accounts.csv external-accounts.csv \
  COMPANY_ACCOUNT EXTERNAL_ACCOUNT > accounts-new.csv
contable ctplan01 configurar-externa accounts-new.csv - \
  COMPANY_ACCOUNT '' > accounts-final.csv
```

The command updates `legacy_PCTAEXT`, preserves other chart fields, and checks a
nonempty external code against the imported external-account catalog. Pass an
empty shell argument (`''`) and `-` for the catalog to clear the link without
reading the catalog. Replace the example placeholders with account codes from
the two CSV files. The catalog check is a portable safeguard; its exact legacy
validation is unverified. Keep input and output paths distinct.

Configure balance levels, annex types, document references, due dates,
reference currency, bank reconciliation, area, inflation adjustment, payment
method, and tax-rate settings against the chart and imported Table 07 catalog:

```sh
contable ctplan01 configurar-control \
  accounts.csv annex-types.csv 10101 2 C - S N N MN N S N N - \
  > accounts-new.csv
```

`requires_area` maps to the legacy `PVAREA` flag. The manual describes its
cash-flow use for element-10 accounts and separately requires the center and
area checks for result accounts in the special cost-by-area reports. The same
chart flag supports both workflows. The manual uses `inflation_adjustment` to
mark accounts created by inflation correction; this flag stores the chart
setting only, and no inflation adjustment workflow is implemented yet.

`requires_payment_method=S` requires the `payment_method` detail field during
voucher validation. Codes are at most eight bytes, with no surrounding
whitespace or control characters.
`tax_rate_type=1` is for detraction accounts beginning `422`; type `2` is for
perception accounts beginning `401`. These codes follow the manual's Tasa 1 and
Tasa 2 descriptions; the supplied chart has no populated `PTASA` or
`PVMEDPAG` values, and tax calculation and payment-method reporting remain
unimplemented.

Maintain the independent SUNAT chart, assign company accounts, generate the
December preview, and review the CTBALS02 balance workpaper for PDT Renta Anual.
See [SUNAT chart, balance preview, and export](plan-cuentas-sunat.md) for the
CSV formats and commands (§11.5.1–§11.5.4). The text exporter accepts whole-sol
MN values only, omits rows without information, and skips SUNAT account `89` as
the recovered CTBALS02 handler does (`decompiled.vb:521877–521959`). The review
workpaper still retains zero-value accounts. Currency conversion, cents
rounding, and NIIF adjustment mapping remain unverified.

Import the payment-method catalog from Table 51 and the per-program settings
from either PGP table:

The legacy `cppagp01` command and the descriptive `tipo-pago-programa` command
share the same CSV workflow.

```sh
contable cppagp01 medios importar CTG.csv > payment-methods.csv
contable cppagp01 importar PGP01 PGP01.csv > payment-programs.csv
contable cppagp01 listar payment-programs.csv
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
contable cppagp01 configurar payment-programs.csv payment-methods.csv \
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


## Maintain honorarios setup

Create the native configuration, then set the account, document, subjournal,
withholding, and expense selections from manual section 4.11:

Replace the class placeholders below with account codes present in your chart.
The manual describes 46XXXX payable, 40XXXX withholding, and 63XXXX expense
accounts.

```sh
contable honorarios inicializar > honorarios.csv
contable honorarios configurar honorarios.csv accounts.csv document-types.csv \
  subjournals.csv cuenta-honorario 46XXXX MN > honorarios-new.csv
contable honorarios configurar honorarios-new.csv accounts.csv document-types.csv \
  subjournals.csv tipo-documento RH - > honorarios-doc.csv
contable honorarios configurar honorarios-doc.csv accounts.csv document-types.csv \
  subjournals.csv subdiario 91 - > honorarios-journal.csv
contable honorarios configurar honorarios-journal.csv accounts.csv document-types.csv \
  subjournals.csv parametros retencion-renta 40XXXX > honorarios-params.csv
contable honorarios configurar honorarios-params.csv accounts.csv document-types.csv \
  subjournals.csv cuenta-gasto 63XXXX - > honorarios-gasto.csv
contable honorarios listar honorarios-gasto.csv accounts.csv document-types.csv \
  subjournals.csv
```

The settings columns are `section,code,value`. `cuenta-honorario` stores the
account and its `MN` or `US` reference currency; `-` uses the chart's
`reference_currency`. `tipo-documento` accepts `RH` from Table 06. `subdiario`
stores one selected journal and replaces the previous selection. `cuenta-gasto`
stores expense accounts. `parametros` accepts `retencion-renta` with an account
code; `retencion-solidaridad` remains a deprecated manual field. Account,
document, and subjournal descriptions come from their catalogs at list time.

The same settings operations are available under the recovered module name
`cthonp01`: `inicializar`, `configurar`, `eliminar`, and `listar` take the same
arguments as the `honorarios` commands above. Both routes use the same native
CSV settings contract. Pension institution rate operations also accept the
`cthonp01 tarifas` prefix described below.

## Import Planilla honorarios tables

Import the electronic payroll tables from `PLANILLA.DBF` into the general-table
CSV:

```sh
contable export cp1252 /data/CTG01.DBF > general-tables.csv
contable ctcuar06 importar /data/PLANILLA.DBF general-tables.csv \
  > general-tables-updated.csv
```

`general-tables.csv` uses the exported Table General columns, including
`_deleted`. The importer copies active `R2` and `R6` rows with `TCOD`,
`TCLAVE`, `TDESCRI`, `TFECHA`, and `THORA`. It replaces active `R2` and `R6`
rows in the destination, preserves deleted rows and other table codes, and
marks imported rows active. It decodes DBF text as Windows-1252 and keeps
`TFECHA` in the eight-digit DBF date form. The source file must be named
`PLANILLA.DBF`; imported rows are ordered by `TCOD` and `TCLAVE`. The relation
between these tables and PLAME calculation inputs is not established.

## Build the monthly honorarios preview

Export Table 54 and build the selected month's honorarios archive from the
registered journal:

```sh
contable tablas-generales emitir general-tables.csv 54 > table-54.csv
contable cthono01 generar 202501 table-54.csv accounts.csv annexes.csv journal.csv \
  > honorarios-preview.csv
```

Table 54 `SUB` rows select subjournals. `CTP`, `CTR`, and `CTS` rows select
principal, fourth-category, and solidarity accounts. The output keeps the 28
legacy `HO_*` columns. `HO_USIMPO` and `HO_MNIMPO` accumulate amounts from all
three configured account roles by currency. The fourth-category and solidarity
fields take the last matching detail row in journal order. The archive includes
provider identity from the selected annex when the journal line contains an
annex key.

The journal may provide `us_amount` and `mn_amount` to preserve both stored
currencies. Otherwise, the command places `amount` in the selected `currency`
column and writes zero for the other currency. It leaves the recovered
`HO_USOTR`, `HO_MNOTR`, `HO_USNETO`, `HO_MNNETO`, and `HO_PORCTA` fields empty.
Rows sort by subjournal and voucher. The legacy archive stores one receipt row
per voucher. If a voucher has multiple CTP lines, nonempty document, currency,
exchange-rate, and provider fields must agree. Blank fields can be completed by
another CTP line; conflicting values stop generation instead of silently
replacing the receipt identity. Legacy series splitting, the derived fields,
row order, and exact monthly archive parity remain unverified.

## Query honorarios receipts with CTRHON01

Filter the generated honorarios archive by all periods or one period, with an
optional exact annex code:

```sh
contable ctrhon01 consultar honorarios-preview.csv todos - \
  > honorarios-all.csv
contable ctrhon01 consultar honorarios-preview.csv 2025/01 H001 \
  > honorarios-provider.csv
contable ctrhon01 consultar honorarios-preview.csv actual - \
  > honorarios-current-period.csv
typst compile --input data=honorarios-provider.csv \
  reports/ctrhon01.typ honorarios-provider.pdf
```

The period uses `YYYY/MM`, matching the recovered form mask. `actual` selects
the current local month, matching the manual's default when no period is
entered. The annex filter matches the full `HO_CODANE` value. The query
preserves archive row order, ignores `_deleted=true` rows, and writes a
criteria record followed by matching rows with all 28 `HO_*` columns. The PDF
shows receipt identity and archived amounts. The manual's linked voucher
status, origin, glosa, birth date, institution, commission type, pension detail,
and Excel report layout are not available in this archive query; those fields
and exact legacy parity remain open.

Apply the `honorarios_54` account entries from a CTUTIL50 equivalence plan:

```sh
contable cthono01 aplicar-equivalencias table-54.csv parameter-updates.csv \
  pcge-equivalences.csv source-accounts.csv target-accounts.csv \
  > table-54-pcge.csv
```

Use the Table 54 `code` as `record_key` and `name` as `parameter_field` for
`CTP`, `CTR`, and `CTS` account rows. The command checks the existing source
account and CTUTIL22 map, then validates the Table 54 account references against
the target chart. It skips other plan groups and leaves the input unchanged.
The normalized key and field do not verify legacy CTUTIL50 mappings.

## Maintain the honorarios archive

Browse one honorarios period in soles or dollars, or look up a document by its
document date, type, series, and number:

```sh
contable cthono02 listar honorarios-preview.csv 202501 MN > honorarios-month.csv
contable cthono02 consultar honorarios-preview.csv 2025-01-10 RH 001 000123 \
  > honorarios-edit.csv
```

The list follows the legacy document-date/type/series/number order and shows
the selected currency's principal amount. The lookup writes the complete
archive row, so it can be edited in a CSV editor. Save the modified row as
`honorarios-edit.csv`, then create a new archive file:

```sh
contable cthono02 modificar honorarios-preview.csv 202501 MN \
  2025-01-10 RH 001 000123 honorarios-edit.csv > honorarios-updated.csv
```

Modification accepts the document fields, provider identity, SUNAT suspension
form, percentage, and amounts for the selected currency. It preserves the
voucher identity, voucher date, currency, exchange rate, other-currency amounts,
and unmodeled archive columns. The selected honorarios period must remain
unchanged. Legacy field limits and validation messages are not fully recovered;
exact screen behavior and archive parity remain unverified.

The recovered CTHONO03 form also exposes consultation and modification. Use its
legacy command name for those same archive operations:

```sh
contable cthono03 consultar honorarios-preview.csv 2025-01-10 RH 001 000123 \
  > honorarios-edit.csv
contable cthono03 modificar honorarios-preview.csv 202501 MN \
  2025-01-10 RH 001 000123 honorarios-edit.csv > honorarios-updated.csv
```

CTHONO03 reuses the existing 28-field archive implementation. The recovered
screen mode and archive source are known, but field-level validation and exact
screen behavior remain unverified.

## Generate PLAME provider files with CTCUAR01

The manual §11.1.1, pp.483–486, maps `Genera Archivo Honorarios` to the
CTCUAR01 screen. Its CSV maintenance and PLAME export are available by the
legacy command name:

```sh
contable ctcuar01 inicializar > honorarios-plame.csv
contable ctcuar01 generar 202503 20123456789 honorarios-plame.csv output
```

The command uses the reviewed CSV contract documented in
[`honorarios-plame.md`](honorarios-plame.md) and emits the two fixed SUNAT text
files. It does not recover paid receipts automatically from legacy data or
implement the Libro 4.1 output. Exact legacy selection, screen behavior, and
file parity remain unverified.

Prepare a one-currency honorarios voucher draft from the configured accounts:

```csv
date,voucher,currency,payable_account,provider,document_number,document_date,expense_account,gross,withholding,cost_center,area,due_date,payment_method,annex,reference_annex,document_reference_2_type,document_reference_2_number,document_reference_2_date,memo
2025-01-15,AUTO,MN,460101,H001,RH01-000123,2025-01-10,630101,1000.00,80.00,-,-,-,-,-,-,-,-,-,Honorarios 000123
```

```sh
contable ctmovi10 generar honorarios.csv accounts.csv annexes.csv \
  document-types.csv subjournals.csv journal.csv receipt.csv > voucher.csv
contable comprobantes registrar-auto periods.csv states.csv journal.csv \
  voucher.csv accounts.csv numbering.csv journal-new.csv states-new.csv \
  numbering-new.csv subjournals.csv - annexes.csv document-types.csv
```

The generator debits the selected expense by gross, credits the configured
retention account by the entered withholding, and credits the payable account
by the difference. It validates the provider against annex type `H`, uses the
configured `RH` type and subjournal, and fills enabled account fields from the
receipt row. When a generated account requires `payment_method`, the receipt
value is copied to that generated line and must follow the chart's code rules
above. Use `AUTO` for automatic voucher numbering. Supply a
cost-center catalog to registration when required by the chart. The payable
account must store the provider through its H annex or H reference-annex
setting. Use `-` for empty optional receipt fields. An empty `memo` generates
the manual's default detail glosa from the H-annex name, `RH`, and receipt
number. If the default exceeds the 30-character field limit, provide a shorter
value for the affected glosa. You may append `voucher_description` after `memo` to supply a
separate voucher-header glosa; if omitted or blank, it uses the same default.
The generator carries that header value as `voucher_description` metadata for
the registrar, which stores it in voucher state. This command accepts manually
entered withholding. To use the manual's currency conversion, append
`conversion_type,rate_date,rate_selection,custom_rate` after `memo` or
`voucher_description`. `M` and `V` use the voucher-date buy or sell rate; `F`
uses `rate_date` and `rate_selection` `buy` or `sell`; `C` uses only
`custom_rate`. Pass `RATES.csv` as the final generator argument for `M`, `V`,
or `F`; pass `-` or omit it for `C`. Use `-` for unused conversion fields. The
receipt's `currency` is the source currency. With conversion enabled, the
generator emits paired `mn_amount` and `us_amount` fields and conversion
metadata for the normal registrar. Without conversion fields, it preserves
the single-currency output. For example, pass the daily rates file after a
receipt whose appended fields select `M` or `V`:

```sh
contable ctmovi10 generar honorarios-conversion.csv accounts.csv annexes.csv \
  document-types.csv subjournals.csv journal.csv receipt-conversion.csv \
  rates.csv > voucher.csv
```

Use the pension-enabled command below for
configured calculations and pension postings. Legacy database mappings remain
open. For PLAME files, use the reviewed monthly input described
in [Export honorarios to PLAME](honorarios-plame.md). AFP Net files use the
independent-worker CSV flow in
[Export independent honorarios to AFP Net](honorarios-afpnet.md). The historical
text layout is implemented from the supplied 2015 manual; AFP Net importer
acceptance remains unverified.

## Generate an honorarios voucher with pension calculations

Add the historic rules and accounts to `honorarios.csv`. Values below
illustrate the supplied 2015 manual; they are examples, not assumed defaults:

```sh
contable honorarios configurar honorarios.csv accounts.csv document-types.csv   subjournals.csv parametros tasa-retencion-renta 10 > honorarios-rate.csv
contable honorarios configurar honorarios-rate.csv accounts.csv document-types.csv   subjournals.csv parametros limite-retencion-renta 1500 > honorarios-limit.csv
contable honorarios configurar honorarios-limit.csv accounts.csv document-types.csv   subjournals.csv parametros rmv 750 > honorarios-rmv.csv
contable honorarios configurar honorarios-rmv.csv accounts.csv document-types.csv   subjournals.csv parametros tope-prima-seguro 8451.04 > honorarios-cap.csv
contable honorarios configurar honorarios-cap.csv accounts.csv document-types.csv   subjournals.csv parametros fecha-regimen-pension 2014-08-01 > honorarios-effective.csv
contable honorarios configurar honorarios-effective.csv accounts.csv document-types.csv   subjournals.csv parametros fecha-limite-afiliacion 1973-08-01 > honorarios-age.csv
contable honorarios configurar honorarios-age.csv accounts.csv document-types.csv   subjournals.csv parametros anexo-pension V > honorarios-annex.csv
```

Configure `cuenta-pension` with `afp-aporte`, `afp-comision`,
`afp-prima`, and `onp-aporte` account codes as needed. Each account must be a
payable account, use the configured pension annex type, and require document
reference.

Create the institution rate table:

```sh
contable cthonp01 tarifas inicializar > pension-rates.csv
```

Import active rates from an exported legacy `CSISPEN.DBF` table:

```sh
contable export cp1252 /data/CSISPEN.DBF > CSISPEN.csv
contable cthonp01 tarifas importar honorarios.csv annexes.csv CSISPEN.csv \
  > pension-rates.csv
```

The importer maps `SP_CTPSIST` and `SP_CCODIGO` to system and institution,
then maps the four `SP_N*` rate fields into the native rate columns. It omits
deleted rows and requires each institution to exist in the configured pension
annex type. Keep the exported source CSV: the current calculation does not use
`SP_CDESCRI`, `SP_DFECVIG`, or `SP_CEDITAR`.

Its columns are `system,institution,contribution_rate,mixed_commission_rate,
flow_commission_rate,insurance_rate`.
Each rate accepts up to four fractional digits to preserve the precision of
the legacy `CSISPEN` numeric fields. Generated deduction amounts round to
cents; comparison with populated legacy vouchers is still pending.
The manual's examples include these historical values:

```csv
system,institution,contribution_rate,mixed_commission_rate,flow_commission_rate,insurance_rate
02,0005,2.50,0.35,0.35,1.23
01,0008,5.00,,,
```

Maintain the rate rows with the same six-column schema. ONP rows accept only a
pension contribution rate; AFP rows accept contribution, mixed commission,
flow commission, and insurance rates. The system and institution pair is the
row key, and edits keep that key unchanged. Each add or edit entry file has the
same six-column header and exactly one row.

```sh
contable cthonp01 tarifas listar pension-rates.csv
contable cthonp01 tarifas consultar pension-rates.csv 02 0005
```

Run one mutation, review the output, then replace the source:

```sh
contable cthonp01 tarifas agregar honorarios.csv annexes.csv \
  pension-rates.csv new-rate.csv > pension-rates.next.csv
mv pension-rates.next.csv pension-rates.csv
```

Use these commands to edit or remove a rate:

```sh
contable cthonp01 tarifas modificar honorarios.csv annexes.csv pension-rates.csv \
  02 0005 updated-rate.csv > pension-rates.next.csv
contable cthonp01 tarifas eliminar pension-rates.csv 02 0005 \
  > pension-rates.next.csv
```

The manual describes creating, editing, and deleting rates by pension system
and AFP/ONP annex. The CLI preserves file order and writes the updated CSV to
stdout for review before replacement. Adding or editing a rate requires the
settings and annex catalogs; the institution must exist under the configured
`anexo-pension` annex type.

Prepare one receipt row with the base honorarios fields and calculation or
conversion choices. The provider birth date, pension system, institution,
commission type, and CUSPP come from the selected H annex. An optional
`voucher_description` column can be placed after `memo`:

```csv
date,voucher,currency,payable_account,provider,document_number,document_date,expense_account,gross,withholding,cost_center,area,due_date,payment_method,annex,reference_annex,document_reference_2_type,document_reference_2_number,document_reference_2_date,memo,voucher_description,conversion_type,rate_date,rate_selection,custom_rate,calculate_pension,pension_contribution,pension_commission,pension_insurance
2025-03-10,AUTO,MN,460101,H001,RH01-000123,2025-03-10,630101,1550.00,,-,-,-,-,-,-,-,-,-,Honorarios detalle,-,M,-,-,AUTO,,,
```

Use pension system `01` for ONP and `02` for AFP. AFP commission type is
`MIXTA` or `FLUJO`. Blank withholding is calculated only when gross
converted to soles is greater than the configured retention limit.
`calculate_pension` accepts `AUTO`, `S`, or `N`: `AUTO` applies rates when
the receipt date is on or after the regime date and converted gross exceeds the
RMV. Use `S` to calculate below the RMV; use `N` to disable calculations.
Explicit withholding or pension amounts override calculated amounts. Providers
born on or after the affiliation cutoff need a pension system. Providers without
a pension system cannot have pension deductions.

Older receipt CSVs that repeat the four profile values remain accepted during
migration. Any value supplied there must match the selected provider's annex
profile when both are populated.

For MN receipts, pass `-` as the exchange-rate file. For US, `M` and `V` use
the daily buy or sell rate on the receipt date; `F` uses `rate_date` and
`rate_selection`; `C` uses `custom_rate`, capped at `9999.999999`.

Generate balanced journal rows and pass them to the normal registrar:

```sh
contable ctmovi57 generar honorarios.csv accounts.csv annexes.csv \
  document-types.csv subjournals.csv journal.csv pension-rates.csv rates.csv \
  pension-receipt.csv > voucher.csv
```

The SQL menu also exposes this form as CTMOVI17. Use the same input contract
through its legacy route:

```sh
contable ctmovi17 generar honorarios.csv accounts.csv annexes.csv \
  document-types.csv subjournals.csv journal.csv pension-rates.csv rates.csv \
  pension-receipt.csv > voucher.csv
```

The generator debits expense by gross, credits configured tax and pension
accounts, then credits payable for the remaining amount. Pension accounts use
the institution annex and receipt `RH` document reference. An empty `memo`
uses the same manual-defined detail glosa as the standard honorarios path. An
empty or omitted `voucher_description` uses that default for the voucher header;
the generated `voucher_description` metadata is stored in voucher state.
Rates, thresholds, and account mappings come from CSV. This implements the
documented calculation choices; historical rounding, USD insurance-cap
conversion, remaining legacy metadata, and full legacy parity remain
unverified. The PLAME exporter reads separately reviewed monthly data; see
[Export honorarios to PLAME](honorarios-plame.md). AFP Net contributions are
maintained separately through
[the AFP Net independent-worker workflow](honorarios-afpnet.md); they are not
derived from these vouchers.

Import account-format catalogs from Table General 10–13 and 20, 21, 23, 71,
and 72. Maintain the primary report formats:

```sh
contable ctplan01 formatos importar CTG.csv > account-formats.csv
contable ctplan01 formatos configurar accounts.csv account-formats.csv \
  10101 1101 - - - > accounts-formatted.csv
contable ctplan01 formatos configurar accounts-formatted.csv account-formats.csv \
  60101 - - 1201 0010 > accounts-cost-formatted.csv

contable ctplan01 formatos configurar-alternos accounts.csv account-formats.csv \
  65901 B023 - - - - > accounts-alternate-income-expenses.csv
contable ctplan01 formatos configurar-alternos accounts-alternate-income-expenses.csv account-formats.csv \
  10101 - - 2001 - - > accounts-alternate-balance.csv
```

The importer writes `table,code,name,alternate_code`. Table 10 descriptions use
characters 1–35 as the rubric name and characters 57–60 as the alternate
rubric code, following the manual's fixed description fields. The alternate
code only counts when characters 36–56 are blank; a description that runs
continuously through those columns is label text, not a rubric reference.
Other tables leave `alternate_code` blank. Existing three-column catalogs
remain valid.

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

`contable centros-costo crear` emits this empty native catalog as a setup
convenience; it does not import or infer Table 05 records.

```sh
contable centros-costo crear > centers.csv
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

CTCOST workpapers omit journal rows marked `_deleted=true` from their movement
and balance totals.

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

Emit the monthly or year-to-date cost-center and rubric report:

```sh
contable ctcost09 periods.csv states.csv journal.csv accounts.csv rates.csv \
  account-formats.csv centers.csv 2025-03 MN 010 099 acumulado \
  > cost-center-rubrics.csv
typst compile --root / \
  --input data=/path/to/cost-center-rubrics.csv \
  --input month=2025-03 --input currency=MN \
  --input center-start=010 --input center-end=099 \
  --input mode=acumulado reports/ctcost09.typ cost-center-rubrics.pdf
```

Choose `mensual` for the selected month or `acumulado` for the native
January-through-month calculation. The selected period must be consolidated.
The CSV puts Table 12 rubrics in paired debit and credit columns and marks the
scope partial. The legacy accumulation boundary, net formula, and exact column
layout remain unverified.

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

Emit cost-center activity by account and annex:

```sh
contable ctpvc01 journal.csv accounts.csv account-formats.csv centers.csv \
  annexes.csv 3 60100 69999 000001 999999 001 999 \
  2025-01-01 2025-03-31 N S cuenta-anexo-centro \
  > cost-center-annex-account.csv
typst compile --root / \
  --input data=/path/to/cost-center-annex-account.csv \
  --input annex-type=3 \
  --input account-start=60100 --input account-end=69999 \
  --input annex-start=000001 --input annex-end=999999 \
  --input center-start=001 --input center-end=999 \
  --input date-start=2025-01-01 --input date-end=2025-03-31 \
  --input summarized=N --input include-reference=S \
  --input order=cuenta-anexo-centro \
  reports/ctpvc01.typ cost-center-annex-account.pdf
```

The date filter uses `document_date`, matching the recovered legacy `DFECCOM2`
filter and the report's `FEC.DCMTO.` heading. Provide existing account, annex,
and cost-center range endpoints. Use `S` or `N` for summarized output and
reference-annex display. Choose `cuenta-anexo-centro` or
`centro-cuenta-anexo` for the sort order. The report marks the workpaper as
partial because the legacy summary grouping, amount presentation, and layout
have not been compared with a legacy result.

Emit the SQL menu's monthly annex-rubric-account report:

```sh
contable ctcost28 periods.csv states.csv journal.csv accounts.csv rates.csv \
  account-formats.csv centers.csv annexes.csv document-types.csv \
  2025-03 MN 010 099 detallado voucher \
  --annex-range 3 000001 3 999999 > cost-center-annex-rubric.csv
typst compile --root / \
  --input data=/path/to/cost-center-annex-rubric.csv \
  --input month=2025-03 --input currency=MN \
  --input center-start=010 --input center-end=099 \
  --input detail-mode=detallado --input date-basis=voucher \
  --input annex-type-start=3 --input annex-code-start=000001 \
  --input annex-type-end=3 --input annex-code-end=999999 \
  reports/ctcost28.typ cost-center-annex-rubric.pdf
```

Select a consolidated month, `MN` or `US`, and inclusive cost-center
endpoints. Use `detallado` for journal rows or `resumen` for totals by center,
annex, and Table 12 rubric. The optional `--annex-range` uses inclusive
type/code endpoints. Choose `voucher` or `document` for the date field. The
recovered form does not identify the date field or SQL aggregation rules, so
the CLI makes its date basis explicit. The CSV and PDF mark parity partial;
legacy row selection, aggregation, signs, ordering, and layout remain
unverified.

Emit the analytical cost-by-area report:

```sh
contable ctcost41 journal.csv accounts.csv centers.csv areas.csv states.csv \
  2025-01-01 2025-03-31 001 999 01 99 N ambas > costs-by-area.csv
typst compile --root / \
  --input data=/path/to/costs-by-area.csv \
  --input date-start=2025-01-01 --input date-end=2025-03-31 \
  --input center-start=001 --input center-end=999 \
  --input area-start=01 --input area-end=99 \
  --input change-sign=N --input glosa=ambas \
  reports/ctcost41.typ costs-by-area.pdf
```

The report filters voucher dates, cost centers, and Table 26 area codes, then
lists matching documents in area and center order. `states.csv` supplies the
principal voucher description when the glosa choice is `principal` or `ambas`;
use `-` when selecting `movimientos`. The journal needs an `area` column and
selected account rows need both `requires_cost_center=true` and
`requires_area=S`. Debit and credit stay separate because the sign formula and
report layout remain unresolved, so the report is partial.

Emit the summary cost-by-area report:

```sh
contable ctcost42 journal.csv accounts.csv centers.csv areas.csv \
  2025-01-01 2025-03-31 001 999 01 99 N S 2 > costs-by-area-summary.csv
typst compile --root / \
  --input data=/path/to/costs-by-area-summary.csv \
  --input date-start=2025-01-01 --input date-end=2025-03-31 \
  --input center-start=001 --input center-end=999 \
  --input area-start=01 --input area-end=99 \
  --input change-sign=N --input page-break=S --input spacing=2 \
  reports/ctcost42.typ costs-by-area-summary.pdf
```

The report aggregates matching journal lines by center and area. It requires
both `requires_cost_center=true` and `requires_area=S`, applies the selected
sign change to debit-minus-credit totals, and keeps US and MN totals separate.
`page-break` starts each center on a new page when set to `S`; `spacing` adds
0 through 9 points to the table's vertical cell padding. The formula and print
layout remain unverified against CONCAR, so the CSV and report mark the work
partial.

Emit cost-center expenses by account and document:

```sh
contable ctcost43 journal.csv accounts.csv centers.csv states.csv \
  2025-01-01 2025-03-31 001 999 60100 69999 N ambas > costs-by-account.csv
typst compile --root / \
  --input data=/path/to/costs-by-account.csv \
  --input date-start=2025-01-01 --input date-end=2025-03-31 \
  --input center-start=001 --input center-end=999 \
  --input account-start=60100 --input account-end=69999 \
  --input change-sign=N --input glosa=ambas \
  reports/ctcost43.typ costs-by-account.pdf
```

The CSV lists cost-center accounts by center, account, voucher date, and
voucher. It includes principal, movement, or both glosas and separate US/MN
debit and credit amounts. Use `-` for `states.csv` when selecting
`movimientos`; principal glosa needs the voucher-state file. CSV replaces the
legacy spreadsheet output. The workpaper and Typst layout mark legacy sign,
subtotal, and presentation parity as unresolved.

Emit the obsolete cost-center movement workpaper for one month:

```sh
contable ctcost44 journal.csv accounts.csv centers.csv 2025-01 001 - \
  > cost-center-movements.csv
typst compile --root / \
  --input data=/path/to/cost-center-movements.csv \
  --input month=2025-01 --input center=001 --input annex-start=- \
  reports/ctcost44.typ cost-center-movements.pdf
```

The manual marks CTCOST44 as no longer used. The recovered form names a cost
center, month, and starting annex; this workpaper selects by voucher month and
center, and applies the annex lower bound when it is not `-`. It shows the
available account, document, cheque-reference, memo, currency, debit/credit,
and amount fields. It does not validate voucher finalization or calculate the
legacy income, expense, and balance columns. Selection and print parity remain
unverified.

Report monthly class-6 origin and class-9 destination totals (manual §7.3.4.2;
recovered CTCOST12):

```sh
contable ctcost12 run-2025-01/journal.csv accounts.csv \
  2025-01 MN 62 68999 > ctcost12.csv
typst compile --root / --input data=ctcost12.csv \
  --input month=2025-01 --input currency=MN \
  --input account-start=62 --input account-end=68999 \
  reports/ctcost12.typ ctcost12.pdf
```

Run the report against the consolidated journal so generated destination rows
carry their source account. For imported vouchers, it also reads `DCTAORI`
preserved as `legacy_dctaori`. It groups selected-month class-6 to class-9 rows
by source and destination, then reports debit, credit, net, source subtotals,
and the grand total in `MN` or `US`. Rows generated by the cost-center transfer
table are not part of this account-destination report. The recovered handler
uses the same origin/destination grouping and amount columns; exact eligibility,
ordering, and printed layout remain unverified against populated legacy output.

For a chart-only review of configured destinations, use the separate
`cuentas-origen-destino` mapping workpaper. It does not report movements.

List monthly cost-center movement by document and account:

```sh
contable ctcost32 periods.csv states.csv journal.csv accounts.csv rates.csv \
  centers.csv 2025-01 010 099 60100 69999 ambas N \
  --references annexes.csv document-types.csv > cost-center-movements.csv
typst compile --root / \
  --input data=/path/to/cost-center-movements.csv \
  reports/ctcost32.typ cost-center-movements.pdf
```

Select a consolidated month, inclusive center and account ranges, `principal`,
`movimientos`, or `ambas` for glosa, and `S` or `N` for opposite signs. The CSV
keeps MN and US debit and credit separate and includes account, document, and
center totals. Legacy amount signs and exact print layout remain unverified.

Consolidate cost-center account activity by center level:

```sh
contable ctcost34 periods.csv states.csv journal.csv accounts.csv rates.csv \
  account-formats.csv centers.csv 2025-03 MN 010 099 2 \
  --references annexes.csv document-types.csv > cost-center-accounts.csv
typst compile --root / \
  --input data=/path/to/cost-center-accounts.csv \
  --input month=2025-03 --input currency=MN \
  --input center-start=010 --input center-end=099 --input center-level=2 \
  reports/ctcost34.typ cost-center-accounts.pdf
```

Select `MN` or `US`, a consolidated month, an inclusive center range, and a
center level from 1 to 5. The CSV groups centers by the chosen code prefix and
keeps debit and credit separate by month, Table 12 rubric, and account. Prefix
grouping is a native interpretation of the level selector; legacy grouping,
signs, and subtotal rules remain unverified.

Emit the SQL menu's single-month cost-element report:

```sh
contable ctcost13 journal.csv accounts.csv 2025-03 90000 99999 both S \
  > ctcost13.csv
typst compile --root / --input data=/path/to/ctcost13.csv \
  reports/ctcost13.typ ctcost13.pdf
```

The command selects voucher-date rows for one `YYYY-MM` and an inclusive range
interpreted as destination center accounts (`DCUENTA`). It pairs each center
account with the source cost account (`DCTAORI`) and keeps MN and US debit,
credit, and net amounts separate. `2`, `3`, or `both` groups center accounts
by prefix. `S` starts a page for each center account; `N` keeps them together.
Replace the example range endpoints with account codes from `accounts.csv`.
The range target, voucher-date field, prefix grouping, net formula, opening
balances, consolidation, and exact printed layout remain unverified, so the
workpaper marks parity partial.

Emit the period cost-element workpaper:

```sh
contable ctcost14 journal.csv accounts.csv centers.csv \
  2025-01 2025-03 MN 60000 69999 both N S > ctcost14.csv
typst compile --root / --input data=/path/to/ctcost14.csv \
  reports/ctcost14.typ ctcost14.pdf
```

The period endpoints are inclusive. The workpaper selects the chosen currency
and chart accounts marked `requires_cost_center`, then groups their journal
movement by account and cost center. `2`, `3`, or `both` groups account codes
by prefix. `N` leaves class-6 consolidation off; `S` is rejected because the
legacy consolidation formula is not recovered. The period filter uses the
journal `date` field as a native choice. Debit and credit show movement across
the selected range. Net movement is not an opening or carried balance. The
manual does not establish the account-range target, date basis, balance rule,
prefix grouping, or exact printed layout, so both CSV and PDF mark the result
partial.

Report movements and balances for cost-center accounts:

```sh
contable elementos-costo journal.csv accounts.csv centers.csv MN 60000 69999 S \
  > elementos-costo.csv
typst compile --root / \
  --input data=/path/to/elementos-costo.csv \
  --input currency=MN --input account-start=60000 --input account-end=69999 \
  --input page-break=S reports/elementos-costo.typ elementos-costo.pdf
```

The workpaper reads all journal rows in the supplied CSV, selects accounts
marked `requires_cost_center`, and reports movement and debit/credit balance by
account and center. It orders accounts by configured debit destination, credit
destination, and account code; `S` starts each account on a new page. The manual
specifies a currency, account range, and optional page break but no period
filter. The exact legacy ordering and balance presentation remain unverified.

Maintain the optional transfer table described in section 4.5:

```csv
cost_center,debit_account,credit_account,factor,legacy_tt_cosdis
```

```sh
contable export cp1252 CTRUTR.DBF > CTRUTR.csv
contable transferencias importar CTRUTR.csv > transfers.csv
contable transferencias agregar transfers.csv centers.csv accounts.csv 010 901101 791101 100 > transfers-new.csv
contable transferencias listar transfers-new.csv centers.csv accounts.csv
contable transferencias modificar transfers-new.csv centers.csv accounts.csv 1 010 901101 791101 50 > transfers-updated.csv
contable transferencias eliminar transfers-updated.csv 1 > transfers-deleted.csv
```

`importar` reads the CSV produced by `export` and maps `TT_CENCOS`,
`TT_CTACAR`, `TT_CTAABO`, `TT_FACTOR`, and `TT_COSDIS`. It skips rows whose
`_deleted` value is `true`. Older transfer tables without `TT_COSDIS` import an
empty `legacy_tt_cosdis` value. Other exported DBF fields are not part of this
working table. Existing four-column working CSVs remain readable. The table
writer keeps the four-column format while all distribution-center values are
blank and includes `legacy_tt_cosdis` when a value is present. `listar` always
displays the field, and `modificar` keeps it when the optional final `TT_COSDIS`
argument is omitted. `agregar` accepts that argument to set a distribution
center; `modificar` accepts it to replace the value. Pass `-` to clear the
field. A nonblank value must reference an existing center.

Each row must reference an existing center, a posting account in element 9, and
a posting account beginning with 79. The factor is an integer percentage from 0
to 100; 100 represents the full amount. The manual does not specify a required
sum across rows, so the table does not enforce one. `listar` adds a one-based
`row` column; use that row number for modify and delete. All commands write new
CSV output and leave their input unchanged. An empty table is valid. Pass the
table to `consolidacion ejecutar --transfers` to generate transfer postings.
The manual says these use element-6 source accounts with a center and exclude
subjournals in series 9X. The current implementation applies the factor to each
matching source line and writes an element-9 and account-79 pair. It scales MN,
US, and each populated `te_amount` independently; blank `te_amount` cells stay
blank. Aggregation, rounding parity, line order, and generated fields remain
unverified.

The legacy `TT_COSDIS` field is shown as “C.Costo a Distribuir” when Table 93
enables `PUDISCOS`. Manual §12.15 describes a 50% allocation that changes cost
center 900 to 200 after consolidation. The generated element-9 and account-79
details use the configured distribution center only when `PUDISCOS=S` and
`legacy_tt_cosdis` is nonblank. The manual does not show the resulting voucher
or specify grouping, rounding, line order, or other generated fields, so
transfer parity remains partial.

Apply transfer-account entries from a CTUTIL50 equivalence plan:

```sh
contable transferencias aplicar-equivalencias transfers.csv \
  parameter-updates.csv pcge-equivalences.csv prior-accounts.csv \
  current-accounts.csv > transfers-pcge.csv
```

Use the one-based data-row number from `listar` as `record_key` and
`debit_account` or `credit_account` as `parameter_field` for the `transfers`
group. The command checks the current source value and validated CTUTIL22 map.
It requires target debit accounts to remain in element 9 and target credit
accounts to begin with 79. It skips other groups and leaves the input unchanged.
This updates the normalized transfer CSV; legacy Table 29 selection parity
remains unverified.

The SQL menu's CTTRAN01 path accepts the same CSV workflow under its legacy
name:

```sh
contable cttran01 importar CTRUTR.csv > transfers.csv
contable cttran01 listar transfers.csv centers.csv accounts.csv
```

It also accepts `agregar`, `modificar`, `eliminar`, and
`aplicar-equivalencias` with the arguments shown above. SQL persistence and
interactive form parity remain unported.

Fixed destinations configured on each account are applied by
`consolidacion ejecutar` below.

Look up accounts by code or name. Omit the search term to list all accounts:

```sh
contable ctplan05 accounts.csv caja
```

```sh
contable journal-check journal.csv accounts.csv
contable journal-check journal.csv accounts.csv centers.csv annexes.csv document-types.csv
contable journal-check journal.csv accounts.csv - - - areas.csv
contable journal-totals journal.csv accounts.csv
```

Pass `centers.csv` when the journal contains center codes. Pass `-` in its
position to provide annex or document type catalogs without a center catalog.
Both commands validate configured annex and supplied document reference
fields. A nonblank annex code must exist under the account's configured annex
type. A document type must exist in Table 06 or 15 according to the account's
bank-reconciliation setting. Account settings make document references and due
dates mandatory when enabled; when optional values are supplied, references
must be complete and catalog-valid, and dates must be valid. `areas.csv` is the
fourth optional catalog after centers, annexes, and document types. Existing
rows must include an area when the account has `requires_area=true`; when the
catalog is supplied, every nonblank area must exist in Table 26. New voucher
entries also reject a nonblank area for an account that is not configured for
areas.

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

Start the monthly state file with columns `month,status` and no rows:

```csv
month,status
```

`P` marks a month as previewed and still open. `D` marks the latest definitive
close. That month and all earlier months are closed. Commands read state files
with the legacy two-column layout or either audited layout. The `previo`,
`definitivo`, and `reabrir` commands write an updated period file with columns
`month,status,date,time,user,type,snapshot_sha256` to standard output. Keep the
input file unchanged until the new file is ready. Consolidation stores a
SHA-256 fingerprint of the checked states, journal, chart, rates, and optional
cost-center, annex, and document-type catalogs. Reopening leaves the
fingerprint blank. Dates and times are UTC. The user comes from `USER` or
`USERNAME`, falling back to `unknown`.

Register one balanced voucher and its pending status in an open month:

```sh
contable comprobantes registrar periods.csv states.csv journal.csv voucher.csv \
  accounts.csv journal-new.csv states-new.csv subjournals.csv \
  - annexes.csv document-types.csv areas.csv
```

Register a voucher with automatic numbering:

```sh
contable comprobantes registrar-auto periods.csv states.csv journal.csv \
  voucher-template.csv accounts.csv numbering.csv journal-new.csv \
  states-new.csv numbering-new.csv subjournals.csv - - - areas.csv
```

The same voucher-entry commands are available under the legacy CTMOVI01 and
CTMOVI03 names. Use the same arguments as `comprobantes` for `agregar`,
`agregar-auto`, `consultar`, `eliminar`, `finalizar`, `modificar`, `registrar`,
`registrar-auto`, and `reabrir`. CTMOVI01 maps its whole-voucher conversion to
`comprobantes convertir`; CTMOVI03 maps per-detail conversion to
`comprobantes convertir-detalle`:

```sh
contable ctmovi01 registrar periods.csv states.csv journal.csv voucher.csv \
  accounts.csv journal-new.csv states-new.csv subjournals.csv \
  - annexes.csv document-types.csv areas.csv
contable ctmovi01 registrar-auto periods.csv states.csv journal.csv \
  voucher-template.csv accounts.csv numbering.csv journal-new.csv \
  states-new.csv numbering-new.csv subjournals.csv - - - areas.csv
contable ctmovi03 registrar periods.csv states.csv journal.csv voucher.csv \
  accounts.csv journal-new.csv states-new.csv subjournals.csv
```

CTMOVI01, CTMOVI03, and `comprobantes` share the same CSV schemas, validations,
and voucher-state updates. Use `comprobantes` for generic journal commands
such as totals or batch import.

The SQL menu names CTMOVI47 as a voucher import from Excel. Use its CSV route
for the same portable batch-import workflow:

```sh
contable ctmovi47 carga-csv plantilla > voucher-import.csv
contable ctmovi47 carga-csv validar periods.csv states.csv journal.csv \
  voucher-import.csv accounts.csv subjournals.csv keep - rates.csv \
  centers.csv annexes.csv document-types.csv areas.csv general-tables.csv
contable ctmovi47 carga-csv importar periods.csv states.csv journal.csv \
  voucher-import.csv accounts.csv subjournals.csv auto numbering.csv rates.csv \
  journal-new.csv states-new.csv numbering-new.csv centers.csv annexes.csv \
  document-types.csv areas.csv general-tables.csv
```

`ctmovi47` uses the shared native voucher CSV contract for template generation,
validation, and import. It does not read an Excel workbook. The recovered
CTMOVI47 workbook schema and its column mapping are unavailable, so this route
does not claim workbook-format parity. The `importar` command writes new
journal, state, and numbering files. Add `--exercise-year YYYY` to constrain
vouchers to one accounting year.

The SQL menu's `CTMOVI94` entry uses the same native CSV batch loader for
cheque vouchers:

```sh
contable ctmovi94 carga-csv plantilla > cheque-voucher-import.csv
contable ctmovi94 carga-csv validar periods.csv states.csv journal.csv \
  cheque-voucher-import.csv accounts.csv subjournals.csv keep - rates.csv \
  centers.csv annexes.csv document-types.csv areas.csv general-tables.csv
contable ctmovi94 carga-csv importar periods.csv states.csv journal.csv \
  cheque-voucher-import.csv accounts.csv subjournals.csv auto numbering.csv \
  journal-new.csv states-new.csv numbering-new.csv centers.csv annexes.csv \
  document-types.csv areas.csv general-tables.csv
```

The recovered form provides format export, validation, import, and a
“Respetar numeración de comprobantes” option. `keep` preserves imported
numbers; `auto` uses the native numbering file. The direct CLI test checks all
40 template headers, validation, both numbering modes, imported journal/state
rows, generated numbering, and source preservation. The workbook columns and
cheque-specific validation were not recovered, so this route uses the generic
voucher CSV contract and does not claim Excel-format parity.

The voucher CSV usually has the same columns, in the same order, as the
journal. It must contain one voucher. It may contain rows in multiple
currencies; each currency group must balance independently.

To store the voucher header description, add a `voucher_description` column.
Repeat the same value on every detail row; it may contain at most 40
characters. Registration removes this column from the journal details and stores
its value in the state's `description` column, adding that state column when
needed. Conversion commands add `voucher_conversion`
(`S` or `N`) to their output; registration stores it in the state's
`conversion` column, adding that state column when needed. The whole-voucher
`convertir` command also writes `voucher_conversion_type`,
`voucher_exchange_rate`, `voucher_exchange_date`, and
`voucher_rate_selection`. Registration stores these as `conversion_type`,
`exchange_rate`, `exchange_date`, and `rate_selection` state columns. Existing
state rows receive blank values in new metadata columns. If no conversion
metadata is supplied, registration writes `N` when the state schema has that
column. Other extra state fields remain blank.
Whole-voucher conversion adds `voucher_source_currency` (`MN` or `US`) to its
output. Per-line conversion records a source when all detail rows have the same
source; mixed manually entered currencies leave it blank. Registration stores
the value in the state's `source_currency` column. A manually prepared
bimonetary voucher can set `voucher_source_currency` to `MN` or `US`, repeated
on each row. Per-line conversion also stores `conversion_type`, `rate_date`,
`rate_selection`, and `exchange_rate` on the journal detail rows. The voucher
report exports them as `line_conversion_type`, `line_rate_date`,
`line_rate_selection`, and `line_exchange_rate`, and prints saved values in a
separate conversion table.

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
duplicate voucher keys and dates in closed months. It sets `conversion` to `N`
when that state column exists; other extra state columns remain blank. Output
paths must be distinct from each other and from every input path.

Replace the legacy Excel voucher loader with the CSV template and batch import:

```sh
contable ctmovi49 carga-csv plantilla > voucher-import.csv
contable tablas-generales emitir CTG.csv > general-tables.csv
contable ctmovi49 carga-csv validar periods.csv states.csv journal.csv \
  voucher-import.csv accounts.csv subjournals.csv keep - rates.csv \
  centers.csv annexes.csv document-types.csv areas.csv general-tables.csv \
  bank-accounts.csv bank-subjournals.csv --exercise-year 2025
contable ctmovi49 carga-csv importar periods.csv states.csv journal.csv \
  voucher-import.csv accounts.csv subjournals.csv auto numbering.csv rates.csv \
  journal-new.csv states-new.csv numbering-new.csv centers.csv annexes.csv \
  document-types.csv areas.csv general-tables.csv bank-accounts.csv \
  bank-subjournals.csv --exercise-year 2025
```

The recovered `frmCTMOVI49` form uses CTMOVI35-prefixed validation messages.
The menu-level `ctmovi49` CSV route and the `ctmovi35` compatibility route both
reject dates outside the selected accounting exercise
(`decompiled.vb:926635, 926724`) and require `--exercise-year YYYY`.
The generic `comprobantes carga-csv` command accepts the same option when a
single exercise is intended, but may still import across years. The CSV command
does not read the company session's selected exercise, so the year must be
supplied explicitly to match the selected legacy exercise.

The exported header follows the manual's columns B–AK and includes fields in
the recovered CTMOVI35 template: `conversion_rate_selection`,
`cash_register_machine_number`, `igv_without_credit`, and `igv_rate`. The
recovered fields are from `frmCTMOVI49` (`decompiled.vb:926741–926745,
926760–926792`).
Pass both `bank-accounts.csv` and `bank-subjournals.csv` to reproduce recovered
CTMOVI35 error 118: when the voucher's subjournal is in Table 42 and a detail
account is configured as a bank ledger account, its primary document type
must be `NA` or `ND` (`decompiled.vb:924136–924140, 926744, 929404–929420`).
The importer still validates that type against Table 15. Omit both paths when
these catalogs are not available; the bank-specific `NA`/`ND` check then cannot
run. Exact parity against populated legacy data remains unverified.
Repeat the voucher header values on each detail row. Keep each voucher's rows
contiguous; `subjournal,voucher` identifies a voucher, and `voucher` acts as a
control key when numbering is `auto`. With `keep`, voucher numbers must have
six uppercase alphanumeric characters and begin with the voucher date's month.
Dates accept `DD/MM/YYYY` or `YYYY-MM-DD`.
`conversion_flag=N` imports the supplied `mn_amount` and `us_amount` values.
With `S`, `original_amount`, `currency`, and `conversion_kind` drive M/V/C/F
conversion. F uses the extra `conversion_rate_selection` field because the
legacy sheet documents a rate date but does not identify the buy/sell side.
For C, `custom_rate` must not exceed `9999.999999`, matching CTMOVI35's
recovered validation limit. The same cap applies to direct voucher conversion,
the standalone custom-rate resolver, and pension-enabled honorarios conversion.
The importer also rejects a document type and number pair already used by a
different voucher; repeating the pair on multiple lines of the same voucher is
allowed. It requires an `annex` or `reference_annex` value when the account has
the corresponding annex type configured, matching recovered CTMOVI35 errors 41
and 60 (`decompiled.vb:926667, 926686`). This check is specific to new
CTMOVI35 imports; existing journal rows with blank annexes remain readable by
`journal-check`.
Detail `memo` values are limited to 30 characters, matching recovered CTMOVI35
error 59 (`decompiled.vb:926685`).
Primary and secondary document numbers are limited to 20 characters, matching
recovered CTMOVI35 errors 51, 68, and 103 (`decompiled.vb:926677,
926694, 926729`).
The importer also enforces the recovered field widths for annex codes,
cost-center codes, document types, area codes, payment methods, and tax-rate
codes. Table 28 tax-rate codes allow up to 5 characters; Table 29 codes allow
up to 2 (`decompiled.vb:926669, 926672, 926675, 926684, 926688, 926690,
926692, 926707–926708`).

`validar` processes every voucher in memory and prints the proposed numbering.
`importar` repeats validation and writes new journal and state files only after
the complete batch passes; auto numbering also writes a new numbering file.
Output paths must not exist and must differ from every input. The native path
validates periods, subjournals, accounts, supported annex/document references,
cost centers, and per-currency balance. The final `GENERAL_TABLES.csv` input is
required and must contain Table 03. It validates voucher currency against that
table and nonblank `payment_method` against Table S1. Tax-rate fields are
accepted only for accounts configured as Tasa 1 or Tasa 2. A nonblank
`tax_rate_type` must appear in Table 28 for Tasa 1 or Table 29 for Tasa 2. The
numeric rate is checked against the documented range but is not compared with
the table description. Append `areas.csv` when a detail has an area; its code
is checked against Table 26 and the account's area setting. Pass `-` for the
area catalog when it is not needed. The secondary-document fields require a
primary document type of `NA` or `ND`; cash-register fields require document
type `TK` and `machine_reference_type=MQ`. That machine reference also
requires `cash_register_machine_number`, `cash_register_number` (the machine
serial, at most 15 characters), and `operation_date`; the machine number
accepts alphanumeric characters. `igv_without_credit` is an optional amount
from 0 through 99999999999.99. If `igv_rate` is supplied, it must be 10, 10.5,
or 18. These fields preserve the recovered CTMOVI35 detail values; their later
accounting use remains unverified.
The native ledger currently supports only MN and US even if Table 03 defines
additional currencies. Legacy import ordering and exact legacy validation
parity remain open.

Import external voucher DBF files with CTMOVI32:

```sh
contable ctmovi32 validar-dbf 2024 cp1252 /data/CC000224.DBF /data/CD000224.DBF periods.csv states.csv \
  journal.csv accounts.csv subjournals.csv rates.csv centers.csv annexes.csv \
  document-types.csv areas.csv general-tables.csv buy
contable ctmovi32 importar-dbf 2024 cp1252 /data/CC000224.DBF /data/CD000224.DBF periods.csv states.csv \
  journal.csv accounts.csv subjournals.csv rates.csv journal-new.csv \
  states-new.csv centers.csv annexes.csv document-types.csv areas.csv \
  general-tables.csv buy
```

Use `cp1252` or `cp850` for the DBF character encoding. The importer skips
records marked deleted, then sends the remaining CC/CD rows through the same
validation and voucher import path as normalized CSV. The `validar` and
`importar` commands still accept normalized CSV when that is the available
input.

The normalized CC CSV uses the external-interface header fields `CSUBDIA`,
`CCOMPRO`, `CFECCOM`, `CCODMON`, `CSITUA`, `CTIPCAM`, `CGLOSA`, `CTOTAL`,
`CTIPO`, `CFLAG`, `CFECCAM`, `CORIG`, `CFORM`, `CTIPCOM`, and `CEXTOR`. The CD
CSV uses `DSUBDIA`, `DCOMPRO`, `DSECUE`, `DFECCOM`, `DCUENTA`, `DCODANE`,
`DCENCOS`, `DCODMON`, `DDH`, `DIMPORT`, `DTIPDOC`, `DNUMDOC`, `DFECDOC`,
`DFECVEN`, `DAREA`, `DFLAG`, and `DXGLOSA`. CC has one row per voucher and CD
has one row per detail. The command joins `CSUBDIA`/`CCOMPRO` to
`DSUBDIA`/`DCOMPRO`, orders details by `DSECUE`, and converts legacy `AAMMDD`
dates to ISO dates using the supplied four-digit exercise. Each nonempty date
must match that exercise. It validates the complete import through the voucher
batch path before writing new journal and state CSVs. Source `CSITUA=P` remains
pending. For `CSITUA=F`, the importer applies Contable's normal finalization
checks to the imported voucher, then computes a new native finalized hash.

The importer preserves raw `CORIG`, `CFORM`, `CTIPCOM`, and non-extorned
`CEXTOR` values in the journal columns `legacy_corig`, `legacy_cform`,
`legacy_ctipcom`, and `legacy_cextor`. It also preserves optional detail field
`DCTAORI` as `legacy_dctaori` for the CTCOST12 origin/destination report.
Contable does not apply behavior to the voucher metadata fields. Extorned
vouchers remain unsupported. `buy` or `sell` selects the rate side for every
converted `CTIPO=F` voucher in the batch; split a batch when its vouchers need
different sides. Other `CTIPO` values use the shared M/V/C conversion rules.
`CTOTAL` must be numeric, but the importer does not compare it with detail
totals. Exact legacy import behavior and parity with populated CC/CD files
remain open.

Import the SQL distribution's voucher interface with CTMOVI40 from normalized
CSV exports of the SQL temporary tables. Generate the input headers and a
starter century map with:

```sh
contable ctmovi40 plantilla cc > CC.csv
contable ctmovi40 plantilla cd > CD.csv
contable ctmovi40 plantilla year-map 2016 > year-map.csv
```

The year-map template maps the exercise's two-digit suffix to that four-digit
year. Add mappings for other years when the source contains dates from them.
Populate the CC and CD templates from the corresponding SQL interface tables,
then preview, validate, or import them. The CD template includes optional
columns described below; exports may contain any subset. The importer accepts
the original 41-column CD layout.

```sh
contable ctmovi40 previsualizar 2016 CC000116.csv CD000116.csv year-map.csv \
  --subjournal 01 > vouchers-preview.csv
typst compile --root . --input data=vouchers-preview.csv \
  reports/ctmovi40.typ vouchers-preview.pdf
contable ctmovi40 validar 2016 CC000116.csv CD000116.csv year-map.csv \
  periods.csv states.csv journal.csv accounts.csv subjournals.csv centers.csv \
  annexes.csv document-types.csv areas.csv general-tables.csv --subjournal 01
contable ctmovi40 importar 2016 CC000116.csv CD000116.csv year-map.csv \
  periods.csv states.csv journal.csv accounts.csv subjournals.csv journal-new.csv \
  states-new.csv centers.csv annexes.csv document-types.csv areas.csv general-tables.csv \
  --subjournal 01
contable ctmovi40 validar 2016 CC000116.csv CD000116.csv year-map.csv \
  periods.csv states.csv journal.csv accounts.csv subjournals.csv centers.csv \
  annexes.csv document-types.csv areas.csv general-tables.csv \
  --anexos CAN0001.csv annex-types.csv
contable ctmovi40 importar 2016 CC000116.csv CD000116.csv year-map.csv \
  periods.csv states.csv journal.csv accounts.csv subjournals.csv journal-new.csv \
  states-new.csv centers.csv annexes.csv document-types.csv areas.csv \
  general-tables.csv --anexos CAN0001.csv annex-types.csv annexes-new.csv
```

`previsualizar` emits the normalized import rows as CSV before catalog and
period validation. It accepts the same optional subjournal filter and makes no
dataset changes. `reports/ctmovi40.typ` formats the preview as a landscape
voucher report and labels parity as partial. For finalized vouchers, the
preview compares source `CTOTAL` with the sum of debit `DIMPORT` amounts.
Recovered `RSLIB06.fCalculaDH3` sums `DIMPORT` where `DDH='D'`, and
`fGrabaTotal` stores the rounded debit total in `CTOTAL` at finalization
(decompiled source lines 235132–235141 and 235493–235507). Pending voucher
totals are not compared because the manual and recovered code do not establish
them before finalization. Use `validar` for the shared voucher checks. The
legacy screen and exact print layout remain unverified.

The CC export columns are `CSUBDIA,CCOMPRO,CFECCOM,CCODMON,CSITUA,CTIPCAM,
CGLOSA,CTOTAL,CTIPO,CFLAG,CFECCAM,CORIG,CFORM,CTIPCOM,CEXTOR`. The required CD
export columns are `DSUBDIA,DCOMPRO,DSECUE,DFECCOM,DCUENTA,DCODANE,DCENCOS,DCODMON,
DDH,DIMPORT,DTIPDOC,DNUMDOC,DFECDOC,DFECVEN,DAREA,DFLAG,DXGLOSA,DUSIMPOR,
DMNIMPOR,DCODARC,DCODANE2,DTIPCAM,DMONCOM,DCOLCOM,DBASCOM,DINACOM,DIGVCOM,
DTPCONV,DFLGCOM,DANECOM,DTIPACO,DMEDPAG,DTIDREF,DNDOREF,DFECREF,DBIMREF,
DIGVREF,DTIPDOR,DNUMDOR,DFECDO2,DMAQREF`. `DTEIMPOR`, `DFECCOM2`,
`DFECDOC2`, and `DFECVEN2` are optional. Column order may vary; the importer
requires the listed columns and accepts any subset of the four optional fields.
CD files therefore contain 41 through 45 columns. `DTEIMPOR` carries into
journal `te_amount`, and `DFECCOM2` is normalized into journal `dfeccom2` for
document-balance cutoff selection. `DFECDOC2` and `DFECVEN2` are preserved as
raw `legacy_dfecdoc2` and `legacy_dfecven2` journal metadata. Recovered
`RSLIB07.CreaCTDOCU` maps them to CTANAC `A1FECDOC` and `A1FECVEN`, using
`DFECDOC2` when `DFECVEN2` is blank. CTMOVI40 does not yet apply that CTANAC
mapping; SQL date serialization and populated-result parity remain open. The
`--te-currency CODE` option carries a known Table 03 code into journal
`te_currency` when `DTEIMPOR` is present. Validation and import require the
code in Table 03 and reject `MN` and `US`. CTMOVI40 does not discover the code
from `PUTERM`; supply it explicitly when the configured value is known. The
importer joins the voucher key, sorts `DSECUE`, requires contiguous detail
sequences, and checks that detail dates and conversion flags agree with the
header. SQL character dates use `DDMMYY`;
`year-map.csv` must have `year_suffix,year` rows so a century is never guessed.
For example, suffix `16` maps to `2016`. The selected exercise must match every
header voucher date. Use `--subjournal CODE` to select one exact `CSUBDIA`
value, as in the legacy form. The importer skips detail rows from other
subjournals and still rejects an unmatched detail within the selected
subjournal. Without the option, it processes every subjournal in the exports.
An unmatched selected code returns an error. Export SQL `NULL` values as `\N`
so they remain distinct from literal values.

The importer preserves `DUSIMPOR` and `DMNIMPOR` as stored, routes rows through
the shared voucher checks, and finalizes source `CSITUA=F` vouchers with a new
native hash. It preserves `CORIG`, `CFORM`, `CTIPCOM`, `CEXTOR`, `CTIPO`,
`CTIPCAM`, `CFLAG`, `CFECCAM`, and `CTOTAL` in `legacy_*` fields. `CEXTOR` is
accepted only when blank or `N`. The import does not recalculate converted
amounts. For `CSITUA=F`, it checks `CTOTAL` against debit `DIMPORT` totals;
pending voucher totals remain unchanged without a line comparison. The optional `--anexos` input
accepts the 22-column CAN export and an annex-type catalog with `code,name`
columns. CAN columns are `AVANEXO,ACODANE,ADESANE,AREFANE,ARUC,ACODMON,AESTADO,
ATIPTRA,APATERNO,AMATERNO,ANOMBRE,AFORMSUS,ATELEFO,APROVIN,ADEPART,APAIS,
AEMAIL,AHOST,ADOCIDE,ANUMIDE,AVRETE,APORRE`. Column-name case and surrounding
whitespace do not matter. It requires the current `ANNEXES` CSV. The importer
maps the seven base annex fields and mapped person/contact profile fields. It
preserves other CAN fields in `legacy_*` columns and maps SQL `NULL` (`\N`)
values to empty CSV fields. It preserves existing annex rows and appends source
`(type,code)` keys that are absent. It keeps current columns
first and adds source-only columns to the end. Validation uses the merged
catalog in memory; importing writes the new annex CSV with journal and state
outputs. The manual does not define duplicate-key update behavior, so existing
rows remain unchanged. The supplied CAN table is empty, so this choice has no
populated legacy comparison. The importer preserves all 15 CD columns that do
not map to native fields in `legacy_*` metadata without assigning them
accounting behavior. The line's `DCODMON` is retained in `legacy_dcodmon`
because the native journal stores monetary amounts by currency instead of
carrying a line-currency code. Populated SQL result parity and conversion
behavior remain open. This is partial coverage.

Replace the SQL FAQ's Excel cash-purchase sheet with a UTF-8 CSV using CTMOVI54:

```sh
contable ctmovi54 plantilla > cash-purchases.csv
contable ctmovi54 validar cash-purchases.csv periods.csv states.csv journal.csv \
  accounts.csv subjournals.csv keep - rates.csv centers.csv annexes.csv \
  document-types.csv areas.csv general-tables.csv -
contable ctmovi54 importar cash-purchases.csv periods.csv states.csv journal.csv \
  accounts.csv subjournals.csv keep - rates.csv journal-new.csv states-new.csv \
  - centers.csv annexes.csv document-types.csv areas.csv general-tables.csv -
```

The template has the 42 worksheet data columns B–AQ; the worksheet's column A
contains descriptions and is not data. Repeat the first nine voucher-header
values on every detail row, and keep each voucher's rows contiguous. `keep`
retains the entered voucher number and checks it against existing keys. `auto`
uses the entered number only as a grouping control and generates the saved
number; give the commands a numbering CSV input or `-`, and give `importar` a
new numbering output path.

When CTMOVI54 rejects source rows, `validar` and `importar` write a CSV with
`source_row`, `subjournal`, `voucher`, `status`, and `errors` for every rejected
row. The report combines purchase-register checks with CTMOVI54 source-field
errors that can be evaluated independently for each row. Shared
catalog and voucher checks run after all source rows map successfully.

Dates use `DD/MM/YYYY`. The account, subjournal, period, currency, cost-center,
annex, document, area, and general-table fields pass through the shared voucher
validator. For rows included in the purchase register, the supplier code must
exist as a type-P annex. Rows marked `S` in `Excluir del Registro de Compras`
must leave the supplier code blank. Column `Columna Registro Compras` accepts
1 or 2 and both source choices are retained in detail metadata. For converted
rows, the selected currency amount is the taxable amount plus the untaxed
amount. For F conversion, `Tipo Cambio para F` selects the rate per detail row:
`M` uses the buy rate and `V` uses the sell rate. The final `buy` or `sell`
argument is a fallback for rows with a blank field, and a populated field must
agree with it. Pass `-` when rows select different rates or all F rows provide
their own selection.
For nonconverted rows, the importer carries the MN and US taxable amounts and
adds the untaxed amount to the selected currency. The three source amount
columns remain in metadata. The FAQ does not describe the amount formulas or
conversion calculation. Its import summary reports valid, finalized, and
pending counts, but does not define the finalization rule. The CSV route leaves
vouchers pending. The exact SQL import result and legacy Excel output have not
been compared.

Transfer vouchers to another Contable dataset as two CSV files, one with the
selected journal details and one with their status and voucher metadata:

```sh
contable comprobantes transferir-csv mes states.csv journal.csv 2024-05 \
  journal-transfer.csv states-transfer.csv
contable comprobantes transferir-csv subdiario states.csv journal.csv \
  2024 01 000100 000150 journal-transfer.csv states-transfer.csv
```

The month selection uses `YYYY-MM`. The subjournal selection uses the voucher
date year and an inclusive lexical voucher-number range. The selected month or
year is applied to journal and status rows before grouping vouchers by
subjournal and voucher number. This keeps a reused number from a different
selected period out of the transfer. The source CSVs keep their existing
schemas and row order. Every selected voucher must have one matching status
row. Pending rows are copied as stored; finalized rows must pass the journal
hash and currency-balance checks. Both output paths must be new and distinct
from each other and the inputs. This CSV pair replaces the legacy
header/detail DBF transfer files; exact legacy selection/layout parity remains
open.

The SQL menu's recovered form metadata names this workflow CTMOVI37. Its month
mode uses the same selection as `comprobantes transferir-csv mes`, and its
subjournal mode uses the same inclusive voucher range as `comprobantes
transferir-csv subdiario`:

```sh
contable ctmovi37 transferir-csv mes states.csv journal.csv 2024-05 \
  journal-transfer.csv states-transfer.csv
contable ctmovi37 transferir-csv subdiario states.csv journal.csv \
  2024 01 000100 000150 journal-transfer.csv states-transfer.csv
```

The legacy CTMENUW module CTMOVI33 exposes the same month and subjournal
selections under its original command name. Manual §12.13.3 describes exporting
the selected vouchers as separate header and detail DBF files. This command
writes the portable journal and state CSV pair instead:

```sh
contable ctmovi33 transferir mes states.csv journal.csv 2024-05 \
  journal-transfer.csv states-transfer.csv
contable ctmovi33 transferir subdiario states.csv journal.csv \
  2024 01 000100 000150 journal-transfer.csv states-transfer.csv
```

The CSV output preserves the source schemas and order. Exact DBF field layout,
file naming, and legacy selection parity remain open.

To select and load vouchers in one command, provide the destination dataset and
new output paths:

```sh
contable ctmovi37 transferir-a mes source/states.csv source/journal.csv 2024-05 \
  destination/periods.csv destination/states.csv destination/journal.csv \
  destination/accounts.csv destination/subjournals.csv \
  destination/journal.next.csv destination/states.next.csv \
  destination/cost-centers.csv destination/annexes.csv \
  destination/document-types.csv destination/areas.csv
```

Use `-` for an optional destination catalog. The `subdiario` form accepts the
same source and destination files, with `YYYY SUBJOURNAL VOUCHER_START
VOUCHER_END` in place of the month. The command applies the existing transfer
selection, finalized-hash, balance, destination-catalog, and voucher-import
checks. It writes full new destination journal and state CSVs, leaving both
datasets' source files unchanged. Review the outputs, then use them as the
destination dataset's current journal and state files. Existing-file
replacement, destination-unit lookup, SQL persistence, and populated legacy
transfer parity remain unverified.

For the recovered CTUTIL07 account-conversion workflow, prepare the selected
month using the source chart's `PCTAEXT` fields:

```sh
contable ctutil07 preparar states.csv journal.csv source-accounts.csv \
  target-accounts.csv source-annexes.csv target-annexes.csv 2024-05 \
  journal-converted.csv states-converted.csv annexes-merged.csv
```

This command validates each selected finalized voucher against its source
hash, requires a nonblank `legacy_PCTAEXT` mapping on every active non-title
source account, checks each mapped code against the target chart, remaps active
detail accounts, and recalculates hashes for converted finalized vouchers. It
writes a transfer-ready journal/state pair and merges missing `(type, code)`
annexes into `annexes-merged.csv`, retaining current target rows. The source
and target annex files must have the same columns. The CSV summary includes a
final `record_type=annexes` row with added and already-present counts. Journal
and state rows are selected for the requested `YYYY-MM` before grouping, so a
company journal can contain later years that reuse the same subjournal and
voucher number. The output journal and state files contain only the selected
month.

Load the converted pair into the destination dataset:

```sh
contable ctutil07 cargar-transferencia periods-target.csv states-target.csv \
  journal-target.csv accounts.csv subjournals.csv journal-transfer.csv \
  states-transfer.csv journal-new.csv states-new.csv centers.csv \
  annexes-merged.csv document-types.csv areas.csv
```

The command removes existing destination journal details and state rows whose
`(subjournal, voucher)` keys match the transfer, then inserts the transferred
rows. It preserves unrelated destination rows and writes new output files. The
summary's `replaced_existing` field shows whether the destination already had
that voucher key. The target and transfer journal schemas and state schemas
must match exactly. Every transferred voucher needs one matching P/F state
row. The import validates the target period, subjournal, accounts, supported
references, supplied area codes against Table 26, and per-currency balance
before writing either output. Append `areas.csv` after document types when
transferred details contain areas. Finalized hashes are checked before import.
All output paths must be new and distinct
from every input. The recovered key replacement behavior is implemented, but
exact legacy data and output parity remain unverified.

## Maintain voucher document references

CTMOVI60 maintains references attached to voucher details. CTMOVI60C provides
the read-only view. Start with the CTDOCF field template:

```sh
contable ctmovi60 plantilla > referencia.csv
contable ctmovi60 listar CTDOCF.csv 01 000123 0001 > referencias-comprobante.csv
contable ctmovi60c consultar CTDOCF.csv 01 000123 0001 01 > referencia.csv
```

For `agregar`, leave `DF_CSECREF` blank in the one-row input CSV. Contable
assigns the next two-digit reference sequence for that voucher detail. For
`modificar`, fill `DF_CSECREF` with the existing sequence; the four key columns
select the row and the document fields are replaced. `eliminar` takes those
four key values directly. Each mutation writes CTDOCF to a new output path and
preserves unmodeled columns and unrelated rows.

```sh
contable ctmovi60 agregar PERIODS.csv STATES.csv JOURNAL.csv CTDOCF.csv \
  DOCUMENT_TYPES.csv referencia.csv CTDOCF-new.csv
contable ctmovi60 modificar PERIODS.csv STATES.csv JOURNAL.csv CTDOCF.csv \
  DOCUMENT_TYPES.csv referencia-editada.csv CTDOCF-edited.csv
contable ctmovi60 eliminar PERIODS.csv STATES.csv JOURNAL.csv CTDOCF.csv \
  01 000123 0001 01 CTDOCF-removed.csv
```

The document type must exist in Table 06 in `DOCUMENT_TYPES.csv`. Dates use ISO
`YYYY-MM-DD`. CTMOVI60 records MN base and tax, stores US base and tax as zero,
and accepts a machine-registration value only for document type `TK` (up to 20
characters). Base and tax are nonnegative, tax cannot exceed base, and the
legacy amount limits apply. Mutations require a matching journal detail, an
open month, and a pending voucher. Reopen a finalized voucher before editing
its references. CTDOCF remains outside the journal hash contract. The recovered
maintenance form and read-only grid are implemented; populated legacy output
comparison and exact grid layout parity remain open.

## Import mass purchases

Prepare the recovered purchase sheet and export the company catalogs:

```sh
contable ctmovi61 plantilla > compras.csv
contable tablas-generales emitir CTG.csv > general-tables.csv
contable import-accounts CTPLAN.csv > accounts.csv
contable ctmovi61 validar compras.csv > validacion-compras.csv
contable ctmovi61 preparar compras.csv general-tables.csv accounts.csv \
  > asientos-compras.csv
```

The recovered sheet has 36 columns and accepts up to 20,000 purchase rows per
block. The template includes the inaffected account, inaffected cost center,
and “Sin Derecho a Crédito Fiscal” fields. The reader also accepts the prior
35-column Contable template so existing CSV files remain usable.
`validar` checks the header, duplicate voucher keys, month-prefixed voucher
numbers, dates, identity types, currencies, nonnegative amounts, purchase
totals, detracción fields, conversion settings, IGV rate, and the no-credit
flag. It writes one row per source row with `source_row`, `subjournal`,
`voucher`, `status`, and `errors`. `preparar` also checks Table 53, Table 59,
Tables 02, 03, 05, 06, and 28 against the chart and general-table catalog. It
expands each purchase into payable, tax, detracción, cost, and expense lines in
the shared voucher-import format. A blank due or payment date defaults to the
voucher date. It preserves fixed-width Table 53 descriptions when reading
account and flag positions.

For the recovered 36-column input, a nonzero inaffected purchase requires the
row's inaffected account. The optional inaffected cost center is checked
against Table 05 and is used when that account requires a center. “Sin Derecho
a Crédito Fiscal” accepts blank or `S`; `S` is valid only when character 60 of
the matching Table 53 `SUB` description is `4`. That case adds IGV to the cost
or expense amount and does not emit a separate IGV detail. The recovered
handler validates this flag and follows the same posting branch
(`frmCTMOVI61.cs:2013–2017, 2734, 3559, 5552–5572, 5640–5656`). Exact
calculation, field ordering across product versions, and populated legacy
output parity remain unverified.

Register and finalize the batch into new journal and state files:

```sh
contable ctmovi61 registrar compras.csv periods.csv states.csv journal.csv \
  accounts.csv subjournals.csv rates.csv centers.csv annexes.csv \
  document-types.csv areas.csv general-tables.csv \
  journal-compras.csv states-compras.csv > import-compras.csv
```

`registrar` validates generated vouchers through the shared CSV importer,
checks existing journal keys and open periods, writes new journal and state
files, and finalizes each purchase with the native voucher checks and hash.
Pass `-` for unused optional catalogs. M and V conversion needs a rate CSV; C
conversion uses the row's custom rate. For converted vouchers, the shared
importer preserves each source `DIMPORT` value in the journal's
`original_amount` field while converted postings retain their currency-specific
amounts. The optional `--ctdocf` flag appends
modified-document references for types 07 and 08 to a new CTDOCF CSV. Pass the
existing CTDOCF CSV as its input, or `-` to create a fresh file. The output
preserves existing rows and adds each reference to the purchase's payable
detail with reference sequence `01`, date, and zero base and tax amounts. CTDOCF
maps document types `01` to `FT` and `03` to `BV`; it stores the series, a
hyphen, and the rightmost seven number characters padded with zeroes. The
CTDOCF output participates in the same new-file write as the journal and state
outputs.

```sh
contable ctmovi61 registrar compras.csv periods.csv states.csv journal.csv \
  accounts.csv subjournals.csv rates.csv centers.csv annexes.csv \
  document-types.csv areas.csv general-tables.csv \
  journal-compras.csv states-compras.csv \
  --ctdocf CTDOCF.csv ctdocf-compras.csv > import-compras.csv
```

`--general-tables-out` writes a new three-column catalog with the recovered
purchase defaults, and the current import uses the same catalog to resolve its
account mappings. It leaves the source catalog unchanged. CTMOVI61 adds
Table 53 `COM01` from the first MN `CTA` row and `COM02` from the first US
`CTA` row when those keys are absent. It adds `COM03` from the first Table 59
`CTA` row with a nonempty first eight-character account prefix. Use the output
catalog on later imports:

```sh
contable ctmovi61 registrar compras.csv periods.csv states.csv journal.csv \
  accounts.csv subjournals.csv rates.csv centers.csv annexes.csv \
  document-types.csv areas.csv general-tables.csv \
  journal-compras.csv states-compras.csv \
  --general-tables-out general-tables-compras.csv \
  --general-tables-audit-out purchase-default-audit.csv > import-compras.csv
```

`--general-tables-audit-out` writes `table,code,TDATE,THORA` rows for defaults
added by this import. It records the local `dd/MM/yyyy` date and preserves the
recovered six-character time slice from `dd/MM/yyyy hh:mm:ss tt`, which yields
`hh:mm:` with a trailing colon. Existing catalog rows do not receive audit
rows. The audit file joins the journal and state files in the same registrar
output batch.

Populated SQL results have not been compared, so conversion, posting, and
numbering parity remain partial.

## Prepare a mass-sales CSV

Prepare sales rows and validate the result:

```sh
contable ctmovi62 plantilla > ventas.csv
contable ctmovi62 validar ventas.csv > validacion-ventas.csv
contable tablas-generales emitir CTG.csv > general-tables.csv
contable import-accounts CTPLAN.csv > accounts.csv
contable ctmovi62 preparar ventas.csv general-tables.csv accounts.csv \
  --voided-sales-out ventas-anuladas.csv > asientos-ventas.csv
```

The CSV follows the 31 sales fields recovered from CTMOVI62. The preflight
accepts up to 10,000 invoice rows. It checks the header order, duplicate
subjournal/voucher pairs within the file, invoice and due dates, identity and
document fields, nonnegative amounts with at most two decimals, the component
total, conversion type and custom rate, and complete modified-document reference
fields. The output has one row per input row with `source_row`,
`subjournal`, `voucher`, `status`, and `errors`. Invalid batches still write
the full report and exit with a nonzero status.

`preparar` reads Table 56 and chart settings. Configured `VEN01`, `VEN02`, and
`VEN03` mappings take precedence. When a key is absent, it derives `VEN01`
and `VEN02` from the first `CTA` row with `MN` or `US` currency, and derives
`VEN03` from the first `VTA` row with a nonempty first eight description
characters. The recovered `VEN02` default is suppressed when Table 53 contains
that key. It fails when a required mapping cannot be resolved. Sales accounts
come from `VTA`, and tax accounts come from `IGV`,
`ISC`, `ICB`, and `OTR` rows.
It checks Table 02 subjournals, Table 03 currencies, Table 05 cost centers,
Table 06 document types, and Table 26 areas when those fields are used. It
generates receivable, taxable, export, exempt, inaffected, IGV, ISC, ICBPER, and
other-tax lines in the shared voucher-import format. M and V conversion uses
the dated rate catalog during registration; C uses the input rate. If a sale
uses the Table 56 `XANUL` identity, pass `--voided-sales-out`. The command
preserves the source row in that audit CSV and writes a zero-value receivable
detail so the voucher stays balanced.

Register and finalize the batch into new journal and state files:

```sh
contable ctmovi62 registrar ventas.csv periods.csv states.csv journal.csv \
  accounts.csv subjournals.csv rates.csv centers.csv annexes.csv \
  document-types.csv areas.csv general-tables.csv \
  journal-ventas.csv states-ventas.csv \
  --general-tables-out general-tables-ventas.csv \
  --voided-sales-out ventas-anuladas.csv > import-ventas.csv
```

`registrar` checks generated vouchers through the shared importer, including
existing journal keys, open periods, catalogs, currency balances, and final
voucher hashes. Pass `-` for unused optional catalogs. Use `--ctdocf` to append
modified-document references for SUNAT types 07 and 08. The option takes an
existing CTDOCF CSV or `-`, followed by a new output path. Its field mapping is
the same as the purchase import above.

```sh
contable ctmovi62 registrar ventas.csv periods.csv states.csv journal.csv \
  accounts.csv subjournals.csv rates.csv centers.csv annexes.csv \
  document-types.csv areas.csv general-tables.csv \
  journal-ventas.csv states-ventas.csv \
  --ctdocf CTDOCF.csv ctdocf-ventas.csv > import-ventas.csv
```

`--general-tables-out` writes a new three-column general-table catalog with
the recovered sales defaults appended. It preserves the source catalog and
does not add duplicate keys. The option is required when the command creates
one or more defaults, so the new settings are not lost after the import.
CTMOVI62 creates `VEN01` from the first MN `CTA`
row when Table 56 has no `VEN01`; it creates `VEN02` from the first US `CTA`
row only when neither Table 53 nor Table 56 has `VEN02`; and it creates
`VEN03` from the first nonempty eight-character account prefix in a Table 56
`VTA` row when `VEN03` is absent. Use the output catalog on later imports:

```sh
contable ctmovi62 registrar ventas.csv periods.csv states.csv journal.csv \
  accounts.csv subjournals.csv rates.csv centers.csv annexes.csv \
  document-types.csv areas.csv general-tables.csv \
  journal-ventas.csv states-ventas.csv \
  --general-tables-out general-tables-ventas.csv \
  --general-tables-audit-out sales-default-audit.csv > import-ventas.csv
```

`--general-tables-audit-out` writes `table,code,TDATE,THORA` rows for defaults
added by this import. It records the local `dd/MM/yyyy` date and preserves the
recovered six-character time slice from `dd/MM/yyyy hh:mm:ss tt`, which yields
`hh:mm:` with a trailing colon. Existing catalog rows do not receive audit
rows. The audit file joins the journal and state files in the same registrar
output batch.

`--voided-sales-out` is required when a batch contains an identity number that
matches the first eight characters in Table 56 `XANUL`. Its CSV has the 31
sales columns plus `source_row`, `record_status`, `legacy_status`,
`legacy_receivable_side`, `resolved_receivable_account`,
`legacy_conversion_type`, `legacy_conversion_flag`, `legacy_debit_total`, and
`legacy_credit_total`. The sidecar records the recovered legacy header values:
status `F`, conversion type `M`, conversion flag `N`, and debit/credit totals
`1000.00`. It also records the receivable account and side for the one-sided
legacy detail. The source sale total remains in that audit row. The canonical
journal detail uses M conversion, retains the source currency, and has amount
zero, so the imported voucher does not change ledger balances. This preserves
the legacy header and detail facts without posting the legacy one-sided amount.
Other zero-total sales rows remain invalid. Populated SQL results have not been
compared, so posting, conversion, and reference parity remain partial.

## Consolidate vouchers from common companies

Create a company manifest with paths relative to the manifest file:

```csv
company,states,journal
alpha,alpha/states.csv,alpha/journal.csv
beta,beta/states.csv,beta/journal.csv
```

Create a voucher map that assigns each source voucher its target key:

```csv
company,source_subjournal,source_voucher,target_subjournal,target_voucher
alpha,01,000123,01,000201
beta,01,000123,01,000202
```

Consolidate one voucher month into new CSV files:

```sh
contable ctinte03 consolidar 2024-05 companies.csv voucher-map.csv \
  journal-consolidated.csv states-consolidated.csv applied-map.csv
```

The command requires at least two companies with matching journal and state
schemas. It selects vouchers by date, copies their journal details and status,
and applies the target keys from the map. Every selected source voucher needs
one map row. Selected target keys must be unique. Finalized source hashes are
checked and recalculated after the key changes. The applied map lists the
source and target keys that were emitted. All output files must be new and
distinct from every input. The workflow assumes the companies share account
and reference catalogs; it does not validate catalog equivalence or generate
target voucher numbers. Journal and state rows are scoped to the selected
`YYYY-MM` before vouchers are grouped. The voucher map must contain mappings
for that month only; a source journal can reuse the same subjournal and voucher
number in later fiscal years. The recovered `frmCTINTE03` exposes only the month
selector and consolidate button; no processing handler or manual numbering
rule was recovered. This workflow is partial, and legacy selection, collision
resolution, and resulting metadata parity remain unverified.

## Consolidate vouchers from independent companies

Create a manifest with each company's journal, states, chart, and CTUTIL22
account-equivalence file. Paths are relative to the manifest:

```csv
company,states,journal,accounts,account_equivalences
alpha,alpha/states.csv,alpha/journal.csv,alpha/accounts.csv,alpha/accounts-map.csv
beta,beta/states.csv,beta/journal.csv,beta/accounts.csv,beta/accounts-map.csv
```

Create one source-to-target voucher map in the same format as the common-company
workflow. Consolidate the selected month into a target chart:

```sh
contable ctinte04 consolidar 2024-05 companies.csv target-accounts.csv \
  voucher-map.csv journal-independent.csv states-independent.csv applied-map.csv
```

Each account-equivalence CSV uses `source_account,target_account`. CTUTIL22
validates that mapped accounts are active, non-title accounts with matching
account type, annex type, and reference currency; the target balance level must
be at least the source level. Every account in a selected voucher must have a
mapping. The command remaps account and voucher keys, checks finalized source
hashes, recalculates finalized hashes, and writes new files. It retains other
reference fields, so annex, document, cost-center, and area codes must already
match the target dataset. The selected month is scoped before voucher grouping,
so the voucher map contains only source vouchers from that month even when the
company journals include later fiscal years with reused voucher numbers.

The recovered `frmCTINTE04` exposes only a month selector and consolidate
button; no processing handler or manual mapping rules were recovered. This
CSV-native workflow is partial. Legacy account mapping, cross-company
reference handling, voucher numbering, and output parity remain unverified.

For the standard-with-conversion workflow, start with one amount per line and
convert the whole voucher with one rate through CTMOVI01:

```sh
contable ctmovi01 convertir rates.csv MN M voucher-single-currency.csv \
  > voucher-bimonetary.csv
contable ctmovi01 registrar periods.csv states.csv journal.csv \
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
`amount` column is replaced with `mn_amount,us_amount` in the output. The output
then carries `voucher_conversion=S` and the selected conversion type, exact
rate, rate date, and buy/sell/custom selection. All rows must belong to the
same dated voucher. Registration stores that header metadata in the voucher
state. The native rate convention is moneda
nacional per US dollar: MN amounts divide by the rate and US amounts multiply
by it. Conversion rounds exact midpoint values to even cents. This matches the
recovered `Math.Round(..., 2)` calls in `frmCTCOPI071.GrabaDetalle2` and
`frmCTMOVI622` (decompiled source lines 44574–44630 and 130604–130636). The
manual's page 107 describes multiplication for MN-to-US conversion; the
recovered handlers divide by the rate. Live legacy-result parity remains
unverified.

For standard-without-conversion vouchers, select a conversion type per detail
line or enter both currency amounts manually:

```csv
date,subjournal,voucher,account,side,mn_amount,us_amount,conversion_type,rate_date,rate_selection,exchange_rate
2025-01-15,01,000004,101,D,100.00,,M,,,
2025-01-15,01,000004,201,H,100.00,,M,,,
```

Convert the template through CTMOVI03, then register it with the normal voucher
command:

```sh
contable ctmovi03 convertir-detalle MN rates.csv voucher-detail.csv \
  > voucher-bimonetary.csv
contable ctmovi03 convertir-detalle US rates.csv voucher-us-detail.csv \
  > voucher-us-bimonetary.csv
contable ctmovi03 registrar periods.csv states.csv journal.csv \
  voucher-bimonetary.csv accounts.csv journal-new.csv states-new.csv \
  subjournals.csv
```

`M` and `V` use the voucher date's US buy and sell rates. `F` requires
`rate_date` and `rate_selection` (`buy` or `sell`); the manual's section 5.2
does not specify which side to choose, so the native template makes that choice
explicit. `C` reads its custom rate from `exchange_rate`. A blank
`conversion_type` keeps the entered MN and US amounts. Select `MN` or `US` for
the voucher's source currency. The old command form without this argument
defaults to `MN`. When conversion is selected, the source-currency amount must
be nonzero and the other amount must be blank or zero. The converter fills the
other amount using the same MN-per-US rate convention and cent rounding as the
standard-with-conversion path. Its output retains each line's conversion type,
resolved rate date, buy/sell/custom selection, and exact rate. For newly
converted `M` and `V` lines, the rate date is the voucher date; for `F`, it is
the selected rate date; for `C`, the date is blank. Copying a voucher retains
the date and rate used for its original conversion. It adds
`voucher_conversion=S` when at least one line
uses a conversion type, or `N` when every line is entered manually. On
registration, these per-line fields become journal detail columns, with blank
values for existing journal rows and for later voucher lines without a
per-line rate. Modifying a voucher with stored per-line rates requires those
four columns in the input; `comprobantes copiar` retains them. The voucher
state keeps the conversion flag and a source-currency marker when it can infer
one, not the individual line rates. Legacy calculation and output parity remain
unverified.

`comprobantes agregar` updates only the journal CSV. `agregar-auto` updates the
journal and numbering CSVs. Neither command updates voucher state. Use
`registrar` for manual numbering or `registrar-auto` for automatic numbering;
both create the pending state row. The optional `voucher_description` value is
stored as `description`; other extra state fields remain blank.

## Copy vouchers with CTCOPI07

Copy a voucher's detail rows to a new date, then review and register the
template with automatic numbering:

```sh
contable comprobantes copiar journal.csv 01 000123 2024-12-31 2025-01-02 \
  "Monthly rent" --states states.csv \
  > voucher-template.csv
contable comprobantes registrar-auto periods.csv states.csv journal.csv \
  voucher-template.csv accounts.csv numbering.csv journal-new.csv \
  states-new.csv numbering-new.csv subjournals.csv
```

CTCOPI07 owns voucher copying. `comprobantes copiar` remains an alias. The
source key includes its date, subjournal, and voucher number. The copy keeps
each active source detail and currency amount; it omits `_deleted=true` rows.
It retains the subjournal, changes the voucher date, and sets `voucher` to
`AUTO`. It accepts either a
`currency,amount` source journal or a bimonetary `mn_amount,us_amount` journal;
when the latter has per-line conversion fields, it preserves all four. It
checks debit and credit totals separately for each currency. The optional
`--states` input preserves voucher-level conversion metadata such as its rate
and source currency; copying without it cannot preserve metadata stored only in
the state file. Per-line conversion flags are retained or inferred from the
copied detail. When the copy date changes, daily `M`/`V` conversion metadata is
represented as `F` using the original date, rate, and buy/sell side; amounts are
not recalculated. Pass an optional header description to add
`voucher_description` metadata; registration stores it in
the voucher state's `description` column. The description can contain at most
40 characters. The command rejects a source whose amounts do not balance
independently by currency. You can edit the template's accounts, annexes,
centers, document details, and dates before registration. Copying retains the
source currency amounts and does not apply the manual's currency conversion.
Registration leaves other extra state fields blank.

List copy candidates for the target exercise with `ctcopi07 fuentes`. Add
`--ejercicio-anterior` to include vouchers dated in the immediately preceding
calendar year, matching the manual's prior-year checkbox:

```sh
contable ctcopi07 fuentes journal.csv 2025-01-02
contable ctcopi07 fuentes journal.csv 2025-01-02 --ejercicio-anterior
```

The command emits unique active `source_date,subjournal,voucher` keys as CSV,
ordered by date, subjournal, and voucher. It omits deleted journal rows. Use a
listed key with the normal copy command to produce the editable template. The
manual screenshot shows a current period and a prior-year checkbox; the CLI
uses the target date's calendar year as that period. The legacy selector's
ordering and exact browse behavior remain unverified.

To copy a single-currency voucher and apply conversion to its new date, use
`ctcopi07 copiar-conversion`:

```sh
contable ctcopi07 copiar-conversion journal.csv 01 000123 2024-12-31 \
  2025-01-02 MN M rates.csv > voucher-bimonetary.csv
contable ctcopi07 copiar-conversion journal.csv 01 000123 2024-12-31 \
  2025-01-02 MN F 2024-12-30 sell rates.csv > voucher-bimonetary.csv
contable ctcopi07 copiar-conversion journal.csv 01 000123 2024-12-31 \
  2025-01-02 MN C 3.75 > voucher-bimonetary.csv
```

The source is selected by its journal date, subjournal, and number; the copy
uses the supplied new date and receives voucher number `AUTO`. Select `MN` or
`US` as the source amount for every detail row. The other currency amount must
be blank or zero on each row. `M` and `V` use the new voucher date's daily buy
or sell rate. `F` uses an explicit rate date and buy or sell side. `C` uses the
supplied rate. The command applies the shared voucher conversion rules and
emits a bimonetary template with conversion
metadata for registration. It rejects mixed-currency rows and rows with stored
per-line conversion rates, since applying a whole-voucher conversion would
replace those rates. The optional voucher description follows the final rate
argument. The manual's rate formula and exact legacy parity remain unresolved.

Apply repeatable edits to the copied template with
`contable ctcopi07 reemplazar TEMPLATE.csv CHANGES.csv`. The changes file has
these columns:

```csv
field,match,replacement,match_only
account,6011,6311,S
cost_center,,CC01,N
```

`match_only=S` changes a field only where its current value exactly matches
`match`; use distinct match values for multiple rules on one field.
`match_only=N` changes every value of that field and requires a blank `match`.
The command rejects unknown fields, duplicate or conflicting rules, and
attempts to replace `subjournal` or `voucher`. It writes another editable
template to standard output; register that file through the normal voucher
workflow. Conditional field replacement and its exact legacy dialog parity
remain unverified.

`cost_center` is required and enabled only when its account has
`requires_cost_center=true`. Any nonblank center code must exist in the supplied
cost-center CSV. Pass that file as the first optional reference to voucher add
or modify, registration, finalization, journal checks, journal ledger, and
consolidation commands whenever the journal contains center codes. Append
`areas.csv` after cost centers, annexes, and document types for journal checks,
voucher add or modify, registration, finalization, and CSV voucher transfers.
A nonblank `area` on a new voucher entry requires `requires_area=true` and a
matching Table 26 code; accounts with `requires_area=true` must have an area.
For existing rows, a supplied catalog checks code membership without rejecting
rows solely because the account's current area setting is off. Finalization
checks area membership when a catalog is supplied and preserves existing area
assignments. New voucher registration and CSV transfer require the catalog
when a line uses an area code. Accounts with `registration_mode=A` cannot be
entered manually by add or modify commands. Configured annex, document,
due-date, second-document-reference, and payment method fields are also
validated. `payment_method` maps the legacy `DMEDPAG` field and is required for
accounts with `requires_payment_method=S`. It is limited to eight bytes,
matching the legacy detail field. The PGP table's per-program method
restrictions are not imported, so the code is not checked against those
restrictions yet. Pass `-` for omitted catalogs before `areas.csv`. Consolidation
applies fixed destinations and can apply the optional transfer table. See
[Run monthly consolidation](#run-monthly-consolidation) for its command and
current parity limits.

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
explicitly with `ctplan01 configurar`. See
[Run monthly consolidation](#run-monthly-consolidation) for fixed destinations
and optional cost-center transfer postings. Keep the original data and raw
archive.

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

Select an inclusive account range for the CTPLAN06 report and render it with Typst:

```sh
contable ctplan06 accounts.csv 101 101102 > accounts-range.csv
typst compile --root / --input data=/tmp/accounts-range.csv \
  --input start=101 --input end=101102 --input help=S --input spacing=2 \
  reports/ctplan06.typ /tmp/plan.pdf
```

Use `-` for an open range bound. The command validates the native account CSV,
excludes deleted rows, sorts selected account codes, and preserves their fields.
The range is inclusive. `data` is an absolute path under the root passed to
Typst. Set `help=S` to print the field-name legend
described in manual section 4.1.3, including field meanings defined in section
4.1.1; `help=N` hides it. Each account row shows the chart settings and
standard and alternate format assignments. `spacing=1` or `spacing=2` selects
compact or double row spacing, as in manual section 4.1.3. Screen, printer, and
save-as interactions and exact legacy layout remain unimplemented or
unverified. The report marks parity as partial.

Emit the accounts that only accept automatic postings, as described in manual
section 4.1.5:

```sh
contable ctplan02 accounts.csv 10000 99999 \
  > automatic-accounts.csv
typst compile --root / --input data=/path/to/automatic-accounts.csv \
  reports/plan-cuentas-automaticas.typ automatic-accounts.pdf
```

The command filters `registration_mode=A` and applies an inclusive account
range. Use `-` for an open range bound. Legacy account imports map `PVREGCTA`
to `registration_mode`; blank legacy values keep the chart's default manual
mode.
The Typst report marks parity as partial because the exact selection and
presentation have not been compared with CONCAR.

Emit the chart by one configured account-format table, using the summarized or
complete fields from manual section 4.1.4:

```sh
contable ctplan07 accounts.csv account-formats.csv 10 completos \
  > accounts-by-format.csv
typst compile --root / --input data=/path/to/accounts-by-format.csv \
  --input table=10 --input detail=completos \
  reports/plan-cuentas-por-formato.typ accounts-by-format.pdf
```

Choose Table 10, 11, 12, 13, 20, 21, 23, 71, or 72. The command selects
accounts assigned to that table, sorts by format code and account code, and
includes the format name when it exists in the imported format catalog. Use
`resumidos` for account type, annex, and cost-center fields; use `completos`
for those fields plus balance level, reference annex, document and due-date
flags, area, currency, adjustment, payment, tax, registration, and destinations.
Unknown format names remain blank while the assigned code is retained.
The Typst report marks parity as partial because exact SQL table selection,
grouping, and printed layout remain unverified.

Maintain the separate external-account catalog used by external-plan workflows:

```sh
contable ctplex01 crear > external-accounts.csv
contable ctplex01 importar external-chart-export.csv > external-accounts.csv
contable ctplex01 listar external-accounts.csv [QUERY]
contable ctplex01 consultar external-accounts.csv CODE
contable ctplex01 agregar external-accounts.csv CODE DESCRIPTION TYPE \
  > external-accounts-new.csv
contable ctplex01 modificar external-accounts.csv CODE DESCRIPTION TYPE \
  > external-accounts-new.csv
contable ctplex01 eliminar external-accounts.csv CODE \
  > external-accounts-new.csv
```

The importer reads exported `EX_CUENTA`, `EX_DESCRI`, and `EX_VTIPCTA` fields
and skips rows marked `_deleted=true`. The catalog stores `code`, `description`,
and `account_type`; codes are unique and limited to 12 characters, descriptions
to 50, and types to one character. Keep the raw export with the original DBF.
This workflow does not edit the `PCTAEXT` reference on company chart accounts.
Allowed type values, legacy audit fields, and exact screen behavior remain
unverified.

List the external plan by an inclusive external-account range, or group the
company chart accounts under their external account:

```sh
contable ctplex03 listar external-accounts.csv 100 999 > external-list.csv
contable ctplex03 agrupar external-accounts.csv accounts.csv 100 999 \
  > external-groups.csv
typst compile --root / --input data=/path/to/external-groups.csv \
  reports/ctplex03.typ external-groups.pdf
```

Use `-` for an open range bound. Non-open bounds must exist in the external
catalog. The range is inclusive and sorts by external code. `agrupar` matches
the imported `legacy_PCTAEXT` value in `accounts.csv`, excludes deleted and
title-account rows, and sorts company accounts by code. It retains external
accounts without a matching company account. The CSV includes a criteria row
and typed rows marked `partial`; the Typst report displays the same parity
notice. The legacy filters and printed layout have not been compared with
populated legacy output.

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
  - annexes.csv document-types.csv areas.csv > journal-new.csv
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
  01 000001 - annexes.csv document-types.csv areas.csv > states-new.csv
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
contable ctmovi05 periods.csv states.csv journal.csv 01 000001 \
  journal-new.csv states-new.csv
```

Removal writes both the remaining journal rows and status rows to new files.
The month must be open. Pending vouchers may have no detail rows. Finalized
vouchers must still match their stored hash and balance by currency. The command
does not change its inputs; both output paths must be new files distinct from
each other and from every input.

The `ctmovi05` route has the same copy-to-new-files behavior. It does not show
an interactive confirmation prompt; legacy prompt and screen parity remain
unverified.

Use CTELIM01 to preview a month of vouchers by status and optionally narrow the
list by subjournal and voucher. Save the selected rows, then delete that exact
selection:

```sh
contable ctelim01 previsualizar states.csv journal.csv 2025 01 todos - - \
  > deletion-selection.csv
contable ctelim01 eliminar periods.csv states.csv journal.csv \
  deletion-selection.csv deletion-log.csv operator 2025-01-31 \
  journal-new.csv states-new.csv deletion-log-new.csv
```

The selection CSV contains `date,subjournal,voucher,status,journal_hash`. Keep
the hash column when editing the selection. The delete command rejects a
selection if a selected voucher or its journal details changed after preview,
verifies each month is open, and checks finalized vouchers against their stored
hash and currency balances. It writes the remaining journal and status rows
plus an appended deletion log to new files; the inputs stay unchanged. Pass
`-` instead of `deletion-log.csv` to start a new log. The actor value is audit
attribution, not authentication. Legacy password checks, audit format, and
confirmation screen parity remain unverified.

Query deletion history from a normalized legacy log export or CTELIM01 audit:

```sh
contable ctlogc01 consultar deletion-log.csv 00 - - > deletion-log-view.csv
contable ctlogc01 consultar deletion-log.csv 01 01 000123 \
  > deletion-log-view.csv
contable ctlogc01 auditoria deletion-log-out.csv 01 - - \
  > native-deletion-audit.csv
```

The input columns, in order, are `LG_ITEM`, `LG_CSUBDIA`, `LG_CCOMPRO`,
`LG_CSECUEN`, `LG_DCOMPRO`, `LG_CGLOSA`, `LG_CCODMON`, `LG_DIMPORT`,
`LG_CUSER`, `LG_CUSUCRE`, `LG_TIPUSE`, `LG_DFECELI`, and `LG_DFECCRE`. The
`LG_DCOMPRO` date uses `YYYY-MM-DD`. The output projects the 11 columns shown
by CTLOGC01 and sorts rows by item,
subjournal, and voucher, the recovered index key. Month `00` includes all rows.
Other months filter `LG_DCOMPRO`; `-` selects all subjournals or vouchers, and
nonempty values match exactly. User-name lookup, amount formatting, legacy
wildcard matching, and page controls remain unverified, so parity is partial.
Use `auditoria` with the seven-column audit CSV produced by CTELIM01 to filter
native deletion history. Its input columns are `deleted_on`, `deleted_by`,
`date`, `subjournal`, `voucher`, `status`, and `detail_count`. It preserves
append order and returns those native audit columns.

## List voucher status and details

List voucher status for one month or a full year, or search by exact subjournal
and voucher:

```sh
contable comprobantes situacion states.csv journal.csv 2025 01
contable comprobantes situacion states.csv journal.csv 2025 00 01 000001
contable ctmovi02 states.csv journal.csv 2025 01
contable ctmovi02 estado states.csv journal.csv 2025 01 finalizado
contable ctmovi02 consulta-sql CTCOMC.csv CTTABL.csv CPCARX.csv UTFREC.csv \
  2025 01 todos - - > ctmovi02-sql.csv
contable ctmovi02 consulta-sql CTCOMC.csv CTTABL.csv CPCARX.csv UTFREC.csv \
  0000 00 todos - - > ctmovi02-all-periods.csv
contable ctmovi02 detalle states.csv journal.csv 2025 01 01 000001 \
  > voucher-detail.csv
contable ctmovi02 documentos states.csv journal.csv CPCARX.csv 2025 01 \
  todos FT F001
contable ctmovi02 documentos states.csv journal.csv CPCARX.csv 2025 01 \
  todos - - --utfrec UTFREC.csv
contable ctmovi02 adjuntos nombre-archivo CPCARX.csv CTTABL.csv 01 000001
contable ctmovi02 adjuntos agregar-utfrec CPCARX.csv UTFREC.csv UTIMAV.csv \
  PDF 01 000001 2025 ADMIN "2025-01-F001" invoice.pdf \
  invoice.pdf "2025-01-31 14:30:00" UTFREC_OUT.csv UTIMAV_OUT.csv
contable ctmovi02 adjuntos extraer UTFREC.csv PDF 01 000001 ATTACHMENT_NO \
  voucher.pdf
contable ctmovi02 adjuntos eliminar UTFREC.csv PDF 01 000001 ATTACHMENT_NO \
  UTFREC_OUT.csv
contable ctmovi02 adjuntos listar ATTACHMENT_CATALOG.csv ./proceso 01 000001 \
  > attachments.csv
```

The native status CSV has one row per voucher currency. Journal amounts can use
`currency,amount` or `mn_amount,us_amount`; both native currencies are totaled
independently. Deleted detail rows remain in finalized hash checks but do not
enter totals. Pending vouchers with no active detail rows have a blank currency
and blank totals. Its columns are:

```csv
subjournal,voucher,date,currency,debit_total,credit_total,description,conversion,status,conversion_type,exchange_rate,exchange_date,rate_selection,source_currency
```

The conversion type, rate, rate date, rate selection, and source currency come
from voucher state when present. A missing conversion flag is `N`; other absent
metadata remains blank. This native status output is separate from the SQL-shaped
document projection below.

The SQL-shaped document export starts with these columns:

```csv
subjournal,voucher,date,currency,debit_total,credit_total,description,conversion,status,annex_type,annex,document_type,document_number,parity
```

`ctmovi02 documentos` joins each voucher to its `CPCARX.csv` rows and applies
the same period and status selections. It matches document type
case-insensitively and searches document numbers by case-insensitive substring.
Use `-` for either document filter to include every value. A voucher with
several document references produces one row per reference, matching the SQL
join. A voucher with no reference produces a blank reference row when no
document filter is active.
The output carries annex and document fields and marks parity `partial`.
Use `--utfrec UTFREC.csv` to include the electronic document fields from the
recovered CTMOVI02 SQL joins. The projection needs `UV_CSUBDIA`, `UV_CCOMPRO`,
`UV_CIMATDO`, `UV_CIMANDO`, and `UV_BARCHIVO_HEX` (or `UV_BARCHIVO`). Export
the SQL `varbinary` value with `CONVERT(varchar(max), UV_BARCHIVO, 1)`; blank
means SQL `NULL`, while `0x` means an empty binary value. The output adds the
XML/PDF presence flags, hex contents, and the `UTFREC` type and number fields.
It joins XML and PDF records by voucher, as the recovered query does. When a
voucher has multiple XML or PDF records, it emits their join combinations for
each document reference. The SQL query orders by subjournal and voucher, so the
CSV uses that order and retains input order for otherwise unordered attachment
rows. `CORIG` comes from
`legacy_corig` in the journal and defaults to `CC` when that field is absent or
blank.

`ctmovi02 consulta-sql` projects the recovered SQL inquiry from raw CSV exports.
Export `CTCOMC` with `CSUBDIA,CCOMPRO,CFECCOM2,CCODMON,CTOTAL,CGLOSA,CFLAG,
CSITUA,CORIG`; export `CTTABL` with `TCOD,TCLAVE,TDESCRI`; export `CPCARX` with
`CP_CSUBDIA,CP_CCOMPRO,CP_CVANEXO,CP_CCODIGO,CP_CTIPDOC,CP_CNUMDOC`; and export
`UTFREC` with `UV_CSUBDIA,UV_CCOMPRO,UV_CIMATDO,UV_CIMANDO,UV_BARCHIVO_HEX`
(or `UV_BARCHIVO`). Encode non-null binary values as hex beginning with `0x`.
The date field accepts `DD/MM/YYYY` or `YYYY-MM-DD` text. A `YYYY 00` period
selects the whole year; `0000 00` selects all years. The command applies the
Table 53 `SUB` subjournal filter, status selection, and optional document type
and number filters, then emits the legacy SELECT fields in their recovered
order followed by `parity`. Use `XX` or `-` for no type filter, and `-` for no
number filter. The number filter is wrapped as a SQL `LIKE` contains pattern;
`%` matches any sequence and `_` matches one character. SQL Server bracket
classes support character lists, ranges, negated lists, and literal `]` as the
first class character. Malformed classes fail. Character-range ordering and
case behavior can depend on the SQL collation. Use `\N` for a SQL NULL in text
columns; a literal value beginning with a backslash must double its leading
backslash. The projection writes `\N` for NULL and an empty CSV field for empty
text. In the UTFREC binary column, blank or `\N` means SQL NULL and `0x` means
an empty binary value. SQL collation, locale-specific range behavior, and tie
ordering for repeated join keys remain unverified.

The projection header is:

```csv
CSUBDIA,CCOMPRO,CFECCOM2,CCODMON,CTOTAL,CGLOSA,CFLAG,CSITUA,CP_FLGXML,CP_FLGPDF,CP_BXML,CP_BPDF,CP_CVANEXO,CP_CCODIGO,CP_CTIPDOC,CP_CNUMDOC,CORIG,CIMATDOXML,CIMANDOXML,CIMATDOPDF,CIMANDOPDF,CLAVE,parity
```

`ctmovi02 adjuntos extraer` writes one XML or PDF BLOB to the requested file.
It selects the UTFREC record by attachment type, subjournal, voucher, and
attachment number, and fails if the BLOB is SQL `NULL` or the output already
exists. `ctmovi02 adjuntos eliminar` writes a new UTFREC CSV without that one
row; it preserves the input catalog and reports the removed key. Both
commands use the recovered UTFREC primary-key fields and mark output partial.

`ctmovi02 adjuntos nombre-archivo` implements the recovered
`RSCONTA.GeneraNombreArchivo` base name: `CP_CCODIGO`, the two-character
SUNAT code at Table 06 description positions 59–60, and `CP_CNUMDOC`, joined
with hyphens. It does not add an extension. It returns an empty name when no
CPCARX row or Table 06 match exists. The SQL query has no row order, so the
command rejects voucher rows that produce different names.

Import a missing XML or PDF association and stage its attachment rows:

```sh
contable ctmovi02 adjuntos importar-archivo PDF CTCOMC.csv CTCOMD.csv \
  CTTABL.csv CPCARX.csv UTFREC.csv UTIMAV.csv 01 000001 2025 ADMIN \
  "2025-01-31 14:30:00" 20123456789-01-F001-000123.PDF \
  CPCARX_OUT.csv UTFREC_OUT.csv UTIMAV_OUT.csv
```

The filename follows `<annex>-<SUNAT-type>-<document-number>.<XML|PDF>`.
The command reads the two-digit type and document number, stages a CPCARX row
through the same projection as `ctmovi09 crear-cartera`, then stages the
UTFREC BLOB and UTIMAV record. It accepts only non-`XM` vouchers without an
existing non-null BLOB of that type. Use `agregar-utfrec` for an existing
association. The CTCOMC projection also needs `CORIG` alongside the fields
listed for `ctmovi09 crear-cartera`. Use the active exercise year for the
CPCARX `CP_DFECCOM` match. The source table projections follow the schemas
documented for [CPCARX creation](#create-a-cpcarx-document-association) and
[`agregar-utfrec`](#list-voucher-status-and-details). All three outputs must be
new paths. If attachment validation fails after CPCARX creation, the valid
`CPCARX_OUT.csv` remains available to inspect or reuse. SQL transaction timing,
legacy file viewing, and populated SQL comparison remain unverified.

`ctmovi02 adjuntos agregar-utfrec` adds one file to a uniquely matched existing
CPCARX document. It writes replacement UTFREC and UTIMAV CSVs, keeps the input
files unchanged, and takes the SQL user, attachment name, and creation time as
inputs. Export CPCARX with its voucher key, annex, account, document type and
number, and `CP_DFECCOM` as an ISO date. Export full UTFREC rows, including
`UV_CIMAEXT`, audit fields, and `UV_BARCHIVO` as hex. Export UTIMAV with its
full audit fields and `UV_IIMAGEN` as hex. The timestamp must use
`YYYY-MM-DD HH:MM:SS`.

The recovered handler selects a CPCARX row with `TOP 1` and no ordering. The
portable command refuses multiple matching voucher/year rows or ambiguous
annex/account keys instead of choosing one. It follows the recovered
`ExecInsertUTFREC` attachment-number query, including its `UV_CTIPDOC` filter,
and creates UTIMAV rows from the matching UTFREC extension rows with the next
`UV_CITEM`. This path does not create CPCARX rows when a voucher has no document
association. The separate `ctmovi09 crear-cartera` command creates a CPCARX
projection row from CTCOMC, CTCOMD, and CTTABL CSVs. SQL insert timing,
missing-document posting, and comparison against populated SQL results remain
unverified.

The `ctmovi02 adjuntos` commands use a portable filesystem catalog with
`CP_CXML` and `CP_CPDF` filename columns. This is a Contable convenience format;
it is not the SQL `CPCARM` table or the `UTFREC` binary store. Listing emits
paths under the supplied process directory. Add a PDF with:

```sh
contable ctmovi02 adjuntos agregar-pdf JOURNAL ATTACHMENT_CATALOG.csv PROCESS_DIR \
  SUBJOURNAL VOUCHER INPUT.pdf CATALOG_OUT.csv
```

The command requires a matching voucher whose `legacy_corig` is `XM`, a catalog
row with an XML filename, and an empty PDF field. It copies the input PDF under
the XML basename with a `.pdf` extension and writes the updated catalog to a
new file. Remove a PDF with:

```sh
contable ctmovi02 adjuntos eliminar-pdf JOURNAL ATTACHMENT_CATALOG.csv PROCESS_DIR \
  SUBJOURNAL VOUCHER CATALOG_OUT.csv
```

This writes a catalog with the PDF field cleared, then removes that attachment
from the process directory. Both commands require a new catalog output path.
The Windows viewer is not ported; `extraer` writes the file for the user's
platform tools. `agregar-utfrec` handles an existing, uniquely matched CPCARX
association. `ctmovi09 crear-cartera` handles the recovered CPCARX projection
fields, while the interactive posting and SQL transaction behavior remain
unimplemented.

## Export CTMOVI03 XML and PDF attachments

The recovered CTMOVI03 SQL screen filters vouchers, marks rows for export, and
writes the selected XML or PDF attachment bytes. Its source query only returns
rows with a nonempty XML attachment, including when the user exports PDFs.
`consulta-sql` builds that selection from CSV exports of `CTCOMC`, `CTTABL`,
`CPCARX`, and `UTFREC`; `exportar-adjuntos` writes the selected files.

Run the query projection for one month, or use `0000 00` for all periods:

```sh
contable ctmovi03 consulta-sql CTCOMC.csv CTTABL.csv CPCARX.csv UTFREC.csv \
  2025 01 todos - - > CTMOVI03.csv
contable ctmovi03 consulta-sql CTCOMC.csv CTTABL.csv CPCARX.csv UTFREC.csv \
  0000 00 finalizado 01 123 > CTMOVI03.csv
```

The query accepts `todos`, `pendiente`, or `finalizado`, an exact document type
(`-` or `XX` for all types), and an optional document-number substring (`-` to
omit it). The substring uses SQL Server `LIKE` wildcards. `CTCOMC.csv` must
contain `CSUBDIA`, `CCOMPRO`, `CFECCOM2`, `CCODMON`, `CTOTAL`, `CGLOSA`,
`CFLAG`, `CSITUA`, and `CORIG`. `CTTABL.csv` supplies `TCOD`, `TCLAVE`, and
`TDESCRI`; `CPCARX.csv` supplies `CP_CSUBDIA`, `CP_CCOMPRO`, `CP_CVANEXO`,
`CP_CCODIGO`, `CP_CTIPDOC`, and `CP_CNUMDOC`; `UTFREC.csv` supplies
`UV_CSUBDIA`, `UV_CCOMPRO`, `UV_CIMATDO`, `UV_CIMANDO`, and
`UV_BARCHIVO_HEX`. Encode SQL `varbinary` values in `UTFREC.csv` as hex with
or without a `0x` prefix. The generated rows start with `Seleccion=False`;
change that field to `True` for attachments to export.

Supply `CTTABL.csv` with Table 06 rows; the legacy SUNAT document code is
characters 59–60 of `TDESCRI`:

```sh
contable ctmovi03 exportar-adjuntos XML CTMOVI03.csv CTTABL.csv ./xml-export
contable ctmovi03 exportar-adjuntos PDF CTMOVI03.csv CTTABL.csv ./pdf-export
```

The command writes files named `CP_CCODIGO-TSUNAT-CP_CNUMDOC.XML` or `.PDF`,
plus `manifest.csv`, into a new output directory. It also prints the manifest
to standard output. `Seleccion` must be `True` or `False`; selected rows without
the requested attachment are skipped. Hex data and document-type mappings are
required for rows that are exported. Existing destinations and duplicate
filenames are rejected to protect prior exports.

The recovered code establishes the filename pattern, period and status
filters, subjournal selection, document filters, XML-only row filter, and
XML/PDF join source. CSV query projection and attachment writing do not
establish SQL Server collation, ordering for duplicate rows, or parity against
populated SQL results, so the workflow remains partial.

`00` selects all months in the year. The status-listing CSV contains one row
per voucher currency with `debit_total` and `credit_total`; pending vouchers
can have different totals. A pending status with no detail has blank currency
and totals.
The `description` and `conversion` columns come from matching state fields when
present. Registration stores `voucher_description` as `description` and the
conversion commands' `voucher_conversion` flag as `conversion`. Missing or
blank conversion state displays `N`. The status listing omits rate and per-line
conversion fields; the detail command below preserves those journal columns
when present. Finalized vouchers must match their stored detail hash and
balance by currency. This checks native CSV integrity and does not establish
screen-level parity with Concar. The `ctmovi02` command maps to the named
CTMOVI02 voucher-status screen in manual §5.11; the generic command remains
available for the same workflow. `ctmovi02 estado` applies the SQL screen's
Todos, Pendiente, or Finalizado selection. The SQL document-type and
document-number filters are available through `ctmovi02 documentos`; their
source is a CSV projection of SQL `CPCARX`. Optional SQL `UTFREC` data supplies
XML/PDF metadata and binary content using the recovered voucher joins. The
`adjuntos agregar-utfrec`, `adjuntos extraer`, and `adjuntos eliminar` consume
the recovered CPCARX/UTFREC/UTIMAV fields; the older `adjuntos` file catalog
remains a separate convenience format. These outputs remain partial because
the Windows viewer, CPCARX creation for missing document links, full field
ordering, and populated SQL comparisons remain unverified.

The `ctmovi02 detalle` command selects one voucher and emits its status,
description, conversion flag, and complete journal detail rows. It preserves
stored per-line conversion fields when the journal contains them. The command
uses the same month, date, finalized-hash, and balance checks as the status
listing. It keeps journal row order; the legacy detail-grid ordering and exact
field presentation remain unverified.

Review the monthly voucher lines that contain tax-rate or IGV fields with
CTMOVI90:

```sh
contable ctmovi90 journal.csv accounts.csv 2025-03 > ctmovi90.csv
typst compile --root . --input data=./ctmovi90.csv \
  reports/ctmovi90.typ ctmovi90.pdf
```

The recovered CTMOVI90 form loads voucher and detail fields including account,
document, tax-rate, and IGV data
(`decompiled.vb:1180045–1180521, 1181129–1181770`). This native review
validates the complete journal against the supplied chart before filtering,
then selects rows dated in the requested month that have at least one
populated rate or IGV field. It copies their stored values and performs no tax
calculation. Month-only versus year/month selection depends on a company
setting in the form; the recovered selection rule, account filter, row
ordering, and legacy grid layout are not established. Treat the output as a
partial review workpaper, not a parity report.

Count vouchers and journal lines by subjournal:

```sh
contable comprobantes totales states.csv journal.csv > voucher-totals.csv
contable ctmovi26 states.csv journal.csv > legacy-named-voucher-totals.csv
contable ctmovi26 anual CTTABL.csv states.csv journal.csv 2025 comprobantes \
  > ctmovi26-anual.csv
contable ctmovi26 anual CTTABL.csv states.csv journal.csv 2025 registros \
  > ctmovi26-registros-anual.csv
```

The CSV contains `subjournal,voucher_count,line_count`. Voucher counts include
pending and finalized status rows; line counts include their journal detail
rows. A pending voucher with no details counts as one voucher and zero lines.
Rows marked `_deleted=true` are excluded from status and line counts. The
command checks finalized hashes and balances before counting them; deleted raw
detail rows still take part in the hash check. Its scope is all active vouchers
in the supplied files. The SQL menu names this workflow `CTMOVI26`.

The `anual` form reads active Table 02 rows from `CTTABL.csv` and groups the
selected year's vouchers or active journal detail rows by voucher month and
subjournal. Its CSV has one criteria row, one row per Table 02 subjournal, and
a total row. The monthly columns use the voucher dates in the status CSV.
`reports/ctmovi26-anual.typ` renders the workpaper with a visible partial
parity notice. The recovered form confirms annual totals and records modes
(`decompiled.vb:466616–466629`), but the legacy month-column mapping, exact
SQL field order, and printed layout remain unverified.

Render the totals as a Typst report:

```sh
typst compile --root . --input data=../voucher-totals.csv \
  reports/reporte-totales-comprobantes.typ voucher-totals.pdf
typst compile --root . --input data=../ctmovi26-anual.csv \
  reports/ctmovi26-anual.typ ctmovi26-anual.pdf
```

The all-period report lists voucher counts and journal line counts by
subjournal, followed by totals for all subjournals. It also renders when the
CSV contains only its header. The annual report lists the selected measure by
month and subjournal, followed by monthly and yearly totals.

List all voucher numbers or only missing numbers between active vouchers:

```sh
contable comprobantes faltantes states.csv 2025-01 01 010001 010004 todos \
  > voucher-numbers.csv
contable comprobantes faltantes states.csv 2025-01 01 010001 010004 faltantes \
  > missing-vouchers.csv
contable ctmovi14 states.csv 2025-01 01 010001 010004 faltantes \
  > missing-vouchers.csv

typst compile --root . --input data=../missing-vouchers.csv \
  --input month=2025-01 --input subjournal=01 --input selection=faltantes \
  reports/comprobantes-faltantes.typ missing-vouchers.pdf
```

Voucher ranges use the native `MMNNNN` number form. Both range endpoints and
the month's first voucher must be active for the selected subjournal. This
matches the manual's selection and first-voucher conditions. The CSV labels
absent numbers as `missing`; native status files cannot distinguish a deleted
voucher from a number that was never used. The report prints a visible notice
that calculation and presentation parity with CONCAR is unverified.

List vouchers by accounting month or subjournal and an inclusive voucher range:

```sh
contable comprobantes relacion states.csv journal.csv mes 2025-01 pendientes \
  000001 999999 > voucher-relation.csv
contable comprobantes relacion states.csv journal.csv subdiario 01 \
  000001 999999 > subjournal-relation.csv
contable ctmovi04 states.csv journal.csv mes 2025-01 pendientes \
  000001 999999 > legacy-named-voucher-relation.csv
contable ctmovi04 states.csv journal.csv subdiario 01 \
  000001 999999 > legacy-named-subjournal-relation.csv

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
layout and output parity are unverified. The recovered SQL menu calls this
workflow `CTMOVI04`; `ctmovi04` exposes the same CSV and Typst workflow under
that legacy module name.

Emit bimonetary vouchers for one subjournal and inclusive voucher range:

```sh
contable comprobantes bimoneda states.csv journal.csv 01 000001 999999 \
  3 completa 40 > voucher-bimoneda.csv
typst compile --root . --input data=../voucher-bimoneda.csv \
  reports/comprobantes-bimoneda.typ voucher-bimoneda.pdf

contable comprobantes bimoneda states.csv journal.csv 01 000001 999999 \
  2 media 40 > voucher-bimoneda-media.csv
typst compile --root . --input data=../voucher-bimoneda-media.csv \
  reports/comprobantes-bimoneda.typ voucher-bimoneda-media.pdf
```

Choose 1, 2, or 3 signature lines and `completa` or `media` page mode. Complete
mode puts separate MN and US detail lists on one page per voucher. Half-page
mode prints each voucher on two pages, one per currency. The final argument
limits each detail glosa to that many characters; the report reads `memo`, or
`glosa` when `memo` is absent. Voucher ranges compare stored text values, so use
values with a consistent width. The CSV contains
`criteria`, `voucher`, and `detail` records. Detail rows contain
`currency,account,side,amount,memo`; criteria rows include the selection and
presentation settings. Finalized voucher hashes and currency balances are
checked before output. The native journal can store amounts as
`currency,amount` or as `mn_amount,us_amount`. The report shows populated MN and
US amounts separately, without inferring paired amounts, and omits deleted
detail rows. The format has no required source-currency marker or detail
sequence. Its layout and output parity with CONCAR remain unverified.

The sample menu's legacy name for this report is `CTMOVI28`. The equivalent
module command accepts the same arguments:

```sh
contable ctmovi28 states.csv journal.csv 01 000001 999999 3 completa 40 \
  > voucher-bimoneda.csv
```

Emit a conditional voucher report in the voucher's source currency:

```sh
contable ctmovi08 states.csv journal.csv 01 010001 019999 2 media S \
  > voucher-conditional.csv
typst compile --root . --input data=voucher-conditional.csv \
  reports/ctmovi08.typ voucher-conditional.pdf
```

Choose one to three signature lines, `completa` for one voucher per page, or
`media` for two vouchers per page. Use `S` or `N` to include or hide detail
glosas. The report uses the state's `source_currency`; when that field is
blank or absent, it infers a currency only if the voucher has journal rows in
one currency. The journal may use `currency,amount` or `mn_amount,us_amount`.
A voucher with both currencies and no source marker fails with an error. Exact
legacy layout and output parity remain unverified.

Emit the voucher detail report for one subjournal and inclusive voucher range:

```sh
contable comprobantes reporte states.csv journal.csv 01 000001 999999 1 \
  subjournals.csv > voucher-report.csv
contable ctmovi06 states.csv journal.csv 01 000001 999999 1 \
  subjournals.csv > legacy-named-voucher-report.csv
typst compile --root . --input data=../voucher-report.csv \
  reports/reporte-comprobantes.typ voucher-report.pdf
```

Use spacing `1` or `2`. An optional `subjournals.csv` adds the selected
subjournal name; pass `-` or omit it to show the code only. Voucher ranges
compare stored text values, so use endpoints with a consistent width. The CSV
contains voucher rows, detail rows, and debit/credit totals by currency. Detail
rows include account, currency, debit or credit, and available annex, cost
center, document, area, and glosa fields. A bimonetary journal row produces one
report detail row for each populated currency, with the source sequence shared
by both rows. Deleted rows are omitted. The report uses a stored `sequence`
when present, otherwise it numbers detail rows in journal order. It reads `memo`
or `glosa` for the detail description. Finalized hashes and currency balances
are checked before output. Voucher rows include `source_currency` and
`rate_selection` when those state columns hold values. Detail rows include
saved per-line conversion type, rate date, selection, and rate when the journal
has those columns. The report does not infer missing conversion metadata. For
bimonetary rows, the output currency follows the populated `mn_amount` or
`us_amount` column; legacy rows retain their stored `currency` value. Its field
layout and output
parity with CONCAR remain unverified.
The recovered SQL menu names this workflow `CTMOVI06`; `ctmovi06` exposes the
same report under that legacy module name.

Emit the monthly voucher-detail report from the `CTVARI04` module:

```sh
contable ctvari04 states.csv journal.csv 2025-01 2025-03 01 000001 999999 1 \
  subjournals.csv > monthly-voucher-report.csv
typst compile --root . --input data=../monthly-voucher-report.csv \
  reports/reporte-comprobantes.typ monthly-voucher-report.pdf
```

The command filters by an inclusive `YYYY-MM` range, subjournal, and voucher
range. It applies month bounds to the journal's voucher `date` field. Use
spacing `1` or `2`. The CSV includes voucher metadata, detail fields, and
separate MN/US totals. It reads stored source-currency and rate data when
available and checks finalized hashes before output. The legacy form shows a
month range but does not identify its date basis. Exact query, amount, and
printed-layout parity remain unverified.

## Run monthly consolidation

The legacy `ctcons01` command exposes `previo`, `definitivo`, and `ejecutar`.
The legacy `ctcons02 reabrir` command reopens a month. Both route to the same
CSV workflow shown here.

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

The `previo` and `definitivo` commands record period state only. Use
`consolidacion ejecutar` to create the consolidated CSV data set:

```sh
contable consolidacion ejecutar previo periods.csv states.csv journal.csv \
  accounts.csv rates.csv 2024-03 run-2024-03-preview - annexes.csv \
  document-types.csv > consolidation-preview.csv
contable consolidacion ejecutar definitivo \
  run-2024-03-preview/periods.csv run-2024-03-preview/states.csv \
  run-2024-03-preview/journal.csv accounts.csv rates.csv 2024-03 \
  run-2024-03-close - annexes.csv document-types.csv > consolidation-close.csv
contable consolidacion ejecutar definitivo periods.csv states.csv journal.csv \
  accounts.csv rates.csv 2024-03 run-2024-03-transfers centers.csv \
  annexes.csv document-types.csv --transfers transfers.csv \
  --general-tables CTG-updated.csv > consolidation-transfers.csv
contable consolidacion ejecutar previo periods.csv states.csv journal.csv \
  accounts.csv rates.csv 2024-03 run-2024-03-apet - annexes.csv \
  document-types.csv --general-tables CTG-updated.csv > consolidation-apet.csv
```

Append `centers.csv` when the journal contains cost-center codes, then the
annex and document type catalogs. Use `-` for a missing cost-center catalog.
The output directory must not exist. It contains `journal.csv`, `states.csv`,
`periods.csv`, `balances.csv`, and `document-balances.csv`; the command leaves
the input files unchanged. The summary CSV on standard output has a
`parity_status` field set to `partial`, the number of generated
fixed-destination and cost-center transfer detail rows, and the output paths.
Continue with the new journal, states, and periods files as the current
accounting data. The balance snapshots are derived artifacts. CTCOBR80,
CTDOCU09, CTDOCU10, CTDOCU19, and CTANAC04 accept `balances.csv` directly;
other workflows that depend on legacy accumulator tables still require their
exported CSV input.
Before publishing the output directory, the command compares the period file,
the optional transfer table, and all other input files with the contents
captured for the run. It fails and removes the staged output if any input
differs at the final check. Retry with the latest dataset.

The command verifies the rate, voucher references, balances, and finalized
hashes before and after posting. It copies each selected source detail to the
configured debit and credit destination accounts. The debit destination keeps
the source side; the credit destination reverses it. Generated detail numbers
start at 8000 for each voucher. When a source row stores `mn_amount` and
`us_amount`, fixed destinations preserve both values. The output adds
`automatic_origin` and `automatic_source_account` columns and marks generated
rows `fixed_destination`; the source-account column identifies the class-6 row
that generated each destination detail. A later run replaces those rows before
regenerating them. The command refuses a sequence collision, including
unmarked 8000-series lines in imported legacy data.

`balances.csv` groups finalized journal details by account and annex. It stores
the balance entering the selected month and the balance through that month in
MN and US. Its `mn_opening_balance` and `us_opening_balance` columns store the
net amounts from rows whose subjournal starts with `00`. Those rows also
contribute to the entering balance even when the selected month is January.
This matches the recovered SQL accumulator's `AAMNSALI`/`AAUSSALI` opening
fields and prior-balance treatment. It accepts journals with
`currency,amount` rows or bimonetary
`mn_amount,us_amount` rows. The account chart supplies each row's annex type
and balance level. The `balance_level` column maps to CTANAR `AAVNIVEL`. The
snapshot includes only chart levels 2 and 3 with a nonempty `annex_type`. When
Table 93 `APET` is `S`, it includes only account types `A` and `P`. The setting
defaults to `N` when the file or active setting is absent. Pass
`--general-tables CTG.csv` to `consolidacion ejecutar` or
`ctmovi25 reconstruir-saldos` to supply the setting.
Contable validates consolidated voucher history through the selected month
before writing the snapshot. Accounts and annexes with no journal details are
omitted. Opening balances must be present in the journal. Other CTANAR
accumulator semantics and populated legacy balance parity remain unverified.

A nonblank journal `dfeccom2` controls the account snapshot cutoff and period
buckets, matching recovered `CreaCTDOCU`. Missing or blank values fall back to
voucher `date` for older inputs.

If the journal also has an optional `te_amount` column, the account snapshot
adds `te_opening_balance`, `te_prior_balance`, and `te_balance`, accumulated
with the same side and month rules. The recovered SQL routine reads this third
amount from `DTEIMPOR` and writes the corresponding CTANAR fields. The
normalized journal may include `te_currency` to carry the configured `PUTERM`
code. When that column is present, every active nonzero `te_amount` needs a
code, all nonblank codes must match, and the code must differ from `MN` and
`US`. Deleted rows do not supply or conflict with the code. The snapshot writes
`te_currency` beside the TE balances and leaves it blank when the journal does
not carry the code. The snapshot does not check the code against Table 03.
CTMOVI40 validates an explicitly supplied `--te-currency CODE` against Table
03, but does not read `PUTERM` automatically.
Without `te_amount`, the account snapshot keeps its existing two-currency
columns. The standard voucher CSV template does not create `te_amount`;
mapping `DTEIMPOR` through that import path remains open.

`document-balances.csv` groups finalized journal details for selected level-3
accounts by `account`, `annex`, `document_type`, and `document_number`.
It stores cumulative MN and US debit-minus-credit balances through the selected
month, including active `00` subjournal rows. A nonblank `dfeccom2` controls the
cutoff and maps to recovered `DFECCOM2`; absent or blank values use `date` as a
documented fallback. This key and the
`mn_balance`/`us_balance` values map to CTANAC's `A1CUENTA`, `A1CODANE`,
`A1TIPDOC`, `A1NUMDOC`, `A1MNSALDO`, and `A1USSALDO`. The recovered SQL
accumulator uses a document commit-date cutoff. The native snapshot uses
`dfeccom2` when supplied and falls back to `date` for older inputs. It emits
`document_date`, `first_commit_date`, `last_commit_date`, and `due_date` for
`A1FECDOC`, `A1FECCOM1`, `A1FECCOM2`, and `A1FECVEN`. Source date values accept
SQL timestamps and `DD/MM/YYYY`, then render as ISO dates. A blank due date
falls back to the document date. The first commitment date uses the first
journal row for the key; the last commitment date uses the last included row
in journal order. The snapshot also emits prior balances and current-month
debit/credit totals for MN and US. Prior balances include `00`-prefixed
opening subjournals; monthly debit and credit exclude those rows. The debit
and credit columns correspond to CTANAC `A1MNDEBE`/`A1MNHABER` and
`A1USDEBE`/`A1USHABER`; prior balances are additional native fields because
CTANAC stores only the resulting balance and current-period movements. When
`te_amount` is present, the snapshot emits the same prior, debit, and credit
fields for TE, corresponding to `A1TEDEBE`/`A1TEHABER`, plus `te_balance` for
`A1TESALDO`. The recovered SQL result order, calculation timing, and populated
legacy comparison remain unverified, so every row is marked partial. The
snapshot carries `te_currency` when the normalized journal supplies it. The
SQL handler's remaining TE selection and layout behavior are unverified.
When `te_amount` exists, the output also includes `legacy_te_initial_amount`
as `0.00`. Recovered `fCTANACTE` defines `A1TEIMPO1` with a zero default, and
`CreaCTDOCUTE` omits it from its insert; this field does not copy `DTEIMPOR`
(recovered source lines 238674–238716 and 238780–238808).

The snapshot also carries first-row document metadata in `first_glosa`,
`first_detail_currency`, `first_area`, `account_annex_type`,
`first_subjournal`, `first_voucher`, `first_us_amount`, and `first_mn_amount`.
These fields map to CTANAC `A1GLOSA`, `A1CODMON`, `A1AREA`, `A1VANEXO`,
`A1SUBDIA`, `A1COMPRO`, `A1USIMPO1`, and `A1MNIMPO1`. The journal values come
from `DXGLOSA`, `DCODMON`, `DAREA`, `DSUBDIA`, `DCOMPRO`, `DUSIMPOR`, and
`DMNIMPOR`. They use the first matching row in normalized journal order.
`account_annex_type` comes from chart `PVANEXO`.

Pass `--transfers transfers.csv` after the optional document-type catalog to
apply the transfer table during consolidation. This option requires the
cost-center catalog in the first optional slot. Add
`--general-tables CTG-updated.csv` to enable the manual's Table 93
`PUDISCOS` setting; without an active `PUDISCOS=S` row, configured
`TT_COSDIS` centers do not replace the source center. For each selected, active
element-6 line with a cost center, the command applies every matching transfer
row, writing one element-9 detail on the source side and one account-79 detail
on the opposite side. It excludes subjournals whose code begins with `9`. Each
pair keeps the source detail's dimensions and currency. A single-currency row
scales its `amount`; a bimonetary row scales `mn_amount` and `us_amount`
independently by the configured percentage. Each result is rounded half up to
cents. The current native output emits one pair per source-detail and
transfer-row match, after the fixed-destination rows, using the shared
8000–9999 sequence range. It marks these rows
`automatic_origin=cost_center_transfer`; rerunning with `--transfers` replaces
them. Without the option, existing transfer rows are preserved. Voucher
copying omits both kinds of generated row.

The manual confirms the element-6, center, percentage, element-9 and 79 rules,
the 9X exclusion, and the distribution-center example. The recovered handler
confirms generated details during consolidation. Legacy aggregation, rounding,
line order, and exact generated fields are not established. The native
per-detail arithmetic, independent scaling of bimonetary rows, and
distribution-center assignment are parity choices that remain partial.

`previo` records `P` and leaves the month open. `definitivo` records `D` and
closes it. Account balances remain derived from the journal when reports run;
Contable does not persist a separate balance table. Transfer-table postings are
available with `--transfers`; legacy aggregation, rounding, line order, and
exact generated fields remain unverified, so consolidation parity is partial.

The lower-level `previo` and `definitivo` commands still verify the month and
write period metadata to standard output. They do not create a journal bundle
or generate automatic postings.

Consult a month's consolidation state:

```sh
contable consolidacion consultar periods.csv 2024-03
```

The query CSV columns are `month,status,date,time,user,type`. `P` means the
month has a preview run and remains open; `D` means it is closed through the
latest definitive month. A month without either state has blank status and
type. The query reports the last definitive audit fields for closed months and
the selected preview fields for a preview month. The `type` is `PREVIO`,
`DEFINITIVO`, or `REAPERTURA`. Legacy two-column files remain readable and return
blank date, time, and user. Exact legacy timestamp and user semantics remain
unverified.

List the stored monthly consolidation register or inspect one selected month
through the legacy CTCTL3 command:

```sh
contable ctctl3 listar periods.csv > consolidation-register.csv
contable ctctl3 consultar periods.csv 2024-03
```

Both commands emit `month,status,date,time,user,type`. `listar` emits the
records present in the canonical period ledger in month order; it does not
reconstruct older definitive audit entries that this ledger does not retain.
`consultar` uses the same selected-month rules as `consolidacion consultar`.
The dataset supplies company context, so the CSV omits the company-name label
shown by the legacy detail dialog. SQL storage, exact grid ordering and layout,
and populated legacy comparison remain unverified; CTCTL3 parity is partial.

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
a separate row. The journal accepts either `currency,amount` rows or
`mn_amount,us_amount` rows. The command does not emit subtotal rows. Render the
CSV as a PDF with Typst:

```sh
typst compile --root / --input data=/tmp/balances.csv \
  --input month=2024-03 reports/balance-comprobacion.typ /tmp/balance.pdf
```

The template preserves CSV row order, displays the consolidated month, and
handles an empty report.

Show balances in moneda nacional and US dollars in one row per account:

```sh
contable balance-comprobacion monedas periods.csv states.csv journal.csv \
  accounts.csv rates.csv 2024-03 --exchange-rate > balance-monedas.csv
contable ctbala09 periods.csv states.csv journal.csv \
  accounts.csv rates.csv 2024-03 --exchange-rate > ctbala09.csv
contable balance-comprobacion monedas periods.csv states.csv journal.csv \
  accounts.csv rates.csv 2024-03 101000 101999 > balance-rango.csv
typst compile --root / --input data=/tmp/balance-monedas.csv \
  --input month=2024-03 --input spacing=2 \
  reports/balance-comprobacion-monedas.typ \
  /tmp/balance-monedas.pdf
```

The CSV carries cumulative debit, credit, and balance columns for each
currency. Optional account bounds are inclusive. Append a cost-center CSV
after the month or account bounds when the journal has centers. Append
--references annexes.csv document-types.csv when chart settings enable those
fields; put the center CSV before that option, or pass - when it is not needed.
The report shows each currency's debit and credit balance without converting
one currency to the other. `--exchange-rate` adds the manual's optional final
column. The recovered CTBALA09 handler divides the MN ending balance by the US
ending balance and formats four decimal places (manual §7.1.1.3 p.200;
`decompiled.vb:112978–113420`). The [implementation](../src/contabilidad/balance_comprobacion.rs)
uses signed balances, rounds midpoint-to-even, and leaves the rate blank when
the US ending balance is zero. The Typst template accepts `spacing=1` or
`spacing=2`; it defaults to `1` and doubles vertical cell padding for `2`.
The report marks parity partial. Sign and rounding have not been compared with
a populated legacy report; exact layout parity remains unverified.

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

Review monthly vouchers flagged by the legacy CTVARI06 report (§12.11):

```sh
contable ctvari06 periods.csv states.csv journal.csv accounts.csv rates.csv \
  2024-03 XX MN > comprobantes-por-revisar.csv
typst compile --root / --input data=/tmp/comprobantes-por-revisar.csv \
  reports/ctvari06.typ /tmp/comprobantes-por-revisar.pdf
```

The month must be consolidated. Choose a specific subjournal or `XX` for all,
and currency `MN` or `US`. Append `centers.csv` when the journal uses cost
centers. Append `--references annexes.csv document-types.csv` when chart
settings require those catalogs; use `-` for an omitted center catalog.

The report groups each selected voucher's debit and credit totals into the
account classes A, P, and G and all other account classes. The manual says to
review vouchers whose `other_credit` is `0.00`; the CSV marks those rows with
`review_candidate=S`. The command verifies consolidation, finalized hashes,
and voucher balances before writing. Legacy row order and exact printed layout
remain unverified.

## Emit the general balance by rubric

```sh
contable ctbala03 periods.csv states.csv journal.csv accounts.csv rates.csv \
  formats.csv 2024-03 MN 10 N N N N dos-columnas N es > balance-general.csv
typst compile --root / --input data=/path/to/balance-general.csv \
  --input month=2024-03 --input currency=MN --input table=10 \
  --input mode=dos-columnas --input include-zero=N --input opening-only=N \
  --input include-acm=N --input include-order=N \
  --input page-break-passive=N --input language=es \
  --input report_title="ESTADO DE SITUACION FINANCIERA" \
  --input company="Contable S.A.C." \
  --input company_extended="Contable Sociedad Anónima Cerrada" \
  --input use_extended_company=S \
  reports/ctbala03.typ balance-general.pdf
```

Example CSV:

```csv
scope,month,currency,format_table,account_type,format_code,format_name,debit_balance,credit_balance
partial,2024-03,MN,10,A,1100,Activo corriente,120.00,0.00
```

The month must be consolidated. Select currency `MN` or `US`, standard Table
`10`, alternate Table `20`, or official format `31`. Format `31` uses Table 10
account assignments. The next switches select zero rubrics, opening-only
balances, ACM accounts, and order accounts (`S` or `N`). Opening-only mode uses
January subjournal `00` balances. With ACM disabled, accounts marked
`inflation_adjustment=S` are omitted. Select print mode `dos-columnas` or
`continuo`, passive-section page break (`S` or `N`), and language `es` or `en`.
A passive page break requires continuous mode. Append a cost-center CSV after
the language when the journal uses centers; append
`--references ANNEXES DOCUMENT_TYPES` after the center when chart settings
require those catalogs. Pass `-` when no centers apply.

The two-column report places Assets and Liabilities/equity side by side.
Continuous mode lists them in sequence and may start Liabilities on a new page.
In format `31`, the PDF shows one net amount per asset or liability/equity
rubric and puts negatives in parentheses. The CSV and the PDF's order-account
section retain separate debit and credit amounts.
The order-account switch adds mapped type `O` accounts. The zero-rubric switch
adds every selected format code to both balance sections. The Typst report
uses `company` by default. Set `use_extended_company=S` with `company_extended`
to print the full legal name; pass `N` to use the short name. These values are
Typst inputs because the workpaper does not carry company settings. The CSV
and Typst report mark this output partial. The report accepts the recovered
titles `BALANCE GENERAL` and `ESTADO DE SITUACION FINANCIERA` in Spanish, or
`BALANCE SHEET UP` and `STATEMENT OF FINANCIAL POSITION` in English. It defaults
to the first title for the selected language. The date and time line is hidden
by default. Set `--input print-date-time=S --input "printed-at=2024-04-01 09:30"`
to print supplied date and time text. The exact legacy timestamp format, notes,
rubric formulas, official 3.1 layout, opening-only interactions with order
accounts, and legacy arithmetic remain unverified.

Emit the historical and adjusted general balance:

```sh
contable ctbala04 periods.csv accounts.csv formats.csv balances.csv \
  2024-03 MN > balance-historico.csv
typst compile --root / --input data=/path/to/balance-historico.csv \
  --input month=2024-03 --input currency=MN \
  --input company="Contable S.A.C." \
  --input company_extended="Contable Sociedad Anónima Cerrada" \
  --input use_extended_company=S \
  reports/ctbala04.typ balance-historico.pdf
```

The `balances.csv` columns are:

```csv
month,currency,account,historical,adjustment
2024-03,MN,10101,125.00,0.00
```

The month must be consolidated. The command selects one currency, month, and
Table 10 or Table 20 account assignment. It joins each row to the chart of
accounts and the selected format catalog. `historical` and `adjustment` are
signed account values supplied by the input CSV. The command rejects a nonzero
adjustment when the chart does not mark the account `inflation_adjustment=S`.
It sums both columns by account type and rubric, then sets `adjusted` to their
sum. Duplicate account rows for the selected month and currency are rejected.
Rows for other months or currencies are ignored.

The PDF totals the historical, adjustment, and adjusted columns separately
for assets and for liabilities and equity.

For Table 10 section subtotals, add `--input formats=/path/to/formats.csv`
to the Typst command. Use the same format catalog as the CLI command. The
PDF reads its labels for current and noncurrent assets, current and noncurrent
liabilities, and equity attributable to the parent company. Pass
`--input include-zero=S` to print subtotals for empty sections.

The default report uses Table 10, two columns, and Spanish. The default CLI
omits empty rubrics and order accounts. The PDF adds no forced page break
before liabilities. To override CLI defaults, follow the currency with the
table (`10` or `20`), zero rubrics (`S` or `N`), order accounts (`S` or `N`),
print mode (`dos-columnas` or `continuo`), liability page break (`S` or `N`),
and language (`es` or `en`).
Use the Typst inputs `table`, `include-order`, `mode`, `page-break-passive`,
and `language` for the PDF. The workpaper determines which zero rubrics appear.
A liability page break requires continuous mode. The Typst report uses
`company` by default. Set
`use_extended_company=S` with `company_extended` to print the full legal name;
pass `N` to use the short name. These values are Typst inputs because the
workpaper does not carry company settings. The command rejects a selected
balance account if its rubric is absent from the selected table.

The supplied data does not establish how CTFACT indices produce the legacy
adjustment value. This workpaper therefore consumes historical and adjustment
amounts from CSV rather than calculating inflation adjustments. The output is
partial; notes, date/time, exact legacy account selection, and print layout
remain unverified.

Emit the accumulated analytical general balance from the standard Table 10 or
alternate Table 20 account format:

```sh
contable balance-general analitico periods.csv states.csv journal.csv \
  accounts.csv rates.csv formats.csv 2024-03 MN 10 > balance-general.csv
typst compile --root / --input data=/tmp/balance-general.csv \
  --input month=2024-03 --input currency=MN --input table=10 \
  --input company="Example S.A.C." \
  --input company_extended="Example Sociedad Anónima Cerrada" \
  --input use_extended_company=S \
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
layout. For Table 10, an asset with a credit balance moves to its configured
alternate rubric in the liabilities/equity section, and a liability with a
debit balance moves to its alternate rubric in the assets section. Without an
alternate rubric, the account stays in its assigned section. Contable reports
each account's debit and credit balances without adding format totals. The
Typst report uses `company` by default. Set `use_extended_company=S` with
`company_extended` to print the full legal name; pass `N` to use the short
`company` name. The workpaper does not carry company settings, so provide these
values as Typst inputs. The report marks its unresolved account selection,
arithmetic, subtotals, sign presentation, and print layout as partial parity.

The SQL menu names CTBALA34 “General Analítico.” The `ctbala34` command routes
to this workpaper:

```sh
contable ctbala34 periods.csv states.csv journal.csv accounts.csv rates.csv \
  formats.csv 2024-03 MN 10 > balance-general.csv
```

The recovered form exposes currency and year/month, a Table 10/20 selector
that defaults to Table 10, and an extended-company-name option. The CLI also
defaults to Table 10 when the table argument is omitted. Specify Table 10 or
20 before any cost-center or `--references` arguments. CSV and Typst output
replace the legacy printer, screen, and spreadsheet actions. SQL filters, exact
account selection, persistence, and printed layout remain unverified.

Maintain the rubrics for cost-register Format 10.1:

```sh
contable ctlibr101 crear > cost-rubrics.csv
contable ctlibr101 agregar cost-rubrics.csv A \
  "Initial finished-goods inventory" FIL "" 00 20101\|20102 \
  > cost-rubrics-new.csv
contable ctlibr101 agregar cost-rubrics-new.csv C \
  "Net production cost" FOR A+B-C "" "" > cost-rubrics-next.csv
contable ctlibr101 listar cost-rubrics-next.csv
contable ctlibr101 consultar cost-rubrics-next.csv inventory
contable ctlibr101 modificar cost-rubrics-next.csv A \
  "Updated opening inventory" FIL "" 00 20101\|20102 \
  > cost-rubrics-updated.csv
contable ctlibr101 eliminar cost-rubrics-updated.csv C \
  > cost-rubrics-deleted.csv
```

Each row stores `code,name,calculation_type,formula,subjournals,accounts`.
Use `FIL` with pipe-separated code lists or `*` for all codes in a filter, and
`FOR` with a nonempty formula and empty filter columns. `FOR` formulas use
previously configured rubric codes, decimal constants with up to two places,
parentheses, and `+`, `-`, `*`, or `/`. Multiplication and division take
precedence over addition and subtraction.

Emit the monthly Format 10.1 cost-of-sales workpaper:

```sh
contable ctlibr1013 cost-rubrics.csv journal.csv accounts.csv 2025-03 MN \
  > cost-register.csv
typst compile --root / --input data=/path/to/cost-register.csv \
  --input month=2025-03 --input currency=MN \
  reports/ctlibr1013.typ cost-register.pdf
```

`FIL` rubrics sum selected-month movements matching the configured subjournals
and accounts. Their balance is debit minus credit. `FOR` rubrics evaluate in
configuration order; references must name earlier rubrics. Formula values use
fixed-point cents. Multiplication and division round half away from zero to
cents after each operation. The report reads active journal rows in the selected
month and skips rows marked `_deleted=true`. It does not filter posting status or
supply the legacy RUC and company-name header. Legacy period, sign, rounding,
and presentation rules remain unverified.

Emit the monthly cost-elements view for one calendar year:

```sh
contable ctlibr102 cost-rubrics.csv journal.csv accounts.csv 2025 MN \
  > cost-elements-monthly.csv
typst compile --root / --input data=/path/to/cost-elements-monthly.csv \
  --input year=2025 --input currency=MN \
  reports/ctlibr102.typ cost-elements-monthly.pdf
```

The report writes one row per configured rubric and one value for each month.
`FIL` rows sum debit minus credit for matching subjournals and accounts; `FOR`
rows use the same formula evaluator and fixed-point rounding as Format 10.1.
The recovered CTLIB102 routine has twelve monthly accumulators and a currency
selection. The supplied manual does not document Format 10.2, so this report
reuses the Format 10.1 rubric CSV and leaves cost-center selection, exact
calculation, and printed-layout parity unverified.

Emit the annual Format 10.3 production-cost statement:

```sh
contable ctlibr103 plantilla-rubros > cost-rubrics.csv
cat > work-in-process.csv <<'CSV'
year,currency,initial_wip,final_wip
2025,MN,1250.00,980.00
CSV
contable ctlibr103 cost-rubrics.csv journal.csv accounts.csv \
  work-in-process.csv 2025 MN > production-cost.csv
typst compile --root / --input data=/path/to/production-cost.csv \
  --input year=2025 --input currency=MN \
  reports/ctlibr103.typ production-cost.pdf
```

The rubric CSV must contain `FIL` rows for `01`, `02`, `03`, `041`, `042`, and
`043`, using the same `code,name,calculation_type,formula,subjournals,accounts`
columns as Format 10.1. `plantilla-rubros` writes these rows with `*` selectors
for all subjournals and accounts. Edit the selectors for each cost category
before emitting the report. The report sums each category's twelve monthly net
movements, then applies the recovered formulas `04 = 041 + 042 + 043`,
`05 = 01 + 02 + 03 + 041 + 042 + 043`, and `08 = 05 + 06 - 07`. The supplied
manual does not document Format 10.3. The command emits a native template; it
does not read saved CTLIBR103 settings. The WIP CSV is also a portable input
contract. Legacy inventory sourcing, cost-center filtering, and exact report
parity remain unverified.

Emit the account-register analysis with previous balance and selected-month
movement:

```sh
contable balance-general analisis periods.csv states.csv journal.csv \
  accounts.csv rates.csv formats.csv 2024-03 MN 10 N \
  > balance-general-analysis.csv
typst compile --root / --input data=/tmp/balance-general-analysis.csv \
  --input month=2024-03 --input currency=MN --input table=10 \
  --input include-acm=N --input company="Contable S.A.C." \
  --input company_extended="Contable Sociedad Anónima Cerrada" \
  --input use_extended_company=S \
  reports/balance-general-analisis.typ \
  /tmp/balance-general-analysis.pdf
```

The month must be consolidated. The report selects Table 10 or Table 20 and
emits accounts with activity in the selected fiscal year that have a matching
format assignment. `N` excludes accounts marked `inflation_adjustment=S`; `S`
includes them. For January, subjournal `00` is the previous balance and other
January entries are the month's movement. Later months carry the selected
fiscal year's earlier entries into the previous balance. The CSV keeps debit
and credit balances and monthly movements separate. It accepts journal rows
with either `currency,amount` or `mn_amount,us_amount` columns. Append a
cost-center CSV after `S|N` when the journal uses centers;
append `--references ANNEXES DOCUMENT_TYPES` after the center when chart
settings require those catalogs.

This preserves the manual's opening-balance case and ACM filter. It does not
infer format subtotals or the legacy report's signed display. The Typst report
uses `company` by default. Set `use_extended_company=S` with
`company_extended` to print the full legal name; pass `N` to use the short
name. These values are Typst inputs because the workpaper does not carry
company settings. Legacy arithmetic and layout parity remain unverified.

The SQL menu names this analysis CTBALA14, “Análisis del Balance General.”
Manual §7.1.2.3 (p.207) describes prior-month balance, selected-month
movement, and current balance at account-register level; January uses the
opening entry as the prior balance. The recovered form selects currency,
month, standard or alternate format, ACM inclusion, and extended company name.
It loads Table 10 and Table 20, with Table 10 selected by default
(`decompiled.vb`, `frmCTBALA14.Form_Load`, 65309–65386). The exact `ctbala14`
route accepts either currency, requires ACM inclusion explicitly, and defaults
the omitted table to 10:

```sh
contable ctbala14 periods.csv states.csv journal.csv accounts.csv rates.csv \
  formats.csv 2024-03 MN N > balance-general-analysis.csv
```

Pass `10` or `20` before `S` or `N` to choose the table explicitly. `S` includes
accounts marked for ACM and `N` excludes them. The CSV workpaper and Typst
report replace the form's printer, screen, and spreadsheet actions. The
recovered handler selects `BFORBAL+BCUENTA` for Table 10 and
`BFOR03+BCUENTA` for Table 20, and applies `BCTAAJU='N'` when ACM is disabled
(`decompiled.vb`, `frmCTBALA14.Proc_34_7_1138AD0`, 65527–65551). SQL filters,
exact account selection, subtotals, sign presentation, arithmetic, and printed
layout remain unverified.

Emit the general balance through each month of the fiscal year up to the
selected month:

```sh
contable balance-general doce-meses periods.csv states.csv journal.csv \
  accounts.csv rates.csv formats.csv 2024-06 MN 10 S 80 > balance-12.csv
typst compile --root / --input data=balance-12.csv \
  --input month=2024-06 --input currency=MN --input table=10 \
  --input measure=S --input form=80 --input company="Contable S.A.C." \
  --input company_extended="Contable Sociedad Anónima Cerrada" \
  --input use_extended_company=S \
  reports/balance-general-doce-meses.typ balance-12.pdf
```

The recovered SQL menu names this report `CTBALA16`, “General hasta Doce
Meses.” The `ctbala16` command accepts the same arguments and writes the same
CSV workpaper:

```sh
contable ctbala16 periods.csv states.csv journal.csv accounts.csv rates.csv \
  formats.csv 2024-06 MN 10 S 80 > balance-12.csv
```

The journal accepts `currency,amount` or `mn_amount,us_amount` columns. The
report selects the requested currency and keeps the twelve monthly columns.

The recovered SQL form names an annual analysis CTBALA40. It selects a month,
currency, balance format, and ending balances or monthly movement. The form
defaults to “Saldos del Mes” (`optTipo1.Value=true` in
`.work/vb6-sql/RSCONCAR-unl/form-frmCTBALA40.json`). Its dynamic format values
are unavailable, so `ctbala40` requires an explicit Table 10 or 20 selection.
Omit `S` or `M` to use the recovered monthly-balance default; the route uses
the same twelve-month workpaper:

```sh
contable ctbala40 periods.csv states.csv journal.csv accounts.csv rates.csv \
  formats.csv 2024-06 MN 10 80 > balance-annual-analysis.csv
```

The form also offers a system-date print option. The shared Typst report does
not yet represent that option. The exact route regression checks the default
and explicit measures in MN and US, both supported table/form combinations,
source preservation, and invalid-journal rejection. SQL filters, recovered
format values, system-date output, and printed layout remain unverified.

## Compare annual general balances with CTBALA27

The recovered `CTBALA27` form selects two or three periods and offers no
percentages, base-100 percentages, or absolute and relative values. Its captured
`optPorcentaje(0)` control selects absolute and relative values by default.
Those calculations are not implemented. The `ctbala27` command requires an
explicit `none` value for its supported no-percentage comparison; this is not
the recovered form default. Add `--third-period YYYY-MM` to compare three
selected periods. Each period uses the shared analytical-balance workflow, and
rows join by balance format and account. Debit and credit balances remain
separate; an account missing from a period has blank amounts for that period.

```sh
contable ctbala27 periods.csv states.csv journal.csv accounts.csv rates.csv \
  formats.csv 2024-06 2023-06 MN 10 none > balance-comparativo.csv
typst compile --root / --input data=balance-comparativo.csv \
  --input current_month=2024-06 --input previous_month=2023-06 \
  --input currency=MN --input table=10 --input company="Contable S.A.C." \
  reports/ctbala27.typ balance-comparativo.pdf
```

For three selected periods, add the third month to both commands:

```sh
contable ctbala27 periods.csv states.csv journal.csv accounts.csv rates.csv \
  formats.csv 2024-06 2023-06 MN 10 none --third-period 2022-06 \
  > balance-comparativo.csv
typst compile --root / --input data=balance-comparativo.csv \
  --input current_month=2024-06 --input previous_month=2023-06 \
  --input third_month=2022-06 --input currency=MN --input table=10 \
  --input company="Contable S.A.C." reports/ctbala27.typ balance-comparativo.pdf
```

Pass a cost-center CSV after `none` when required by the journal; pass `-` if
there is no center file. Append `--references ANNEXES DOCUMENT_TYPES` after the
center argument when those catalogs are needed. The Typst report labels each
selected period's debit and credit columns and marks parity partial. Base-100
and absolute/relative percentage calculations are not implemented. Legacy
account selection, rubric mapping, formulas, signs, ordering, and printed
layout remain unverified.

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

The Typst report uses `company` by default. Set `use_extended_company=S` with
`company_extended` to print the full legal name; pass `N` to use the short
name. These values are Typst inputs because the workpaper does not carry
company settings. Format subtotals and comparison with legacy output remain
unresolved. Typst replaces the legacy print and spreadsheet output paths.

Emit the selected-month and year-to-date profit and loss activity by account:

```sh
contable ganancias-perdidas mes-acumulado periods.csv states.csv journal.csv \
  accounts.csv rates.csv formats.csv 2024-03 MN 11 ambos \
  > /tmp/ganancias-perdidas.csv
typst compile --root / --input data=/tmp/ganancias-perdidas.csv \
  --input month=2024-03 --input currency=MN --input table=11 \
  --input columns=ambos --input language=es \
  --input report_title="ESTADO DEL RESULTADO INTEGRAL" \
  --input company="Contable S.A.C." \
  --input company_extended="Contable Sociedad Anónima Cerrada" \
  --input use_extended_company=S \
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
require those catalogs. Pass `-` when no centers apply. The reports accept
`currency,amount` and `mn_amount,us_amount` journal schemas. The
monthly/accumulated Typst report accepts the recovered Spanish titles `ESTADO DE GANANCIAS Y
PERDIDAS` and `ESTADO DEL RESULTADO INTEGRAL`, or the English titles `PROFIT
AND LOST UP` and `STATEMENT OF COMPREHENSIVE INCOME`. It defaults to the first
title for the selected language. CTGYP05 analysis keeps its fixed title.

The recovered module names `CTGYP01` and `CTGYP05` are also available as
`ctgyp01 emitir` and `ctgyp05 emitir`. They use the same input files as the
`ganancias-perdidas mes-acumulado` and `ganancias-perdidas analisis` commands,
respectively. Both legacy routes default to Function/Table 11 when the table
is omitted. To override it, place `11`, `13`, `21`, or `23` after the currency.
CTGYP01 requires the column choice. CTGYP05 requires the ACM choice.

```sh
contable ctgyp01 emitir periods.csv states.csv journal.csv accounts.csv \
  rates.csv formats.csv 2024-03 MN ambos > /tmp/ctgyp01.csv
contable ctgyp05 emitir periods.csv states.csv journal.csv accounts.csv \
  rates.csv formats.csv 2024-03 MN N > /tmp/ctgyp05.csv
```

The manual also offers the official Form 3.20 version of this report. Use
the formula-based rubric workpaper with Function/Table 11, then render its
Typst mode:

```sh
contable ganancias-perdidas rubros periods.csv states.csv journal.csv \
  accounts.csv rates.csv formats.csv 2024-03 MN 11 ambos \
  > /tmp/ctgyp01-320.csv
typst compile --root / \
  --input data=/tmp/ctgyp01-320.csv \
  --input month=2024-03 --input currency=MN --input table=11 \
  --input columns=ambos --input language=es --input report=libro-3.20 \
  reports/ganancias-perdidas-rubros.typ /tmp/ctgyp01-320.pdf
```

The manual §7.2.1 (pp.211–212) identifies Format 3.20 as the Function report
for Table 11. The recovered CTGYP01 form offers that exact selection. This
mode uses the existing formula-based rubric rows and labels parity partial
because account selection, calculations, official headers, and printed layout
have not been compared with a populated legacy report.

The CSV keeps debit and credit activity separate. The Typst report uses
`company` by default. Set `use_extended_company=S` with `company_extended` to
print the full legal name; pass `N` to use the short name. These values are
Typst inputs because the workpaper does not carry company settings. The
rubric summary command below calculates net rubrics from this activity. The
official Table 3.20 header and exact print layout remain unverified.

## Emit profit and loss by rubric

```sh
contable ganancias-perdidas rubros periods.csv states.csv journal.csv \
  accounts.csv rates.csv formats.csv 2024-03 MN 11 ambos \
  > /tmp/ganancias-perdidas-rubros.csv
typst compile --root / \
  --input data=/tmp/ganancias-perdidas-rubros.csv \
  --input month=2024-03 --input currency=MN --input table=11 \
  --input columns=ambos --input language=es \
  reports/ganancias-perdidas-rubros.typ \
  /tmp/ganancias-perdidas-rubros.pdf
```

The selected month must be consolidated. Choose currency `MN` or `US`, format
table `11`, `13`, `21`, or `23`, and `mes`, `acumulado`, or `ambos`. Function
tables use type `G` accounts. Nature tables use account codes beginning `6`
through `9`. January subjournal `00` is excluded from P&L activity. Append a
cost-center CSV after the column choice when the journal uses centers; append
`--references ANNEXES DOCUMENT_TYPES` after the center when chart settings
require those catalogs. Pass `-` when no centers apply.

The command emits net debit-minus-credit amounts for assigned rubrics. It
calculates `xx99` rows from non-title, non-subtotal rows with the same first two
code digits, then calculates `F` rows from up to eight comma-separated rubric
references.
The manual documents the `00` title rows, `xx99` subtotal rows, formula rows,
the `1999F` exception, and formulas such as `1301F = 1199,1299` (pp.46–47).

For the standard CTGYP01 Function report, add
`--input report=ctgyp01` to the Typst command and select Table 11. This PDF
shows credit balances as positive and debit balances in parentheses. Pass
`--input formats=/absolute/path/to/formats.csv` with the catalog used to
generate the workpaper to print section headings and full rubric names. With
the recovered Table 11 catalog and a synthetic journal, the PDF reproduces
the rubric labels and amounts in the manual's May 2013 example (p.213),
including the 34,136.25 net result. The original account assignments,
journal entries, and page layout remain unverified.

Emit the historical and adjusted profit and loss report:

```sh
contable ganancias-perdidas historico-ajustado periods.csv states.csv \
  journal.csv accounts.csv rates.csv formats.csv adjustments.csv \
  2024-03 MN 11 ambos N es > /tmp/ganancias-perdidas-ajustado.csv
typst compile --root / \
  --input data=/tmp/ganancias-perdidas-ajustado.csv \
  --input month=2024-03 --input currency=MN --input table=11 \
  --input columns=ambos --input include-zero=N --input language=es \
  --input company="Contable S.A.C." \
  --input company_extended="Contable Sociedad Anónima Cerrada" \
  --input use_extended_company=S \
  reports/ganancias-perdidas-historico-ajustado.typ \
  /tmp/ganancias-perdidas-ajustado.pdf
```

The SQL menu entry uses `ctgyp02 historico-ajustado` with the same argument
sequence and this report template.

The adjustment CSV has `month,currency,account,side,amount` columns. Use a
nonnegative amount and side `D`, `H`, `+`, or `-`. The command accepts tables
`11`, `13`, `21`, and `23`; choose `mes`, `acumulado`, or `ambos`, `S` or `N`
to include zero rubrics, and `es` or `en` for the report language. Accumulated
adjustment amounts cover January through the selected month. Nonzero
adjustments require the account's `inflation_adjustment=S` and a valid
assignment in the selected table. Append a cost-center CSV after the language
when the journal uses centers. Append `--references ANNEXES DOCUMENT_TYPES`
after the center when chart settings require those catalogs. Pass `-` when no
centers apply.

The CSV keeps historical, adjustment, and adjusted debit and credit values
separate. It uses the historical/adjusted account selection from the selected
Function or Nature table and the supplied adjustment rows. The Typst report
uses `company` by default and accepts the `company_extended` name when
`use_extended_company=S`. These values are Typst inputs because the workpaper
does not carry company settings. CTFACT calculations, the net rubric formula,
exact account selection, and legacy print layout remain unverified.

Emit account-level profit and loss analysis for the selected month:

```sh
contable ganancias-perdidas analisis periods.csv states.csv journal.csv \
  accounts.csv rates.csv formats.csv 2024-03 MN 11 N \
  > /tmp/ganancias-perdidas-analisis.csv
typst compile --root / --input data=/tmp/ganancias-perdidas-analisis.csv \
  --input month=2024-03 --input currency=MN --input table=11 \
  --input columns=mes --input include-acm=N --input language=es \
  --input company="Contable S.A.C." \
  --input company_extended="Contable Sociedad Anónima Cerrada" \
  --input use_extended_company=S \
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
format join, but not net rubric totals or print layout. The Typst report uses
`company` by default and accepts the extended legal name when
`use_extended_company=S`. These values are Typst inputs because the workpaper
does not carry company settings. The report keeps debit and credit amounts
separate and does not claim legacy arithmetic or presentation parity.

## Compare profit and loss by month

```sh
contable ctgyp07 periods.csv states.csv journal.csv accounts.csv rates.csv \
  formats.csv 2024-01 2024-12 MN funcion 80 > ctgyp07.csv
typst compile --root / --input data=/path/to/ctgyp07.csv \
  --input from=2024-01 --input to=2024-12 --input currency=MN \
  --input statement=funcion --input form=80 \
  --input company="Contable S.A.C." \
  --input company_extended="Contable Sociedad Anónima Cerrada" \
  --input use_extended_company=S \
  reports/ctgyp07.typ ctgyp07.pdf
```

The previous `ctgyp03` command and `reports/ctgyp03.typ` path remain
compatibility aliases for this workflow.

Example CSV for a two-month selection:

```csv
scope,format_table,format_code,format_name,account,account_name,type,currency,2024-01_debit,2024-01_credit,2024-02_debit,2024-02_credit
partial,11,4000,Ventas,4010,Ventas,G,MN,0.00,50.00,0.00,20.00
```

Choose one calendar year, inclusive initial and final months, currency `MN` or
`US`, statement `funcion` or `naturaleza`, and form `80` or `132`. Function
uses Table 11 and type `G` accounts. Nature uses Table 13 and account codes
starting with `6` through `9`. January subjournal `00` is excluded. Append a
cost-center CSV after the form when the journal uses centers; append
`--references ANNEXES DOCUMENT_TYPES` after the center when chart settings
require those catalogs. Pass `-` when no centers apply.

The CSV marks its scope `partial` and keeps each account's monthly debit and
credit values separate. The Typst report splits an 80-column selection into
groups of six months; the 132-column form shows the selected months together.
It uses `company` by default and accepts the extended legal name when
`use_extended_company=S`; both are Typst inputs because the workpaper does not
carry company settings. Rubric totals, zero-line parameters, signs, and legacy
layout remain unverified.

## Emit profit and loss by cost-center line

```sh
contable ctgyp13 periods.csv states.csv journal.csv accounts.csv rates.csv \
  formats.csv general-tables.csv cost-centers.csv 2024-02 MN funcion \
  estandar 10 ambos > ctgyp13.csv
typst compile --root / --input data=/path/to/ctgyp13.csv \
  reports/ctgyp13.typ ctgyp13.pdf
```

Choose a consolidated month, currency `MN` or `US`, statement `funcion` or
`naturaleza`, format `estandar` or `alternativo`, a two-digit line, and columns
`mes`, `acumulado`, or `ambos`. The normalized general-table CSV must include a
Table 04 row keyed `GYP11-XX` for Function or `GYP13-XX` for Nature. The report
selects Table 05 centers whose first two code characters match `XX`. Function
uses account format Table 11 or 21; Nature uses Table 13 or 23. Only accounts
marked `requires_cost_center=true` are included. Append
`--references ANNEXES DOCUMENT_TYPES` when chart validation needs those
catalogs.

The CSV begins with a metadata row and then lists monthly and year-to-date
debit and credit activity by selected center and assigned account format. It
excludes January subjournal `00`. The Typst report displays the requested
columns and keeps debit and credit separate. Net rubric formulas, zero-line
selection, and exact legacy account and layout parity remain unverified.

Use the menu-named `contable ctgyp08` command with the same arguments to emit
the shared workpaper under the recovered CTGYP08 path. It selects one sales
line per run; the legacy form's multi-line behavior, output options, and exact
layout remain unverified.

## Emit the comparative profit-and-loss report by cost center

```sh
contable ctgyp70 periods.csv states.csv journal.csv accounts.csv rates.csv \
  formats.csv cost-centers.csv 2024-01 2024-03 MN \
  "ESTADO DEL RESULTADO INTEGRAL" funcion estandar centro 100 200 mensual \
  centro-cuenta > ctgyp70.csv
typst compile --root / --input data=ctgyp70.csv \
  reports/ctgyp70.typ ctgyp70.pdf
```

Select an inclusive month range within one accounting year, an inclusive
cost-center or title range, currency, and report title. Choose function or
nature, standard or alternate account format, monthly or range-accumulated
columns, and center/account sort order. The report uses the shared P&L
workpaper and retains separate debit and credit values. In title mode, pass
`--titles GENERAL_TABLES.csv`; the command validates both endpoints against
Table 04 and selects Table 05 centers whose first two code characters fall in
the inclusive title range. The CSV retains each cost center as a row. Range
accumulation sums the selected months. The legacy sign rules, exact SQL fields,
report-title catalog, title-mode spreadsheet grouping, and printed layout
remain unverified, so the CSV and Typst report are partial.

```sh
contable ctgyp70 periods.csv states.csv journal.csv accounts.csv rates.csv \
  formats.csv cost-centers.csv 2024-01 2024-03 MN \
  "ESTADO DEL RESULTADO INTEGRAL" funcion estandar titulo 10 20 mensual \
  centro-cuenta --titles general-tables.csv > ctgyp70-by-title.csv
```

## Emit the SQL cost-center profit-and-loss analysis

```sh
contable ctgyp30 emitir CTCOST.csv accounts.csv formats.csv general-tables.csv \
  202401 202403 MN 11 5 ACM center 100000 200000 - > ctgyp30.csv
typst compile --root / --input data=ctgyp30.csv \
  --input company="Contable S.A.C." \
  reports/ctgyp30.typ ctgyp30.pdf
```

The command reads a normalized CTCOST export with `CT_FECPRO2`, `CT_CUENTA`,
`CT_CENCOS`, and the debit and credit fields for the selected currency. It takes
one inclusive month range in `YYYYMM` form, currency `MN`, `US`, or `TERMINAL`,
P&L format table `11`,
`13`, `21`, or `23`, account prefix length `2`, `3`, `5`, or `12`, and ACM
selection. `SIN_ACM` includes only accounts explicitly marked
`inflation_adjustment=N`; `ACM` includes both. The selection can include all
centers, an inclusive Table 05 center range, or an inclusive Table 04 title
range. Title mode also requires its prefix length from 1 through 6.

The CSV groups signed monthly net movements by center, format, and account
prefix, then emits format, group, center, and grand totals. A trailing `-` in
the selected format description reverses the sign. The Typst report marks this
port partial. `TERMINAL` reads `CT_TEDEBE` and `CT_TEHABER`; the supplied DBF
CTCOST schema does not contain those SQL fields, so this option requires a
normalized export that includes them. The recovered form emits an Excel
workbook. Exact currency labeling, comparison with populated SQL results, and
legacy workbook layout remain unverified.
Pass `company` to Typst to print the company name in the report heading.

## Emit CTGYP09 line movements

List the line selector values from annexes of type `L`:

```sh
contable ctgyp09 lineas ANEXOS.csv > ctgyp09-lineas.csv
```

Emit one selected line's monthly or accumulated account movements:

```sh
contable ctgyp09 movimientos CTCOST.csv 2024-03 MN L001 ambos \
  > ctgyp09.csv
typst compile --root / \
  --input data=ctgyp09.csv \
  reports/ctgyp09.typ ctgyp09.pdf
```

The command filters CTCOST rows by `CT_CENCOS`, `CT_FECPRO2`, and currency.
`mes` emits the selected month; `acumulado` sums January through that month;
`ambos` emits both scopes. Each scope keeps debit and credit separate. Choose
the exact `CT_CENCOS` value from the type-L choices. The form also offers Table
62 or 64, detail or summary output, consolidated summaries, and optional zero
rubrics. Those rubric mappings and formulas are not represented in this
movement workpaper. CSV and Typst output are marked partial, and account names
and legacy layout are not reconstructed.

## Emit CTGYP10 annual line movements

List the line selector values from annexes of type `L`:

```sh
contable ctgyp10 lineas ANEXOS.csv > ctgyp10-lineas.csv
```

The CSV contains `code,name` rows ordered by code. The recovered form fills its
line selector from type-`L` annex codes and descriptions.

```sh
contable ctgyp10 movimientos \
  ANEXOS.csv CTCOST.csv 202401 202412 MN L001 \
  > ctgyp10.csv
typst compile --root / --input data=ctgyp10.csv \
  reports/ctgyp10.typ ctgyp10.pdf
```

The command requires `L001` to exist in `ANEXOS.csv` with type `L`. It filters
CTCOST by `CT_CENCOS`, the inclusive `YYYYMM` range, and currency. The range
must stay within one year. It emits monthly debit and credit totals by account
and a monthly total row. Deleted CTCOST rows are omitted. The report preserves
both sides instead of deriving a net amount.
The form offers Table 62 or 64, detail or summary output, consolidated
summaries, and optional zero rubrics. The Table 62/64 account mapping,
consolidated calculation, zero-rubro behavior, and legacy layout remain
unverified. CSV and Typst output are marked partial.

## Emit CTCOST90 cost-center and rubric comparison

```sh
contable ctcost90 comparar CTCOMD.csv CTPLAN.csv CTTABL.csv \
  2025-01-01 2025-12-31 001 999 MN 13 centro > ctcost90.csv
typst compile --root / --input data=ctcost90.csv \
  reports/ctcost90.typ ctcost90.pdf
```

Use ISO inclusive date bounds, inclusive cost-center bounds, currency `MN` or
`US`, rubric table `13` or `23`, and grouping `centro` or `rubro`. The command
reads `DFECCOM2`, `DCENCOS`, and voucher detail from `CTCOMD.csv`; it joins
active `PCUENTA` rows with `PVTIPCTA` other than `X`, using `PFORGNA` for Table
13 and `PFOR05` for Table 23. `CTTABL.csv` supplies Table 05 center names and
selected rubric names. Credit amounts are negative, matching the recovered
report's D/H sign rule. Duplicate active account or selected table keys are
rejected to avoid multiplying totals.

The recovered form also writes a fixed-width PRN report or an Excel workbook.
This route emits a signed CSV hierarchy and Typst PDF instead. SQL persistence,
server collation, duplicate-join behavior, exact report layout, and comparison
against populated legacy results remain unverified; output is marked partial.

## Emit CTGYP11 line movements through the selected month

```sh
contable ctgyp11 movimientos \
  ANEXOS.csv CTCOST.csv 202402 MN L001 > ctgyp11.csv
typst compile --root / --input data=ctgyp11.csv \
  reports/ctgyp11.typ ctgyp11.pdf
```

The command requires `L001` to exist in `ANEXOS.csv` with type `L`. It reads
CTCOST for the selected line, currency, and year. It emits monthly account
debit and credit from January through the selected month. Deleted CTCOST rows
are omitted. The SQL menu names the module “Por
Linea de Venta”; the recovered form also offers Tables 22/24, detail or summary
output, and CBA data paths. This workpaper does not implement the CBA paths,
table mapping, formulas, summary modes, or exact printed layout. CSV and Typst
output are marked partial.

Emit the partial CTGYP15b workpaper for one delegation:

```sh
contable ctgyp15b periods.csv states.csv journal.csv accounts.csv rates.csv \
  formats.csv annexes.csv 2025-01 MN 0042 [COST_CENTERS.csv|- DOCUMENT_TYPES.csv|-] \
  > ctgyp15b.csv
typst compile --root / --input data=ctgyp15b.csv \
  reports/ctgyp15b.typ ctgyp15b.pdf
```

Choose the initial `YYYY-MM`, currency `MN` or `US`, and delegation annex
code. The workpaper reads the account's Table 21 function format, keeps each
account's monthly debit and credit separate, and includes months from the
selected start through the latest processed accounting month. It verifies the
consolidated journal, omits deleted rows and January subjournal `00`, and
matches the selected primary annex using the account's annex type. Supply the
cost-center and document-type catalogs as the final two arguments when the
journal uses those references; use `-` for an unused catalog. The recovered
form offers currency, initial year/month, delegation, and spreadsheet output;
the exact month range, `DVANEXO` eligibility, grouping, analysis formulas, and
legacy layout remain unverified, so the CSV and Typst report are marked partial.

Emit the CTLIST10 income-and-expense summary for one month:

```sh
contable ctlist10 emitir periods.csv states.csv journal.csv accounts.csv \
  rates.csv formats.csv 2025-03 MN > income-expenses.csv
typst compile --root / --input data=/path/to/income-expenses.csv \
  --input month=2025-03 --input currency=MN \
  reports/ctlist10.typ income-expenses.pdf
```

The month must be consolidated. Select `MN` or `US`; Table 71 account
assignments group the month's debits and credits by income-and-expense rubric.
The CSV and Typst report also show gross year-to-date debit and credit through
the selected month, matching the recovered CTLIST10 work table's `ACUMULADO`
field without inferring its net formula. The shared P&L loader excludes January
subjournal `00`; whether CTLIST10 uses that exclusion remains unverified. The
CSV and Typst report mark this work partial.

List the monthly journal movements assigned to Table 71:

```sh
contable ctlist11 emitir periods.csv states.csv journal.csv accounts.csv \
  rates.csv formats.csv 2025-03 MN > income-expense-movements.csv
typst compile --root / --input data=/path/to/income-expense-movements.csv \
  --input month=2025-03 --input currency=MN \
  reports/ctlist11.typ income-expense-movements.pdf
```

CTLIST11 uses the same consolidated month, currency, Table 71 account
assignments, and January-opening exclusion as CTLIST10. It lists matching
journal rows with separate debit and credit amounts. Recovered CTLIST11 builds
its temporary account list in `PFOR01+PCUENTA` order, so this report groups by
rubric and account while preserving source order inside each account. The
manual does not specify movement order or the treatment of the January
opening; both reports remain partial until compared with legacy output.

Emit the CTLIST12 annual comparison for an inclusive range within one year:

```sh
contable ctlist12 emitir periods.csv states.csv journal.csv accounts.csv \
  rates.csv formats.csv 2025-01 2025-12 MN > income-expense-comparison.csv
typst compile --root / --input data=/path/to/income-expense-comparison.csv \
  --input initial-month=2025-01 --input final-month=2025-12 \
  --input currency=MN reports/ctlist12.typ income-expense-comparison.pdf
```

The workflow requires every month in the selected range to be consolidated.
Table 72 account assignments group monthly debit and credit totals by rubric.
The workpaper includes configured Table 72 rubrics even when they have no
activity in a selected month. The manual specifies the currency and initial and
final month controls, but not the account selection, net formula, or report
layout. CSV and Typst therefore preserve both sides and mark parity partial.

Emit the CTDOCU13 monthly voucher report:

```sh
contable ctdocu13 emitir periods.csv states.csv journal.csv accounts.csv \
  rates.csv subjournals.csv 2025-03 01 000001 999999 1 > voucher-month.csv
typst compile --root / --input data=/path/to/voucher-month.csv \
  --input month=2025-03 reports/ctdocu13.typ voucher-month.pdf
```

The selected month must be consolidated. The command filters one subjournal and
an inclusive voucher range. It lists account movements with available document
references and glosas, separate MN and US debit/credit columns, voucher totals,
and a general total. Select spacing `1` or `2`; the Typst report changes row
spacing. The report omits `_deleted=true` rows from movement and voucher
totals. The manual does not specify currency layout, sort order, or text
selection, so the CSV and Typst report mark parity partial. Append an optional
cost-center CSV after the spacing value when the journal uses cost centers.
Append `--references ANNEXES DOCUMENT_TYPES` after the center CSV when chart
settings require those catalogs.

Emit an eight-digit account balance for one currency and group the rows by
their first two account digits:

```sh
contable balance-comprobacion ocho periods.csv states.csv journal.csv \
  accounts.csv rates.csv 2024-03 10100000 10199999 MN > balance-ocho.csv
typst compile --root / --input data=/tmp/balance-ocho.csv \
  --input month=2024-03 --input currency=MN \
  --input company_extended="Contable S.A.C." \
  reports/balance-comprobacion-ocho.typ /tmp/balance-ocho.pdf
```

The account bounds are inclusive. Select `MN` or `US`; this report does not
convert currencies. Append a cost-center CSV after the currency when the
journal has centers. Append `--references ANNEXES DOCUMENT_TYPES` when chart
settings require those catalogs, after the center CSV if present. The Typst
report groups active detail rows by their first two digits and does not add
synthetic subtotals. The manual includes an extended company-name option.
Pass `--input company_extended=NAME` to print the full company name. Legacy
output parity and the exact two-digit grouping layout remain unverified.

The recovered SQL menu calls the eight-digit report CTBALA18, “Comprobación a
8 dígitos.” Its legacy-named command accepts the same inputs:

```sh
contable ctbala18 periods.csv states.csv journal.csv accounts.csv rates.csv \
  2024-03 10100000 10199999 MN > balance-ocho.csv
```

The SQL menu confirms the module title, but not its filters or printed layout.
The exact `ctbala18` route has a direct CLI regression with eight-digit account
codes for both currencies, inclusive account bounds, emitted values, and
rendered grouping order. It rejects a pending voucher outside the selected
range before emitting output.
The PDF shows a partial-parity notice because the SQL filter contract and
populated legacy layout remain unverified.

Emit the CTBALA02 monthly trial balance grouped by title account:

```sh
contable ctbala02 periods.csv states.csv journal.csv \
  accounts.csv rates.csv 2024-03 2 MN > balance-2.csv
typst compile --root . --input data=/balance-2.csv --input month=2024-03 \
  --input digits=2 --input currency=MN --input spacing=1 \
  reports/balance-comprobacion-nivel.typ balance-2.pdf
```

Choose `2`, `3`, or `4` for the title-account code width and `MN` or `US` for
one currency. The command uses journal totals through a consolidated month.
It groups entries by account prefix before splitting balances into debit and
credit sides. The prior balance includes earlier entries and opening vouchers
from subjournals beginning with `00` in the selected month. All other entries
in that month contribute to its debit and credit movements. Each active prefix
must have a matching `X` title account in the chart. Append a cost-center CSV
after the currency when the journal contains centers. Append
`--references annexes.csv document-types.csv` when chart
settings enable those voucher fields; put the center CSV before that option, or
pass `-` when it is not needed.

The CSV includes cumulative debit and credit, ending balances by side, prior
balances by side, and debit and credit movements for the month.

```csv
account,name,level,currency,debit,credit,debit_balance,credit_balance,prior_debit_balance,prior_credit_balance,month_debit,month_credit
10,Activo,2,MN,100.00,20.00,80.00,0.00,50.00,0.00,50.00,20.00
20,Pasivo,2,MN,0.00,80.00,0.00,80.00,0.00,50.00,0.00,30.00
```

The Typst template accepts `spacing=1` or `spacing=2`; it defaults to `1`, as
the recovered form does. The two-line option doubles vertical cell padding.
The monthly PDF shows the prior balances, movements, ending balances, and
their column totals. SQL selection and legacy pagination remain unverified.
The `balance-comprobacion nivel` command and its PDF use the cumulative
columns through `credit_balance`.

Emit the CTBALA08 trial-balance query with its subtotal choices:

```sh
contable ctbala08 periods.csv states.csv journal.csv accounts.csv rates.csv \
  2024-03 101000 479999 MN 2+3 2 --company-name "Contable S.A.C." \
  > ctbala08.csv
typst compile --root / --input data=ctbala08.csv \
  reports/ctbala08.typ ctbala08.pdf
```

Select an inclusive account range, `MN` or `US`, subtotal mode `none`, `2`,
`3`, `2+3`, or `4`, and line spacing `1` or `2`. The command reuses the
consolidated-month and finalized-voucher checks, then emits account detail or
the selected title-account subtotals in CSV. The report marks parity partial.
Append `--company-name NAME` to print the configured extended company name.
If reference catalogs are supplied without cost centers, pass `-` for the
cost-center path before `--references`.
The separate `explorar` command emits the finalized balance as an account tree
through up to six account levels. It derives each parent from the nearest
shorter title-account code prefix, so the hierarchy and exact legacy query
layout remain unverified.

```sh
contable ctbala08 explorar periods.csv states.csv journal.csv accounts.csv \
  rates.csv 2024-03 MN 10 6 > ctbala08-tree.csv
```

Pass `-` as the root account to include the full tree, or pass a chart account
code to restrict the output to that account and its descendants. The command
uses the same consolidated-month and finalized-voucher checks as the report.

Browse the account tree one level at a time with `consulta`:

```sh
printf '10\n101\n..\nq\n' > cuenta-selections.txt
contable ctbala08 consulta periods.csv states.csv journal.csv accounts.csv \
  rates.csv 2024-03 MN < cuenta-selections.txt > ctbala08-consulta.csv
```

The initial view lists root accounts. Enter a listed account code to open it,
`..` to return to its parent, or `q` to exit. The command reads selections from
standard input, writes prompts and invalid selections to standard error, and
streams each view to standard output as CSV. `record_type` distinguishes
account rows, the selected account, and notices; `view` identifies each
successive screen. Every row marks parity as partial. It uses the same
finalized balances and six-level title-account hierarchy as `explorar`. The
hierarchy and legacy screen layout remain unverified.

Show voucher lines for a selected account:

```sh
contable ctbala08 movimientos periods.csv states.csv journal.csv accounts.csv \
  rates.csv 2024-03 MN 101101 > ctbala08-vouchers.csv
```

The account must exist in the chart. A posting account matches exactly; an `X`
title account matches its code prefix. The command selects vouchers through
the requested month that contain a matching line in the selected currency,
then emits every active line in each selected voucher, including lines in the
other currency. `query_selected_line` identifies the lines that matched the
account and currency. The CSV preserves the source journal columns and marks
parity partial; legacy selection, order, and screen layout remain unverified.

The recovered menu also names CTDOCU11 `Balance de Comprobación`. Its form
shows a balance-month field, `Buscar`, `Consulta`, and `Generar Balance` actions,
and a grid. The `ctdocu11` command accepts the same arguments as the CTBALA08
report above and routes to its CSV and Typst workflow. The recovered form does
not establish the grid query or result contract, so this route does not claim
CTDOCU11 calculation or screen parity.

Emit the recovered CTBAEX08 external trial-balance workpaper:

```sh
contable ctbaex08 periods.csv states.csv journal.csv accounts.csv rates.csv \
  external-accounts.csv 2024-03 MN N 1 > ctbaex08.csv
typst compile --root / --input data=ctbaex08.csv \
  reports/ctbaex08.typ ctbaex08.pdf
```

Select a consolidated month, `MN` or `US`, `S` to net each account's current
month movement into one debit or credit amount or `N` to retain separate debit
and credit amounts, and one- or two-line spacing. Optional cost-center and
reference catalogs use the same arguments as `ctbala08`. The workflow groups
active non-title account balances by the imported `legacy_PCTAEXT` field and
joins those codes to `external-accounts.csv`. It derives opening balances by
subtracting current-month net movement from the shared consolidated ending
balance. CSV and Typst rows mark parity partial: the recovered handler reads
monthly balance accumulators, but its exact month-net calculations and printed
layout have not been compared with populated legacy output.

Use the consolidation snapshot and account/annex catalogs for the CTCOBR80
balance workpaper. Exported CTANAR CSVs remain accepted for migrated datasets.

```sh
contable ctcobr80 run-2024-03/balances.csv accounts.csv annexes.csv \
  2024-03 101000 479999 MN 2+3 2 > ctcobr80.csv
typst compile --root / --input data=ctcobr80.csv \
  reports/ctcobr80.typ ctcobr80.pdf
```

CTCOBR80 selects a month, currency, account range, subtotal option, and line
spacing. The recovered handler scans account/annex rows, excludes title
accounts, and reads the current MN or US balance. A native snapshot must match
the selected month; an empty native snapshot is rejected because its month
cannot be verified. Exported CTANAR has no month field, so the selected month
labels its snapshot without filtering rows. The CSV preserves source row
numbers; prefix subtotals are native interim behavior.
The manual says the workflow is not for general use and gives no TXT record
layout. Compatibility with Cobra TXT, exact subtotal semantics, and printed
layout remain unknown.

## Document and annex balances

List annexes, then query the current balance snapshot for one annex with
CTDOCU19 (manual §8.2.2; recovered form caption
`Saldos por Anexo/Cta - CTDOCU19`):

```sh
contable ctdocu19 listar annexes.csv annex-types.csv > ctdocu19-annexes.csv
contable ctdocu19 saldos run-2024-03/balances.csv accounts.csv annexes.csv codigo \
  > ctdocu19-balances.csv
contable ctdocu19 run-2024-03/balances.csv accounts.csv annexes.csv H H001 \
  > annex-query.csv
```

`listar` emits annex catalog entries sorted by type and code. The query reads
stored current balances. It returns rows for accounts whose chart balance
level is `3`, including rows whose net balance is zero, then emits a bimonetary
total for the selected annex. Native `balances.csv` comes from consolidation
and contains its month; exported CTANAR remains accepted and has no month
field. When a snapshot row has `balance_level` or `AAVNIVEL`, its value must
match the current account chart. A native snapshot includes account/annex groups
with journal details, even if their net balance is zero; groups with no journal
detail are omitted.
The command does not recalculate balances or apply a separate date cutoff.
These commands emit headless CSV; legacy screen layout and comparison with a
populated CONCAR snapshot remain unverified.

The `saldos` mode browses all level-3 balance rows and writes each annex/account
with its current MN and US balances. Native snapshots include zero-net groups
that have journal details; groups without journal details are omitted.
Choose `codigo` or `descripcion` to order rows by annex type plus code or name;
the default recovered form offers both orders. The output ends with a total
across the listed rows. It reads the stored balance fields and does not
recalculate journal movements or apply a date cutoff. The recovered form also
supports deeper interactive navigation; this flat CSV browse does not reproduce
that screen behavior.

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
annex, and document references across MN and US. It omits zero-balance
documents by default; `--cancelados` includes them and labels them `cancelled`.
That label means the document has zero balances in both currencies; it does not
reproduce a separate legacy cancellation state. `saldo-anexo` groups by
account, annex, and the journal currency for accounts with balance level `2` or
`3`. Level `2` balances aggregate journal movements directly by annex. Level
`3` balances aggregate document rows by annex. Each CSV row includes debit,
credit, and the signed net balance. The output headers are:

`pendientes`:

```csv
account,name,annex_type,annex,reference_annex,document_type,document_number,document_date,due_date,document_reference_2_type,document_reference_2_number,document_reference_2_date,mn_debit,mn_credit,mn_balance,us_debit,us_credit,us_balance,status
```

`saldo-anexo`:

```csv
account,name,annex_type,annex,currency,debit,credit,balance
```

The pending reports sum stored MN and US amounts separately without converting
between currencies. The manual does not identify which date controls the
cutoff, and §8.3.1 and §8.3.2 define the `Pendientes` selector differently.
The generic command includes documents with a nonzero balance in either
currency. Its native grouping uses stored document dates and reference fields;
legacy output parity is unverified. The generic Typst report labels its
date-cutoff, exact grouping, and layout parity as partial. The menu-mapped
CTDOCU16 workflow is documented below.

Emit the CTDOCU02 analytical document report from §8.3.1:

```sh
contable ctdocu02 states.csv journal.csv accounts.csv 2024-03-31 \
  120000 479999 pendientes-y-cancelados S - annexes.csv document-types.csv \
  > ctdocu02.csv
typst compile --root / --input data=ctdocu02.csv \
  reports/ctdocu02.typ ctdocu02.pdf
```

The inclusive account range selects balance-level-3 documents. Choose
`pendientes-contable` for nonzero balances, `pendientes-regularizar` for
documents whose balance returns to zero on a later voucher date, `pendientes`
for both groups, or `pendientes-y-cancelados` to include all documents with
activity. `S` includes the reference-annex code; `N` omits it. The report emits
document rows with MN and US debit, credit, and balance columns, plus annex,
account, and grand totals in the same currencies. It sums stored journal
amounts independently and does not convert between currencies. The CSV keeps
provision and cancellation dates separately for MN and US.

The manual defines a regularized document as one cancelled on a date different
from its provision date. This implementation treats the first voucher date
that opens a nonzero document balance as its provision date and the voucher
date that returns it to zero as its cancellation date, separately for MN and
US. It prints both currencies side by side without conversion. Those
interpretations, the legacy selection and arithmetic, cutoff-date semantics,
and printed layout remain unverified.

Emit the CTDOCU16 “Por Anexo - Documento” report from §8.3.2:

```sh
contable ctdocu16 states.csv journal.csv accounts.csv 2024-03-31 \
  120000 479999 pendientes-y-cancelados - annexes.csv document-types.csv \
  > ctdocu16.csv
typst compile --root / --input data=ctdocu16.csv \
  reports/ctdocu16.typ ctdocu16.pdf
```

The command supports the four document selections and an inclusive account
range. It always includes the reference annex. For CTDOCU16, `pendientes`
includes a document when either stored MN or US balance is nonzero; the
regularization selector remains separate. The report presents stored MN and US
balances and subtotals in separate columns. It does not use the voucher's
source-currency marker when selecting converted documents, so original-currency
selection, cutoff-date semantics, and exact printed layout remain unverified.

Filter the CTDOCU03 report by annex type and range for §8.3.3:

```sh
contable ctdocu03 states.csv journal.csv accounts.csv 2024-03-31 \
  120000 479999 pendientes-y-cancelados C A0001 A9999 - \
  annexes.csv document-types.csv > ctdocu03.csv
typst compile --root / --input data=ctdocu03.csv \
  reports/ctdocu03.typ ctdocu03.pdf
```

The command takes the same four document selections as CTDOCU02, plus one
annex type and an inclusive annex range. It emits the matching document rows
and totals by annex, account, and currency. MN and US values appear in separate
columns without conversion. The manual gives the filters but does not specify
cutoff semantics, bimonetary arithmetic, or exact layout. These choices remain
partial.

Emit the CTDOCU04 account statement from §8.4.1:

```sh
contable ctdocu04 journal.csv accounts.csv states.csv cost-centers.csv \
  annexes.csv document-types.csv 2024-01-01 2024-12-31 101000 479999 \
  cuenta-anexo ambas S N A0001 A9999 > ctdocu04.csv
typst compile --root / --input data=ctdocu04.csv \
  reports/ctdocu04.typ ctdocu04.pdf
```

Use `-` for an optional catalog or for either open annex bound. The report
accepts inclusive voucher-date and account ranges, optional annex bounds, the
`cuenta` or `cuenta-anexo` grouping, and `principal`, `movimientos`, or `ambas`
glosa. The first `S|N` flag includes or omits the current UTC print timestamp;
the second selects large or standard format. The report calculates balances
before the start date and carries them into the selected period. MN and US
amounts stay separate. The journal accepts `currency,amount` or
`mn_amount,us_amount` columns. The detail currency label is retained when the
source provides one and is blank when a row has no single currency label. It
reads current journal rows without requiring a period-close state, but omits
`_deleted=true` rows from opening and period balances. The manual does not
define the cutoff field or exact grouping and layout; balance and presentation
parity remain unverified.

Render bimonetary account-annex balances from a consolidation snapshot. Exported
CTANAR CSVs remain accepted for migrated datasets.

```sh
contable ctdocu10 run-2024-03/balances.csv accounts.csv annexes.csv 3 \
  101000 479999 N S > ctdocu10.csv
typst compile --root / --input data=ctdocu10.csv \
  reports/ctdocu10.typ ctdocu10.pdf
```

Use `annexes.csv` from the annex import workflow. Select balance level `2` or
`3`, then an inclusive account range. The first `S|N` flag paginates by
account; the second includes or omits the current UTC print timestamp. The
snapshot supplies prior/current USD and MN balances and annex identities; the
annex table supplies descriptions. The report sorts rows by account and annex
and omits rows whose four balances are all zero. It reads stored balances; it
does not recalculate them. The manual and
recovered code identify the selected levels, account filter, balance fields,
pagination option, and timestamp option. Legacy balance formulas, snapshot
timing, and exact page layout remain unverified.

Build a document-balance snapshot from finalized journal rows through an
inclusive voucher-date cutoff:

```sh
contable ctdocu01 states.csv journal.csv accounts.csv annexes.csv \
  document-types.csv 2025-03-31 > ctdocu01.csv
```

The CSV includes document rows grouped by account, annex, document type, and
number, followed by account-annex and grand totals. MN and US debit and credit
amounts remain separate; each balance is raw debit minus credit. The command
validates finalized voucher hashes and balances before selecting the cutoff.
This native snapshot does not reproduce the legacy accumulator files: the
original amount formulas, date aggregation, and mapping between its generated
tables and CTANAR remain unverified, so the output marks parity partial.

Render account-annex balances in one selected currency from a consolidation
snapshot. Exported CTANAR CSVs remain accepted for migrated datasets.

```sh
contable ctdocu09 run-2024-03/balances.csv accounts.csv annexes.csv MN 3 \
  101000 479999 N S > ctdocu09.csv
typst compile --root / --input data=ctdocu09.csv \
  reports/ctdocu09.typ ctdocu09.pdf
```

Choose `MN` or `US`, balance level `2` or `3`, then an inclusive account
range. The first `S|N` flag paginates by account; the second includes or omits
the current UTC print timestamp. The report uses the selected currency's prior
and current snapshot balances, and derives monthly movement as current minus
prior. It reads the supplied snapshot and does not recalculate it. Native
snapshots are derived by consolidation from finalized journal history. The
recovered handler uses the prior/current fields but
does not establish the movement formula. Snapshot timing, movement arithmetic,
and exact page layout remain unverified.

Render either report CSV as a PDF with Typst:

```sh
typst compile --root / --input data=/tmp/pending.csv \
  --input cutoff=2024-03-31 reports/documentos-pendientes.typ /tmp/pending.pdf
typst compile --root / --input data=/tmp/annex-balances.csv \
  --input cutoff=2024-03-31 reports/saldo-anexo.typ /tmp/annex-balances.pdf
```

The templates preserve CSV row order, show the cutoff date, and handle an
empty report. The pending-document PDF labels zero-balance rows `Cancelado`.

Build the debt-aging report with Table 94 settings:

```sh
contable export cp1252 /data/CTG01.DBF > CTG01.csv
contable tablas-generales emitir CTG01.csv 94 > table-94.csv
contable documentos antiguedad states.csv journal.csv accounts.csv \
  table-94.csv annexes.csv document-types.csv 2024-03-31 cobrar MN ambos \
  - - nombre resumen - > aging.csv
typst compile --root / --input data=aging.csv \
  --input cutoff=2024-03-31 reports/documentos-antiguedad.typ aging.pdf
```

Choose `cobrar` or `pagar`, `MN` or `US`, and `vencidos`, `por-vencer`, or
`ambos`. Table 94 supplies accounts `COB01`–`COB04` and `PAG01`–`PAG04`, plus
the `RVEN` overdue-day ranges and `RPVE` upcoming-day ranges. Annex bounds are
inclusive; use `-` for either open bound. `nombre` sorts by annex name and
`cuenta` sorts by account and document fields. `resumen` adds per-annex totals
for each aging band; `detalle` omits those rows. The final `-` means no
cost-center catalog.

The report uses finalized voucher dates through the cutoff and places each
nonzero document balance in an aging band based on its due date. `ambos` also
shows a `Sin vencimiento` band for balances with no due date. Balances retain
their signed debit-minus-credit values. This does not reproduce the legacy
generated-balance snapshot, convert currency, or match legacy output. The
manual does not specify the precise day-boundary labels or the handling of
documents without a due date; these choices remain partial.

Build the CTVENC02 monthly, quarterly, or annual receivable aging report from
§8.3.8:

```sh
contable ctvenc02 states.csv journal.csv accounts.csv table-94.csv \
  annexes.csv document-types.csv 2024-03-31 MN mensual detalle cliente \
  - - - - ambos - > ctvenc02.csv
typst compile --root / --input data=ctvenc02.csv \
  reports/ctvenc02.typ ctvenc02.pdf
```

The command uses Table 94 `COB01`–`COB04` receivable accounts, selects `MN` or
`US`, and applies inclusive annex bounds. `detalle` lists documents;
`resumen` groups by `cliente`, `cuenta`, or `cuenta-cliente`. `DAYS` is `-` for
period defaults or four comma-separated increasing thresholds. Monthly defaults
to 30/60/90/120 days; quarterly defaults to 90/180/270/360. Annual mode disables
day thresholds and groups documents by due-date month and overdue/upcoming
status, matching the recovered form's 12-period annual path. The year anchor
remains unknown.

The optional tail is `COST_CENTERS|- [vencidos|por-vencer|ambos UPCOMING_DAYS|-]`.
The example uses `- ambos -`: no cost-center catalog, both due-date scopes, and
period-default upcoming bands. Omit the scope tail to retain the original CLI
behavior, which selects `vencidos`. To select a scope, include the cost-center
slot first and use `-` when there is no catalog. Upcoming bands accept the same
four increasing thresholds as overdue bands and default by period.

`vencidos` includes overdue receivable balances and retains undated documents
in a `sin vencimiento` band. `por-vencer` includes documents due on or after the
`AS_OF` date and omits undated documents. `ambos` includes both scopes and the
undated band. The manual offers overdue and upcoming modes, but its exact date
boundary and missing-date behavior have not been compared with a populated
legacy report. The manual fixes the portfolio to receivables and allows direct
day thresholds, but does not define the cutoff date or annual year anchor. The
recovered form sets annual day thresholds to zero and the report path iterates
twelve periods using the due-date field; the month and status grouping follows
that evidence, while its year anchor and printed values remain partial until
compared with populated legacy output. `-` in the optional cost-center
position means no catalog.

Build a pending-documents-by-due-date report from §8.3.6:

```sh
contable export cp1252 /data/CTG01.DBF > CTG01.csv
contable tablas-generales emitir CTG01.csv 94 > table-94.csv
contable documentos por-vencimiento states.csv journal.csv accounts.csv \
  table-94.csv annexes.csv document-types.csv 2024-03-31 cobrar C A000 A999 \
  2024-01-01 2024-03-31 > due-dates.csv
typst compile --root / --input data=due-dates.csv \
  reports/documentos-vencimiento.typ due-dates.pdf
```

The command selects `cobrar` or `pagar`, an annex type (`-` for all),
inclusive annex bounds (`-` for either open end), and inclusive due-date
bounds. It reports all journal currencies as separate document balances. The
explicit `AS_OF` date limits finalized voucher dates; this is a native control
because §8.3.6 does not specify an accounting cutoff. The command uses Table
94's `COB01`–`COB04` or `PAG01`–`PAG04` accounts to map the portfolio. The manual
does not state that mapping in §8.3.6. It also describes a date range but does
not name the date field; this implementation applies it to the due date based
on the report title. Those choices and the resulting amounts remain partial
until compared with a populated legacy report.

The SQL menu's `CTDOCU08` entry uses the same “Pendientes por Vencimiento”
title and report:

```sh
contable ctdocu08 states.csv journal.csv accounts.csv table-94.csv \
  annexes.csv document-types.csv 2024-03-31 cobrar C A000 A999 \
  2024-01-01 2024-03-31 > due-dates.csv
```

The route uses the same §8.3.6 CSV and Typst workflow. Its accounting cutoff,
due-date interpretation, and Table 94 portfolio mapping remain partial as
described above.

Build the §8.4.6 account statement by document:

```sh
contable estado-cuenta documento states.csv journal.csv accounts.csv \
  annexes.csv document-types.csv FA 000123 FA 000123 120101 120101 \
  A1 A1 2025-01-01 2025-02-28 principal S S > statement.csv
typst compile --root / --input data=statement.csv \
  reports/estado-cuenta-documento.typ statement.pdf
```

The document bounds are pairs of Table 06 type and document number. Codes and
numbers keep their text form, including leading zeroes. The account bounds
select an inclusive chart range and compare account codes as text. Every
posting account in that range must use the same nonempty annex type. Annex
bounds are inclusive and compare codes as text; use `-` for an open bound. The
date bounds are inclusive voucher dates, a native choice because the manual
does not identify the date field.

`principal` prints the voucher description; `movimiento` prints the journal's
`memo` or `glosa`. The first `S|N` flag includes annex columns in the PDF; the
second adds debit and credit totals per document and currency. CSV details
always retain annex codes and names. Hash validation uses raw finalized voucher
rows; report details and totals omit `_deleted=true` rows. The report also omits
pending vouchers and keeps MN and US amounts separate without conversion. It
groups by document type and number,
then orders movements by voucher date, account, annex, subjournal, and voucher.
Selection and printed layout remain unverified against a populated legacy
result.

The SQL menu names this report `CTANAC01`. Use the same selection through its
legacy module route:

```sh
contable ctanac01 STATES JOURNAL ACCOUNTS ANNEXES DOCUMENT_TYPES \
  DOC_TYPE_START DOC_NUMBER_START DOC_TYPE_END DOC_NUMBER_END \
  ACCOUNT_START ACCOUNT_END ANNEX_START|- ANNEX_END|- \
  DATE_START DATE_END principal|movimiento S|N S|N
```

Build the §8.4.4 account statement by annex in one currency:

```sh
contable estado-cuenta anexo states.csv journal.csv accounts.csv annexes.csv \
  MN C A1 A9 2025-01-01 2025-12-31 principal > annex-statement-mn.csv
typst compile --root / --input data=annex-statement-mn.csv \
  reports/ctanac03.typ annex-statement-mn.pdf
```

Select `MN` or `US`, an annex type, inclusive annex bounds, inclusive voucher
date bounds, and the principal or movement glosa. The report validates hashes
against raw finalized voucher rows, then omits `_deleted=true` rows from
movement grouping. It keeps the selected currency's debit and credit amounts,
reports account and annex totals, and does not convert currency. Applying the
selected currency to journal detail and using voucher date are native choices
until checked against a populated §8.4.4 result. Legacy calculations and
printed layout remain unverified.

The SQL menu's `CTDOCU05` entry has the same “Por Anexo-Cuenta” title. Use its
legacy command name with the same CSV inputs and selection:

```sh
contable ctdocu05 states.csv journal.csv accounts.csv annexes.csv MN C A1 A9 \
  2025-01-01 2025-12-31 principal > annex-statement-mn.csv
```

This route uses the same §8.4.4 workpaper and Typst report. Its SQL query,
collation, and populated-result parity remain unverified.

Build the §8.4.5 bimonetary account statement by annex:

```sh
contable estado-cuenta anexo-bimoneda states.csv journal.csv accounts.csv \
  annexes.csv C A1 A9 2025-01-01 2025-12-31 principal > annex-statement.csv
typst compile --root / --input data=annex-statement.csv \
  reports/ctanac03.typ annex-statement.pdf
```

The annex type selects the account group and Table 07 annex names. Annex bounds
are inclusive text codes; use `-` for an open bound. Date bounds are inclusive
voucher dates. `principal` prints the voucher description; `movimiento` prints
the journal memo or glosa. The report validates hashes against raw finalized
voucher rows, then omits `_deleted=true` rows from detail. It groups by annex
and account and prints account and annex totals with MN and US amounts in
separate debit and credit columns. It accepts `currency,amount` and
`mn_amount,us_amount` journal schemas and does not convert currencies. Legacy
filters and printed layout remain partial
until compared with a populated CTANAC03 result.

Emit the CTANAC02 statement by annex, cost center, and account:

```sh
contable export cp1252 /data/CTG01.DBF > CTG.csv
contable tablas-generales emitir CTG.csv 04 > cost-titles.csv
contable ctanac02 states.csv journal.csv accounts.csv annexes.csv \
  cost-centers.csv cost-titles.csv C A0001 01 010 019 60000 69999 \
  2025-01-01 2025-12-31 principal > ctanac02.csv
typst compile --root / --input data=ctanac02.csv \
  reports/ctanac02.typ ctanac02.pdf
```

The command selects one annex, a Table 04 cost title, inclusive cost-center
and account ranges, voucher dates, and principal or movement glosa. It includes
finalized hash-verified vouchers with the selected annex type and omits
`_deleted=true` rows from report totals. It accepts `currency,amount` and
`mn_amount,us_amount` journal schemas. Debits are positive and credits negative
in separate MN and US amount columns. Rows sort by annex, cost center, account,
document date, voucher, and detail sequence;
the report shows account, center, and grand totals. Voucher date controls the
range while document date appears in the detail, following the recovered
CTANAC02 handler. Journal and status rows match by date, subjournal, and
voucher. A pair can have only one date within an accounting year; the same
pair may identify separate vouchers in different years. Recovered code does
not show how the Table 04 title selects
center codes, so this command validates and displays the title while filtering
the entered center range. Amount mapping, subtotal rules, and printed layout
remain partial pending comparison with populated legacy output (manual
§8.4.7, p.407).

Emit the §8.4.8 account statement by balance level:

```sh
contable ctdocu18 states.csv journal.csv accounts.csv cost-centers.csv \
  2 101000 129999 2025-01-01 2025-12-31 principal chico N N \
  > ctdocu18.csv
typst compile --root / --input data=ctdocu18.csv \
  reports/ctdocu18.typ ctdocu18.pdf
```

Select balance level `2` or `3`, inclusive account and voucher-date ranges,
principal or movement glosa, the small or large form, and whether to paginate
by account or print the current UTC date and time. Use `-` for the states file
when selecting movement glosa or for the cost-center catalog when the journal
has no cost-center entries. The journal accepts `currency,amount` or
`mn_amount,us_amount` columns. The report omits `_deleted=true` rows from
opening and movement balances, which keep MN and US separate. Voucher-date
selection, balance calculations, paper size, and exact printed layout remain
unverified against legacy output.

Emit a native §12.14.3 balance-by-project workpaper with CTDOCU26:

```sh
contable ctdocu26 journal.csv accounts.csv annexes.csv cost-centers.csv \
  referencia 2025-01-01 2025-12-31 MN > ctdocu26.csv
typst compile --root / --input data=ctdocu26.csv \
  reports/ctdocu26.typ ctdocu26.pdf
```

Choose `anexo` or `referencia` to identify the project from the account's
configured primary or reference annex; the chosen column must exist in the
journal. Choose an inclusive voucher-date range and `MN` or `US`. Use `-` for
an unavailable annex name or cost-center catalog. The report groups by
project, account, and cost center. It shows opening debit/credit balances,
period debit/credit activity, and ending debit/credit balances. Opening
includes active journal rows before the selected start date. The period
includes both selected dates. The calculation uses debit minus credit and
checks voucher balance; `_deleted=true` rows are omitted. An optional annex
catalog adds project names.

The manual gives only the report title. Recovered CTDOCU26 code shows a
currency selector, a month or date range, the `DFECCOM2` date field, and
beginning/ending columns, but it does not establish which annex field is the
project, status selection, sign calculation, or grouping formula. This native
workpaper therefore requires the project field explicitly and uses voucher
date with debit-minus-credit balances. The CSV and Typst report mark parity
partial; those choices and the legacy layout remain unverified.

Emit the §8.4.9 columnar annex/account balance report:

```sh
contable ctanac04 run-2024-03/balances.csv accounts.csv annexes.csv \
  C A000 A999 101000 129999 BIM > ctanac04.csv
typst compile --root / --input data=ctanac04.csv \
  reports/ctanac04.typ ctanac04.pdf
```

Select an annex type, inclusive annex and account ranges, and `MN`, `US`, or
`BIM`. The report shows each selected account as a column; `BIM` adds separate
MN and US columns for each account. It reads current balances from the stored
snapshot and does not recalculate them from journal entries. Exported CTANAR
CSVs remain accepted for migrated datasets. The manual
describes an Excel report but does not specify its accumulator cut, balance
field mapping, or printed layout. These choices remain partial pending a
populated legacy comparison.

Emit the §8.4.10 account statement for configured automatic accounts:

```sh
contable ctanac05 states.csv journal.csv accounts.csv annexes.csv \
  C A000 A999 2025-01-01 2025-12-31 principal > ctanac05.csv
typst compile --root / --input data=ctanac05.csv \
  reports/ctanac05.typ ctanac05.pdf
```

Select an annex type, inclusive annex bounds, voucher-date bounds, and
`principal` or `movimiento` glosa. Use `-` for an open annex bound. The report
keeps MN and US debit, credit, and running balances separate. It includes
finalized vouchers and validates their hashes. Account rows come from the
chart's `debit_destination` and `credit_destination` fields for source accounts
with the selected annex type; each destination must use that annex type. The
transfer table is not read. The recovered handler starts MN and US running
balances at zero for the selected range, adds debits, subtracts credits, and
resets the balance for each account before accumulating annex totals. It sorts
by annex, account, and voucher date.

The manual's parameter reference is inconsistent across revisions. Section
8.4.10 in v2.2 says the report requires "Reporte adicional en análisis de
Cuenta". Section 12.15, on a page labeled v2.0, maps that parameter to CTDOCU06.
The recovered CTANAC05 click handler shows no visible parameter check. This CLI
runs the report directly and does not enforce that unresolved menu setting.
The manual does not specify the printed layout, and no populated legacy output
is available here for comparison, so the report remains partial.

Build the §8.4.11 statement by reference annex:

```sh
contable ctanre01 states.csv journal.csv accounts.csv annexes.csv \
  C A1 A9 2025-01-01 2025-12-31 120101 129999 > ctanre01.csv
typst compile --root . --input data=ctanre01.csv \
  reports/ctanre01.typ ctanre01.pdf
```

The command selects a reference-annex type, inclusive annex and account
ranges, and inclusive voucher dates. The type must match the account's
`reference_annex_type`. The recovered handler indexes by reference-annex type,
reference-annex code, and voucher date. Contable groups details by reference
annex and account, then orders voucher dates within each group. It reads the
journal's `cost_center` and `memo` or `glosa` fields; the recovered form has no
glosa selector, so movement glosa is a native choice. The command checks hashes
against raw finalized rows, omits `_deleted=true` rows from detail, and omits
pending vouchers. It writes MN and US amounts separately, account subtotals,
and debit-minus-credit running balances. The manual does not define these
status and balance rules. The CSV
and Typst report mark parity partial because the opening balance, exact sort,
calculations, and printed layout have not been compared with populated legacy
output. Journal rows may use `currency,amount` or `mn_amount,us_amount`; a
bimonetary row can have no single `currency` label in the output CSV.

Build the §8.4.12 annual reference-annex/cost-center/account workpaper:

```sh
contable ctanre02 states.csv journal.csv accounts.csv annexes.csv centers.csv \
  C A1 A9 001 999 120101 129999 2025-01-01 2025-12-31 MN anual > ctanre02.csv
typst compile --root . --input data=ctanre02.csv reports/ctanre02.typ ctanre02.pdf
```

The command selects a configured reference-annex type and inclusive annex,
cost-center, account, and voucher-date ranges. Use `-` for an open code bound.
It selects one currency and either `anual` or `acumulado`. Contable currently
interprets `anual` as the selected date range with monthly totals, and
`acumulado` as January 1 through the ending date. It checks hashes against raw
finalized rows, omits `_deleted=true` rows from report totals, filters out title
accounts, and groups movements by reference annex, cost center, and account.
Detail rows include the regular annex as well as the reference annex. The CSV
reports movement amounts and
balances that start at zero within each group.

The manual describes a selected month and annual/accumulated output; the
recovered form exposes date and account bounds. The exact mode formulas,
opening balances, order, and printed layout remain unknown. The CSV and Typst
report mark parity partial until populated legacy output can be compared.

Build the §8.4.16 wide reference-annex statement:

```sh
contable ctanre03 states.csv journal.csv accounts.csv annexes.csv \
  C A1 A9 2025-01-01 2025-12-31 120101 129999 movimiento > ctanre03.csv
typst compile --root . --input data=ctanre03.csv \
  reports/ctanre03.typ ctanre03.pdf
```

Select the reference-annex type, inclusive annex and account ranges, inclusive
voucher-date range, and `principal` or `movimiento` glosa. The account's
`reference_annex_type` must match the selected type. Principal glosa comes from
`description` in `states.csv`; movement glosa comes from journal `memo` or
`glosa`. The report carries annex, document, and cost-center fields when the
journal supplies them. Hash checks use raw finalized rows; report totals omit
`_deleted=true` rows. The report keeps MN and US debit and credit amounts
separate, without a net balance. The journal accepts `currency,amount` or
`mn_amount,us_amount` columns.

The manual says this format shows charges and credits instead of a net total.
The recovered CTANRE03 handler indexes by reference-annex type, annex, and
voucher date; its printed heading includes account, voucher date, annex,
document, cost center, glosa, and MN/US debit and credit columns. Contable
groups selected rows by reference annex and account, then adds subtotals.
Those totals, ordering, and exact Typst layout have not been compared with
populated legacy output, so parity remains partial.

Emit the §8.4.13 daily-balance account statement:

```sh
contable ctdocu21 states.csv journal.csv accounts.csv annexes.csv \
  120101 S A0001 A0999 2025-01-01 2025-12-31 ambas S \
  > ctdocu21.csv
typst compile --root / --input data=ctdocu21.csv \
  reports/ctdocu21.typ ctdocu21.pdf
```

Select one account, optionally select an inclusive annex range, choose voucher
dates, choose principal, movement, or both glosas, and include the UTC print
time if needed. Use `N - -` to include every annex. The report carries
finalized movements before the selected date range into each annex opening
balance and keeps MN and US running balances separate. `states.csv` needs
`status` and `finalized_hash`; principal glosa also needs `description`.
Movement glosa uses `memo` or `glosa` from the journal. The report omits
`_deleted=true` rows from opening and movement balances. Glosa mapping, balance
signs, annex ordering, and printed layout remain partial pending populated
legacy output (manual §8.4.13, pp.414–415).

Build the §8.4.14 general annex-account statement:

```sh
contable ctanac06 states.csv journal.csv accounts.csv annexes.csv \
  A1 A9 2025-01-01 2025-12-31 principal > ctanac06.csv
typst compile --root . --input data=ctanac06.csv \
  reports/ctanac06.typ ctanac06.pdf
```

The command selects inclusive annex and voucher-date ranges, plus principal or
movement glosa. It uses the regular `annex` field and the annex type assigned to
each account. The recovered CTANAC06 form is captioned “Estado Cuenta por
Anexo /Cuenta”; its index orders rows by annex, account, and voucher date. The
manual maps the general annex-account statement to §8.4.14, while §8.4.11 is a
separate reference-annex workflow handled by CTANRE01.

Hash checks use raw finalized rows; the workpaper omits `_deleted=true` rows
and pending vouchers from movement totals. It writes native MN and US
movements, account subtotals, and debit-minus-credit running balances
initialized at zero within the selected date range. The manual does not specify
opening balances, balance formulas, or the printed layout. Those native choices
and the added document fields remain
partial until compared with a populated legacy result.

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
contable tipo-cambio crear > rates.csv
contable tipo-cambio agregar rates.csv 2024-02-29 US 3.7123456 3.7600000 > rates-new.csv
contable tipo-cambio modificar rates-new.csv 2024-02-29 US 3.72 3.77 > rates-updated.csv
contable tipo-cambio eliminar rates-updated.csv 2024-02-29 US > rates-deleted.csv
contable tipo-cambio consultar rates-new.csv 2024-02-29 US
contable tipo-cambio emitir rates-new.csv 2024-02-29
contable tipo-cambio resolver M rates-new.csv 2024-02-29 US
contable tipo-cambio resolver F rates-new.csv 2024-02-29 US 2024-02-28 sell
contable tipo-cambio resolver C 2024-02-29 US 3.74
```

Import the legacy CTCAMB table and use its maintenance module name:

```sh
contable export cp1252 /data/CTCAMB.DBF > CTCAMB.csv
contable ctcamb01 importar CTCAMB.csv 20 --legacy-out CTCAMB-legacy.csv \
  > rates.csv
contable ctcamb01 agregar rates.csv 2024-02-29 US 3.7123456 3.7600000 \
  > rates-new.csv
```

The importer maps active `XCODMON`, `XFECCAM`, `XMEIMP`, and `XMEIMP2` fields
to `currency`, `date`, `buy`, and `sell`. It parses `XFECCAM` as `YYMMDD` and
requires a two-digit century prefix such as `20`; it does not infer the
century. It skips deleted rows, rejects duplicate date/currency keys, and
validates the mapped values using the shared rate rules. The normalized rate
CSV does not retain `XMNIMP`, `XMNIMP2`, or `XDATE`. Add `--legacy-out` to
write a separate CSV with every source record, including deleted rows, the
source record position, and the raw `XCODMON`, `XFECCAM`, `XMEIMP`, `XMNIMP`,
`XMEIMP2`, `XMNIMP2`, and `XDATE` values. The sidecar requires a new file path
and does not assign behavior to those source-only fields. The SQL menu's
CTCAMB01 path also supports the same create, add, modify, delete, lookup, and
date report commands as `tipo-cambio`.

Apply one currency across an inclusive date range in one month with the CTCAMB02 workflow:

```sh
contable ctcamb02 aplicar rates.csv US 2024-02-01 2024-02-29 > rates-feb.csv
```

The command writes one rate for every calendar date in that month. It uses that
date's catalog rate when present and otherwise carries forward the latest
earlier rate. Existing selected-currency rows in the range are updated, missing
dates are added, and other currencies are preserved. A selected currency must
have a rate on or before the range's first day. The legacy form excludes `UZ`
closing rates, which this command also rejects. Input and output must be
different files. The old helper fetched SUNAT's monthly HTML page; this
offline workflow does not perform web requests or reproduce its service
messages. SQL persistence and populated-result parity remain unverified.

Emit the CTCAMB03 report for one date as CSV and PDF. Add a currency code to
filter the report to that currency:

```sh
contable ctcamb03 rates.csv 2024-02-29 > rates-on-date.csv
contable ctcamb03 rates.csv 2024-02-29 US > rates-us-on-date.csv
typst compile --root . --input data=rates-on-date.csv \
  reports/ctcamb03.typ rates-on-date.pdf
typst compile --root . --input data=rates-us-on-date.csv \
  reports/ctcamb03.typ rates-us-on-date.pdf
```

The command selects rates for the exact date and sorts them by currency. The
recovered form also has a currency selector. If `CURRENCY` is omitted, the
command returns all currencies. The Typst report shows currency and buy/sell
rates. The manual describes a date-specific report with print, screen, and
save-as destinations (§4.4.2, p.67). The PDF replaces those destinations;
exact columns, SQL selection, sort order, and printed layout remain unverified.

`crear` writes the empty catalog header. Rates are positive decimals with up
to seven fractional digits. Each date and currency pair is unique. The commands
add, modify, delete, or look up one pair and write CSV to standard output. Keep
output in a different file from the
input. `US` stores a daily rate. `UZ` stores a closing rate and must use the
last day of the month. A rate for the first day of each month is required for
month-end close, and consolidation checks for it before recording period state.
`resolver` emits the rate selected by Table 17: `M` selects `buy`, `V` selects
`sell`, `F` selects `buy` or `sell` for the supplied rate date, and `C` reports
the supplied special rate. It selects a rate only; voucher amounts are not
converted. `emitir` prints each rate for the requested date in currency order.
It can filter to one currency. It fails when the selection has no rates.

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

The same selected-sequence output is available through the recovered CTCIER02
menu name:

```sh
contable ctcier02 emitir closing.csv 001 > closing-001.csv
```

This emits the native CSV sequence. Manual §4.7.2 describes the legacy entry
selector, one/two-line spacing, screen, print, and save-as outputs; those
selection and layout details remain unverified.

The same maintenance workflow is available under the recovered menu name
`ctcier01`. It exposes add, modify, delete, list, substring search, and
single-sequence consultation through the public CLI:

```sh
contable ctcier01 agregar closing.csv accounts.csv \
  001 01 "Transferir ventas" 001 T 70X 801101 > closing-new.csv
contable ctcier01 buscar closing-new.csv 801101
contable ctcier01 consultar closing-new.csv 001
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
tables and ignores logically deleted rows. It preserves a header without active
details as a sequence-only row with rule `00` and blank operation/account
fields. Rule `00` is reserved for this row and cannot contain posting details.
CTMOVI25 treats it as a configured sequence when checking that its voucher was
posted; CTMOVI99 does not generate a posting from it. Choose `cp1252` or `cp850`
for legacy text. Add an accounts CSV to validate source and target references.
Without one, the importer preserves source rules even when the current chart
does not contain those accounts.
`listar` adds a one-based `row` column. Use that row for modify and delete.
Use rule `00` with `-` for operation, account, and target to add or modify a
sequence that has no detail rules:

```sh
contable asientos-cierre agregar closing.csv accounts.csv \
  013 00 "Asiento manual" 013 - - - > closing-new.csv
```

`emitir` writes the rule rows for one selected sequence without the maintenance
row number. It fails when the sequence does not exist. For a header-only
sequence, it emits its voucher and description without detail rows. Render the
selected sequence as a Typst PDF. The `spacing` input accepts the manual's
values `1` and `2`:

```sh
contable asientos-cierre emitir closing-new.csv 001 > closing-001.csv
typst compile --root --input data=closing-001.csv --input spacing=2 \
  reports/tabla-cierre.typ closing-001.pdf
```

The template labels each operation and maps `spacing=1` or `spacing=2` to
compact or expanded row padding. The manual does not provide recoverable layout
details, so legacy visual parity is unverified.
The maintenance and report commands write CSV to standard output and leave
their inputs unchanged.

Generate and register one closing sequence in one operation after its required
consolidation or preview. The command writes new journal and pending-state CSVs
only when the generated sequence passes the closing and voucher checks:

```sh
contable asientos-cierre generar-registrar \
  periods.csv states.csv journal.csv accounts.csv rates.csv closing.csv \
  2024-12 002 journal-next.csv states-next.csv subjournals.csv
```

Pass `COST_CENTERS|-` before `--references ANNEXES DOCUMENT_TYPES` when those
catalogs were used for consolidation. Sequence `017` also accepts repeated
`--opening-entry NEXT_YEAR_JOURNAL DATE SUBJOURNAL VOUCHER` options. An omitted
`X` sequence returns without writing outputs. Consolidate each registered
voucher before generating the next sequence. For a reviewable CSV template,
keep generation and registration as separate commands:

```sh
contable ctmovi99 generar \
  periods.csv states.csv journal.csv accounts.csv rates.csv closing.csv \
  2024-12 002 > closing-voucher.csv

contable asientos-cierre registrar-generado \
  periods.csv states.csv journal.csv closing-voucher.csv accounts.csv rates.csv \
  closing.csv 2024-12 002 journal-new.csv states-new.csv subjournals.csv
```

The generator requires P/D consolidation for each month from January through
December and verifies finalized voucher hashes for every month with voucher
data. It reads active journal rows in the selected calendar year, ignoring rows
marked `_deleted=true`. It accepts `currency,amount` rows or bimonetary
`mn_amount,us_amount` rows. It sets the template date to December 31, uses
subjournal `99`, and uses the voucher number from the selected sequence. `S`
reverses the matched source balances. `T` reverses each matched source balance
and posts the same signed amount to its target. Account patterns ending in `X`
match account prefixes. MN and US balances are calculated and checked
independently. The template retains the journal's other detail fields, grouping
by account and those fields. `X` operation sequences are omissions and do not
produce a voucher template.
Manual §5.14.4 requires closing sequences 013 and 014 to be entered manually;
the generator rejects those non-omitted sequence numbers. If either sequence is
configured as `X`, it returns successfully without emitting a voucher template,
matching the closing-table instruction to omit that sequence.

The manual requires configured closing sequences in order and a consolidation
after each registered voucher. Before generating a non-omitted sequence, the
command requires every earlier non-omitted configured voucher to exist in
December subjournal `99`, and rejects backfilling when a later configured
voucher is already present. Its normal consolidation checks also require
finalized voucher hashes. Each consolidation records a SHA-256 fingerprint of
the states, journal, chart, rates, and optional cost-center, annex, and
document-type catalogs it checked.
For sequences `001`–`012`, the generator requires a December preview whose
fingerprint matches those current inputs. Register and finalize each generated
voucher in `001`–`012`, then run preview consolidation before generating the
next sequence. The generator checks that preview before sequences `002`–`012`.
The guarded generated-registration command repeats the generation checks and
requires the supplied voucher CSV to match the current generated sequence.
For an omitted `X` sequence, registration returns without reading the voucher
path or changing the journal or state files.
Generic voucher add, modify, and registration commands reject December
subjournal `99` vouchers. Register generated closing vouchers through this
guarded command.

Manual entries `013` and `014` use the guarded command:

```sh
contable asientos-cierre registrar-manual \
  periods.csv states.csv journal.csv manual-013.csv accounts.csv rates.csv \
  closing.csv 013 journal-new.csv states-new.csv subjournals.csv
```

For sequence `013`, this command checks finalized December vouchers, requires
each earlier configured non-omitted voucher, and requires the current December
preview fingerprint to match those input files before it registers the manual
voucher. Sequence `014` requires sequence `013` and all other earlier
non-omitted configured vouchers; if `013` is omitted, `014` also requires a
fresh preview. Otherwise `014` does not require a new preview because the
manual places both manual entries after the preview following `012`. The
command checks that each detail row uses the configured voucher number, the
December date, and subjournal `99`.

Sequences `015` and `016` require December to remain in preview status, but do
not check its fingerprint. The manual places these generated entries after
manual entries `013` and `014` and before the definitive consolidation, without
requiring another preview between them. The normal sequence checks still
require earlier non-omitted vouchers. Pass the same optional cost-center,
annex, and document-type catalogs to the generator that were used for the
preview.
Sequence `017` follows the manual's year-end order: consolidate
December definitively, generate the next year's opening entry, reopen December
to the November boundary, generate `017`, then consolidate December
definitively again. For `017`, the command requires a recorded December
reopening, verifies finalized vouchers and references through November, and
separately verifies December vouchers and references without requiring December
to remain consolidated. It repeats the December balance check and rejects any
nonzero balance from account `60` onward before generating the final close. It
also requires the registered opening voucher
identity from the next-year journal. Give one `--opening-entry` option for each
registered opening voucher; this supports either one bimonetary voucher or the
separately numbered MN and US vouchers. Each identity includes its exact date,
subjournal, and voucher number. The date must fall in the next fiscal year, and
the subjournal must be `00` in January or `92` in another month. The command
confirms that each identity has an active journal row; it does not infer which
voucher is the opening entry or compare its amounts with the prior-year
balances. Other sequences require December to be consolidated.
The command does not update journal, state, or consolidation files.

For example, verify a January opening voucher before generating sequence 017:

```sh
contable ctmovi99 generar \
  periods.csv states.csv journal-2024.csv accounts.csv rates.csv closing.csv \
  2024-12 017 --opening-entry journal-2025.csv 2025-01-01 00 00001 \
  > closing-017.csv
```

Repeat `--opening-entry journal-2025.csv DATE SUBJOURNAL VOUCHER` when the
opening was registered as separate currency vouchers. Deleted rows do not
satisfy the check. Registration repeats the current generation checks and
requires the same opening-entry identities:

```sh
contable asientos-cierre registrar-generado \
  periods.csv states.csv journal-2024.csv closing-017.csv accounts.csv rates.csv \
  closing.csv 2024-12 017 journal-new.csv states-new.csv subjournals.csv \
  --opening-entry journal-2025.csv 2025-01-01 00 00001
```

After definitive consolidation in December, check that the profit-and-loss
accounts are zero in both currencies, as required by manual step 7:

```sh
contable asientos-cierre verificar-saldos \
  periods.csv states.csv journal.csv accounts.csv rates.csv 2024-12 \
  > closing-balance-errors.csv
```

The command requires December to be definitively consolidated and validates
finalized vouchers through that month. It emits only accounts from code `60`
onward with nonzero MN or US balances and exits with an error when any remain;
a header-only CSV means the check passed. The manual's later definitive
consolidation can use the same check after voucher 017.
Its reversal and target-account calculation is a native rule: the manual does
not specify generated-line ordering, aggregation across detail dimensions, or
target metadata handling, and no populated legacy journal is available for
comparison. Legacy output parity remains unverified.

Import the Table 55 settings for exchange-difference regularization and build
the first-stage candidate file after consolidating the selected month:

```sh
contable asientos-diferencia-cambio importar CTG.csv > exchange-difference-parameters.csv
```

Create an empty file instead when setting up a new configuration:

```sh
contable asientos-diferencia-cambio crear > exchange-difference-parameters.csv
```

Maintain the configuration and then build candidates:

```sh
contable asientos-diferencia-cambio agregar exchange-difference-parameters.csv CTA01 601 "Foreign exchange expense" > exchange-difference-parameters.next.csv && mv exchange-difference-parameters.next.csv exchange-difference-parameters.csv
contable asientos-diferencia-cambio consultar exchange-difference-parameters.csv CTA01
contable asientos-diferencia-cambio modificar exchange-difference-parameters.csv CTA01 601 "Foreign exchange expense" > exchange-difference-parameters.next.csv && mv exchange-difference-parameters.next.csv exchange-difference-parameters.csv
contable asientos-diferencia-cambio eliminar exchange-difference-parameters.csv CTA01 > exchange-difference-parameters.next.csv && mv exchange-difference-parameters.next.csv exchange-difference-parameters.csv
contable asientos-diferencia-cambio listar exchange-difference-parameters.csv
contable asientos-diferencia-cambio generar-diferencia \
  periods.csv states.csv journal.csv accounts.csv rates.csv \
  exchange-difference-parameters.csv 2024-03 > exchange-difference-candidates.csv
```

The SQL menu name `CTREGU01` exposes the same operation as
`contable ctregu01 generar-diferencia` with the same arguments.

`crear` writes an empty parameter CSV. `agregar`, `modificar`, and `eliminar`
read the current file and write the complete replacement CSV to standard
output. Write that output to a separate file and replace the original only
after the command succeeds; redirecting to the input path truncates it before
the command can read it. `consultar` emits one key and `listar` emits all keys.
Keys are `CTA01` through `CTA99` for configured accounts, `XGA` for the gain
account, `XGP` for the loss account, and `SUB` for subjournal 55. Account keys
require a 1–8 digit account code and a nonempty description. `SUB` must have
value `55` and a nonempty description. The parameter file can remain
incomplete during maintenance; candidate generation checks that the required
settings exist.

Apply the `exchange_regularization_55` account entries from a CTUTIL50 plan:

```sh
contable asientos-diferencia-cambio aplicar-equivalencias \
  exchange-difference-parameters.csv parameter-updates.csv \
  pcge-equivalences.csv source-accounts.csv target-accounts.csv \
  > exchange-difference-parameters-pcge.csv
```

Use the Table 55 key as `record_key` and `value` as `parameter_field` for
`CTAxx`, `XGA`, or `XGP`; `SUB` is not an account setting. The command checks
the current source account and CTUTIL22 map, then validates all configured
Table 55 accounts against the target chart. It skips other plan groups and
leaves the input unchanged. The normalized fields do not verify the legacy
CTUTIL50 Table 55 mapping.

The importer keeps active Table 55 account, subjournal, gain, and loss settings.
Candidate generation requires the configured subjournal 55 and valid posting
accounts. It verifies consolidated months, finalized voucher hashes, balances,
and required exchange rates. Deleted journal rows do not contribute to
candidate balances; finalized voucher hashes still cover their raw details. It
groups selected accounts at their configured
balance level and lists rows whose chart reference currency has a zero balance
while the other currency has a nonzero balance. It accepts journal rows with
either `currency,amount` or `mn_amount,us_amount` columns. Review the resulting
CSV before building a voucher template.

Consult or remove one regularization candidate by the legacy key fields:

```sh
contable ctregu02 consultar exchange-difference-candidates.csv \
  601 000123 F001 000045 > selected-candidate.csv
contable ctregu02 eliminar exchange-difference-candidates.csv \
  601 000123 F001 000045 > exchange-difference-candidates.next.csv && \
  mv exchange-difference-candidates.next.csv exchange-difference-candidates.csv
```

The key is account, annex, document type, and document number, matching the
recovered CTREGU02 index. `consultar` emits the matching candidate row with the
full native CSV schema. `eliminar` emits the remaining candidates without
changing its input. Redirect deletion output to a separate file; replace the
input only after the command succeeds. Both commands fail when the key matches
zero or multiple rows. The native candidate schema does not preserve every
field shown by the legacy grid, so this workflow does not claim exact screen
parity.

Print the generated regularization documents for an inclusive account range
with the recovered CTREGU03 options:

```sh
contable ctregu03 emitir exchange-difference-candidates.csv \
  exchange-difference-vouchers 2024-03 120000 129999 1 N \
  > exchange-difference-report.csv
typst compile --root / \
  --input data=/data/exchange-difference-report.csv \
  --input month=2024-03 --input line-spacing=1 --input detailed=N \
  reports/ctregu03.typ /data/exchange-difference-report.pdf
```

Manual §5.14.2 p.180 describes this optional print step. The voucher directory
is the output from `ctregu04 generar-asientos`. CTREGU03
matches each selected candidate to its generated subjournal 55 source detail,
checks the month-specific voucher number, and emits MN/US debit and credit
totals. The inclusive account range, line spacing (`1` or `2`), and accounting
detail option (`S` or `N`) come from `frmCTREGU03` in the recovered VB6 dump
(`decompiled.vb:130578–131500`). Use the same month and candidate file used to
create the voucher directory. The CSV and Typst report carry a partial-parity
marker; SQL selection, legacy report layout, and a populated legacy comparison
remain unverified.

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

Generate one registration file for each candidate currency:

```sh
contable ctregu04 generar-asientos \
  exchange-difference-candidates.csv journal.csv accounts.csv \
  exchange-difference-parameters.csv 2024-03-31 \
  exchange-difference-vouchers > exchange-difference-vouchers.csv
```

The output directory must not exist. The command writes `MM0001-us.csv` for US
residuals and `MM0002-mn.csv` for MN residuals, omitting a currency with no
candidates. Its manifest lists the currency, voucher number, and file path. The
selected date supplies the voucher date. This command leaves registration to
the standard `contable comprobantes registrar` workflow. Register the second
voucher using the journal and state files produced by the first registration.
The `generar-asiento` command remains available when a single currency is
selected explicitly.

To generate and register every candidate currency in one operation, use:

```sh
contable ctregu04 generar-registrar \
  exchange-difference-candidates.csv periods.csv states.csv journal.csv \
  accounts.csv exchange-difference-parameters.csv subjournals.csv \
  2024-03-31 journal.next.csv states.next.csv \
  cost-centers.csv annexes.csv document-types.csv areas.csv \
  > exchange-difference-registered.csv
```

Use `-` for any optional catalog that is not present. Append `areas.csv` after
the document-type catalog when the current journal contains area codes. The
command registers
the generated vouchers as pending entries in US-then-MN order. It validates
each voucher against the current journal state, open period, chart, subjournal,
and supplied catalogs. It writes the new journal and state files only after all
vouchers pass. The output CSV lists each registered subjournal, voucher, and
currency. The original generated status remains unverified.

The template reverses each candidate's nonzero balance in the selected
currency. A debit residual is offset through Table 55 `XGP`; a credit residual
is offset through `XGA`. The command aggregates counterlines by account and
side. These posting signs and aggregation are native rules because the manual
does not specify generated-line details. Legacy account selection, line order,
and exact output parity remain unverified. The candidate format does not retain
cost center, area, payment, or tax fields, so the command rejects source
accounts that require them. It also rejects automatic-registration accounts.
Source accounts may use fixed destinations: register the generated voucher
normally, then run `consolidacion ejecutar` to add those destination postings
to the consolidated journal. Fixed destinations on the XGA/XGP counter
accounts are applied by that same consolidation path. Gain and loss accounts
must not require detail dimensions or automatic registration.

The manual says a company with activity in only one currency may generate only
the opposite-currency voucher (§5.14.2, p.180). `generar-asientos` writes only
the currencies present in the candidate file. It does not infer a company's
transaction currency from its full journal. The legacy condition and exact
generated line details remain unverified.

## Maintain ACM adjustment accounts

Import the recovered CAJ01 account pairs to CSV. The import checks both
account codes against the active chart:

```sh
contable export cp1252 CAJ01.DBF > CAJ01.csv
contable ctaju01 importar CAJ01.csv accounts.csv > adjustment-accounts.csv
```

The native CSV uses these columns:

```csv
account_type,account_to_adjust,adjustment_account,created_on,created_by
```

`account_type` is `B` for Balance, `N` for Ganancias y Pérdidas por Naturaleza,
or `F` for Ganancias y Pérdidas por Función. The key combines `account_type`
and `account_to_adjust`. `created_on` uses `YYYY-MM-DD`; `created_by` keeps the
legacy user code. Add and modify require a three-column, one-row `ENTRY.csv`,
an active chart CSV, and the user code to record:

```csv
account_type,account_to_adjust,adjustment_account
B,33601,33018
```

```sh
contable ctaju01 crear > adjustment-accounts.csv
contable ctaju01 agregar adjustment-accounts.csv accounts.csv ENTRY.csv \
  SIST > adjustment-accounts.next.csv
contable ctaju01 consultar adjustment-accounts.csv B 33601
contable ctaju01 modificar adjustment-accounts.csv accounts.csv B 33601 ENTRY.csv \
  SIST > adjustment-accounts.next.csv
contable ctaju01 eliminar adjustment-accounts.csv B 33601 \
  > adjustment-accounts.next.csv
contable ctaju01 listar adjustment-accounts.csv
```

The module checks that both account codes exist in the active chart. It stamps
the current local date and the supplied user code on add and modify, matching
the recovered form's date and user fields. The user code is not authenticated.
The recovered form also applies category-specific account rules, but those
rules are not fully recovered. CTAJU03/04 calculation and posting behavior
remains unported.

The manual describes the CTFACT inflation-index table as monthly wholesale
price indices and says inflation adjustment is out of use (§4.9, p.78; §5.14.5,
p.185). Preserve its yearly row and 13 index fields without deriving an
adjustment:

```sh
contable export cp1252 CTFACT.DBF > CTFACT.csv
contable ctfact importar CTFACT.csv > inflation-indexes.csv
```

The native columns are `year`, `index_00` through `index_12`, `created_by`,
and `created_on`. Indexes must be nonnegative numbers. `created_on` uses
`YYYY-MM-DD`; import converts the DBF date to that format. Create or maintain
the table with one-row `ENTRY.csv` files using those same columns:

The recovered menu maps “Tabla Índices Inflación” to `CTFACT01`. The exact
`ctfact01` route exposes the CTFACT importer and maintenance commands:

```sh
contable ctfact crear > inflation-indexes.csv
contable ctfact agregar inflation-indexes.csv ENTRY.csv \
  > inflation-indexes.next.csv && mv inflation-indexes.next.csv inflation-indexes.csv
contable ctfact consultar inflation-indexes.csv 2025
contable ctfact modificar inflation-indexes.csv 2025 ENTRY.csv \
  > inflation-indexes.next.csv && mv inflation-indexes.next.csv inflation-indexes.csv
contable ctfact eliminar inflation-indexes.csv 2025 \
  > inflation-indexes.next.csv && mv inflation-indexes.next.csv inflation-indexes.csv
contable ctfact listar inflation-indexes.csv
contable ctfact01 listar inflation-indexes.csv
```

`modificar` requires the replacement row to keep the selected year. This
maintenance port does not implement inflation-adjustment calculations, which
the manual marks out of use.

## Maintain adjusted-account results

Import an exported CTIND01 table to CSV and review its rows:

```sh
contable ctind01 importar LEGACY.csv > adjusted-accounts.csv
contable ctind01 listar adjusted-accounts.csv
```

The native CSV maps the 14 recovered fields to these columns:

```csv
account_type,account,month,prior_balance,debit,credit,current_balance,net,adjustment_factor,adjusted_value,calculated_variation,approved_variation,last_user,last_date
```

The key is `(account_type, account, month)`. Use `YYYYMM` for `month` and
`YYYY-MM-DD` for `last_date`. The import skips rows marked `_deleted=true`.
It rejects duplicate keys and preserves the balance, factor, calculated
variation, and approved variation values from the exported table.

The recovered form edits `IMNAJCONTJ`, `IUSER`, and `IFECREG`. Update the
approved variation with an audit user code. Commands write a new CSV to
standard output, so keep the source file until the command succeeds:

```sh
contable ctind01 consultar adjusted-accounts.csv B 101 202401
contable ctind01 modificar adjusted-accounts.csv B 101 202401 -9.00 SIST \
  > adjusted-accounts.next.csv && mv adjusted-accounts.next.csv adjusted-accounts.csv
contable ctind01 eliminar adjusted-accounts.csv B 101 202401 \
  > adjusted-accounts.next.csv && mv adjusted-accounts.next.csv adjusted-accounts.csv
```

The route does not calculate inflation adjustments or generate posting
vouchers. SQL storage, exact account selection rules, and populated legacy
comparison remain unverified.

Import Table 58 settings from an exported general-table CSV:

```sh
contable asientos-fasb52 importar CTG.csv > fasb52-parameters.csv
```

Start with an empty configuration when setting up a new company:

```sh
contable asientos-fasb52 crear > fasb52-parameters.csv
```

Maintain Table 58 entries as CSV. The `CTAxx`, `XGA`, and `XGP` keys take an
account code, a rate type (`M` for buy or `V` for sell), and a description.
`SUB` must use subjournal `56` and have no rate type. `XMON` must use currency
`UZ` and have no rate type. Table 58 changes write a complete replacement CSV
to standard output; write it to a separate file and replace the source only
after the command succeeds. Calculation requires the configured account keys
along with `SUB` and `XMON`.

```sh
contable asientos-fasb52 agregar fasb52-parameters.csv CTA01 121001 M \
  "Foreign currency receivables" > fasb52-parameters.next.csv && \
  mv fasb52-parameters.next.csv fasb52-parameters.csv
contable asientos-fasb52 consultar fasb52-parameters.csv CTA01
contable asientos-fasb52 modificar fasb52-parameters.csv CTA01 121001 V \
  "Foreign currency receivables" > fasb52-parameters.next.csv && \
  mv fasb52-parameters.next.csv fasb52-parameters.csv
contable asientos-fasb52 eliminar fasb52-parameters.csv CTA01 \
  > fasb52-parameters.next.csv && \
  mv fasb52-parameters.next.csv fasb52-parameters.csv
contable asientos-fasb52 listar fasb52-parameters.csv
```

The SQL menu's CTCUEN05 name exposes the same Table 58 configuration commands
through `ctcuen05`. Calculation and generated-voucher commands remain under
`asientos-fasb52`.

Apply the `fasb52_58` account entries from a CTUTIL50 equivalence plan:

```sh
contable asientos-fasb52 aplicar-equivalencias fasb52-parameters.csv \
  parameter-updates.csv pcge-equivalences.csv source-accounts.csv \
  target-accounts.csv > fasb52-parameters-pcge.csv
```

Use the Table 58 `key` as `record_key` and `value` as `parameter_field` for
`CTAxx`, `XGA`, or `XGP`; `SUB` and `XMON` are not account settings. The command
checks source values and CTUTIL22 mappings, preserves rate types, and validates
the complete Table 58 against the target chart. It skips other plan groups and
leaves the input unchanged. The normalized keys do not verify legacy CTUTIL50
Table 58 mappings.

Calculate FASB52 adjustment candidates for an open month:

```sh
contable asientos-fasb52 calcular \
  periods.csv states.csv journal.csv accounts.csv rates.csv \
  fasb52-parameters.csv 2024-03 \
  --references annexes.csv document-types.csv > fasb52-candidates.csv
```

The SQL menu's `CTFASB01` name accepts the same `calcular` arguments and emits
the same candidate CSV.

The importer keeps active Table 58 account, rate type, gain, loss, subjournal,
and closing-currency settings. The table must identify subjournal `56` and
closing currency `UZ`. Calculation requires preview consolidation for the
selected month, an open period, finalized vouchers through month end, and a UZ
rate dated on the month's last day. It uses each account's `M` buy rate or
`V` sell rate, groups balances at levels 1, 2, or 3, and calculates the other
currency balance from the configured reference currency. It reads either
`currency,amount` or `mn_amount,us_amount`; populated dual amounts feed their
respective currency balances. A level 2 bank account with blank reference
currency uses the matching annex currency. Supply both reference files for
level 2 or 3 accounts; level 3 calculations require both.

The candidate file reports current and target balances, the adjustment, and
the configured gain and loss accounts. It emits nonzero signed reference
balances when the rounded target differs from the current balance. Debit is
positive and credit is negative. Native calculation rounds to cents, half away
from zero. Legacy calculation parity remains unverified.

Generate and register the month's automatic vouchers in one operation. This
recalculates candidates from the current journal and configuration, checks the
subjournal and voucher numbers, and validates both currencies through the
shared voucher registrar before writing either output. Each created voucher is
pending, as in the legacy consultation/deletion step. New output files must not
exist:

```sh
contable asientos-fasb52 generar-registrar \
  periods.csv states.csv journal.csv accounts.csv rates.csv \
  fasb52-parameters.csv subjournals.csv 2024-03 \
  journal-next.csv states-next.csv \
  --references annexes.csv document-types.csv
```

The SQL menu's `CTFASB04` name accepts the same `generar-registrar` and
`generar-asiento` arguments.

Consult or remove a calculated FASB52 adjustment candidate with CTFASB02. List
the compact grid, inspect one candidate's complete CSV record, or write a new
candidate file without a selected row:

```sh
contable ctfasb02 listar fasb52-candidates.csv > fasb52-grid.csv
contable ctfasb02 consultar fasb52-candidates.csv 1 > fasb52-candidate.csv
contable ctfasb02 eliminar fasb52-candidates.csv 1 \
  > fasb52-candidates.next.csv
```

Rows are numbered from 1 in the source candidate CSV. Use the same unchanged
source file when consulting or deleting a row. Deletion does not change a
registered voucher; use the regular voucher lifecycle for that. The compact
grid follows the recovered account, document, balance, adjusted-balance, and
difference fields.

Export the selected row's detailed FASB52 fields with CTFASB05. The command
derives the monthly voucher number from the manual mapping. The original
calculation candidate does not preserve the legacy glosa, so that output field
is blank and parity stays partial:

```sh
contable ctfasb05 consultar fasb52-candidates.csv 1 2024-03 \
  > fasb52-candidate-detail.csv
```

The candidate detail export and CTFASB03 report cover the captured CSV data.
Legacy detail fields that the calculation candidate does not retain remain
unimplemented.

Prepare and render the account-range report through CTFASB03. The CLI requires
account endpoints from the chart; it does not reproduce the legacy form's
dynamic endpoint defaults. The inclusive bounds do not need matching rows in
the candidate file. Spacing defaults to `1`; pass `2` for the alternate line
spacing:

```sh
contable ctfasb03 preparar fasb52-candidates.csv 2024-03 ACCOUNT_START ACCOUNT_END \
  > fasb52-report.csv
typst compile --root . --input data=fasb52-report.csv \
  reports/ctfasb03.typ fasb52-report.pdf
```

The CSV includes filtered detail rows, subtotals by account and annex, and a
grand total. The Typst report uses the selected line spacing and labels its
legacy parity as unverified. The recovered form defaults spacing to `1` and
accepts `1` or `2`. Its exact printed layout and total behavior have not been
compared with populated legacy output.

The command reports the registered subjournal and voucher for each currency.
It writes the new journal and state files only after every generated voucher
passes registration. Reference files are needed when configured balance levels
use annex or document dimensions.

For a reviewable CSV before registration, generate separate drafts instead.
This recalculates candidates from the current journal and configuration,
checks that subjournal `56` exists in Table 02, and rejects voucher numbers
already present in the journal. The output directory must be new. The command
writes one CSV per currency that has adjustments and prints a manifest to
standard output:

```sh
contable asientos-fasb52 generar-asiento \
  periods.csv states.csv journal.csv accounts.csv rates.csv \
  fasb52-parameters.csv subjournals.csv 2024-03 fasb52-2024-03 \
  --references annexes.csv document-types.csv > fasb52-vouchers.csv
```

The files use voucher `030001` for US and `030002` for MN, dated on the last
day of the month. If the journal has a `_deleted` column, generated rows set it
to `false`. Register each file through the shared voucher path, chaining
the resulting journal and state CSVs when both currencies are present:

```sh
contable comprobantes registrar periods.csv states.csv journal.csv \
  fasb52-2024-03/fasb52-2024-03-US.csv accounts.csv \
  journal-us.csv states-us.csv subjournals.csv
contable comprobantes registrar periods.csv states-us.csv journal-us.csv \
  fasb52-2024-03/fasb52-2024-03-MN.csv accounts.csv \
  journal-final.csv states-final.csv subjournals.csv
```

Each registration creates a pending voucher. Finalize each voucher through
the shared voucher lifecycle after review.

The native posting puts each adjustment on its configured balance account and
offsets it to XGA or XGP. Account type (`A` or `P`), reference-balance sign, and
adjustment direction select the counter account. The manual does not specify
this mapping or the exact generated lines, so this rule is a native choice and
legacy posting parity remains unverified. Accounts requiring cost center,
area, payment, or tax fields are rejected because the candidate file does not
retain those fields. Fixed destinations on source and XGA/XGP lines are
generated by normal monthly consolidation after registration. Accounts
configured for automatic registration remain unsupported, as do counter
accounts that require detail fields. The manual also requires Table 55
regularization first; the native CSV state does not record whether that process
ran.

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

## Rebuild monthly balance snapshots

Rebuild native balance snapshots from an already consolidated journal without
changing its inputs:

```sh
contable ctmovi25 reconstruir-saldos \
  periods.csv states.csv journal.csv accounts.csv rates.csv 2025-12 \
  rebuilt-balances - annexes.csv document-types.csv > rebuild.csv
contable ctmovi25 reconstruir-saldos \
  periods.csv states.csv journal.csv accounts.csv rates.csv 2025-12 \
  rebuilt-balances - annexes.csv document-types.csv \
  --general-tables CTG.csv > rebuild-apet.csv
```

The cutoff month must have a recorded consolidation. The command verifies
consolidated history and finalized voucher hashes through that month, then
writes `balances-YYYY-MM.csv` and `document-balances-YYYY-MM.csv` for each
recorded month, plus `balances.csv` and `document-balances.csv` for the cutoff,
into a new output directory. `rebuild.csv` lists the snapshots and their
parity status. Before publishing, the command compares the period file and
each dataset input with the values captured at the start. A changed input
aborts the rebuild and removes staging. The command does not modify its input
files. Snapshot amounts must fit the recovered SQL `Numeric(14,2)` fields in
CTANAR and CTANAC.

Manual §12.9 p.535 describes initializing the legacy CBA0213, CCT0213,
CCA0213, and CCM0213 files after corruption, then consolidating each month
again. Contable stores its journal as the source of truth and rebuilds its
derived balance snapshots from that journal. The legacy accumulator layouts
and their exact rebuild behavior remain unported.

Check the documented prerequisites for an opening entry:

```sh
contable asientos-apertura validar \
  prior-periods.csv prior-states.csv prior-journal.csv prior-accounts.csv \
  prior-rates.csv current-periods.csv current-accounts.csv closing.csv \
  2025-01-01 - --references prior-annexes.csv prior-document-types.csv \
  > opening-plan.csv
```

The legacy CTMOVI25 module name accepts the same opening actions. For example:

```sh
contable ctmovi25 validar \
  prior-periods.csv prior-states.csv prior-journal.csv prior-accounts.csv \
  prior-rates.csv current-periods.csv current-accounts.csv closing.csv \
  2025-01-01 - --references prior-annexes.csv prior-document-types.csv \
  > opening-plan.csv
```

`ctmovi25 reconstruir-saldos` is a separate native snapshot-rebuild command.

The command requires at least one journal entry in the prior fiscal year, as
well as a definitively consolidated prior December (§5.14.1, p.177). It repeats
the consolidation checks for each month with active journal rows or voucher
statuses through December, including finalized, balanced vouchers, matching details and hashes,
and that month's first-day US rate. It requires the prior and current charts to
have the same account codes and native posting settings, and the requested
month to be open. Add the prior
`centers.csv` when the prior journal contains cost centers. Append
`--references prior-annexes.csv prior-document-types.csv` when
chart settings enable those voucher fields. Use `-` for a missing center
catalog before `--references`. The closing table must include sequence `017`;
every configured, non-omitted earlier sequence must have its December
subjournal `99` voucher in the prior journal, and sequence `017` must not yet
be present. It checks that accounts other than type `A`
(asset) or `P` (liability/equity) have zero net balance in each currency after
the prior close. The output gives the prior and current months and the reserved
subjournal: `00` for January or `92` for another month. Deleted journal rows do
not count as prior-year data, closing vouchers, or balances. Generated rows use
`_deleted=false` when that column exists. It leaves all inputs unchanged.

Generate and register the opening entry in one operation. The command repeats
the prior-year prerequisites, creates the selected currency template, validates
it against the current journal and chart, assigns the next number for subjournal
`00` or `92`, and writes the journal, pending state, and numbering outputs only
after registration succeeds. Pass `-` for a catalog that is not present:

```sh
contable asientos-apertura generar-registrar \
  prior-periods.csv prior-states.csv prior-journal.csv prior-accounts.csv \
  prior-rates.csv current-periods.csv current-states.csv current-journal.csv \
  current-accounts.csv closing.csv numbering.csv subjournals.csv \
  2025-01-01 AMBAS \
  - prior-annexes.csv prior-document-types.csv \
  - current-annexes.csv current-document-types.csv \
  journal-next.csv states-next.csv numbering-next.csv
```

The prior catalogs validate the source balances. The current catalogs validate
the generated voucher against the new exercise. The command reports the
assigned subjournal and voucher number.

For a reviewable CSV template before registration, keep generation and
automatic numbering as separate steps:

```sh
contable asientos-apertura generar \
  prior-periods.csv prior-states.csv prior-journal.csv prior-accounts.csv \
  prior-rates.csv current-periods.csv current-accounts.csv closing.csv \
  2025-01-01 MN \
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
  prior-rates.csv current-periods.csv current-accounts.csv closing.csv \
  2025-01-01 AMBAS \
  - --references prior-annexes.csv prior-document-types.csv \
  > opening-bimonetary.csv
contable comprobantes registrar-auto \
  current-periods.csv current-states.csv current-journal.csv \
  opening-bimonetary.csv current-accounts.csv numbering.csv \
  journal-bimonetary.csv states-bimonetary.csv numbering-bimonetary.csv \
  subjournals.csv
```

With no optional catalog paths, the legacy `ctmovi25 generar` route defaults to
`AMBAS` when the mode is omitted. This matches the recovered form's default to
one entry in both currencies. Specify a mode before optional catalog paths.
The generic `asientos-apertura generar` command always requires an explicit
mode.

The recovered CTMOVI25 form describes both opening modes as without currency
conversion. The generator carries the prior journal's MN and US balances into
the opening voucher without converting either amount.

To create the legacy “un asiento por moneda” mode, generate separate MN and US
templates. Use `-` for an unavailable prior catalog:

```sh
contable ctmovi25 generar-por-moneda \
  prior-periods.csv prior-states.csv prior-journal.csv prior-accounts.csv \
  prior-rates.csv current-periods.csv current-accounts.csv closing.csv \
  2025-01-01 opening-mn.csv opening-us.csv \
  - prior-annexes.csv prior-document-types.csv
```

The command writes one CSV per currency. A currency without opening balances
gets a header-only CSV. The combined `AMBAS` template remains one voucher.
For CTUTIL30, use `ctutil30 generar-por-moneda` with the same prior inputs,
the equivalence CSV, and the two output paths.

Register both currency templates in one operation with CTMOVI25:

```sh
contable ctmovi25 generar-registrar-por-moneda \
  prior-periods.csv prior-states.csv prior-journal.csv prior-accounts.csv \
  prior-rates.csv current-periods.csv current-states.csv current-journal.csv \
  current-accounts.csv closing.csv numbering.csv subjournals.csv 2025-01-01 \
  - prior-annexes.csv prior-document-types.csv \
  - current-annexes.csv current-document-types.csv \
  journal-next.csv states-next.csv numbering-next.csv
```

The command numbers and registers each nonempty currency template in one
operation. It stages both vouchers before writing the journal, pending states,
and numbering outputs. MN receives the next number before US. Exact empty-
currency behavior and voucher ordering remain unverified against populated
legacy output.

The command checks the same prerequisites as `validar`, then computes account
and document balance snapshots in memory from the prior journal using the
consolidation snapshot calculations. It checks each matching opening group
against those amounts and uses the snapshot amounts. Journal groups with extra
required posting dimensions or an account equivalence that changes the balance
level keep their journal-derived amounts and metadata. The CLI does not accept
persisted snapshot files. It accepts `currency,amount` rows or bimonetary
`mn_amount,us_amount` rows. It emits
balance accounts (`A` and `P`) as a voucher template. The grouping follows the
account's configured balance level: level 1 by account, level 2 by account and
annex, and level 3 by account, annex, document type, and document number
(manual §4.1.1, pp.20–21; recovered CTMOVI25 and `A1CUENTA+A1CODANE+A1TIPDOC+A1NUMDOC`
key). The prior-balance cutoff uses nonblank journal `dfeccom2`, with voucher
`date` as the fallback. Required cost-center, area, due-date, document-reference,
and payment method fields remain separate posting dimensions so registration
can validate them. For document-level groups, the opening generator in
[asientos_apertura.rs](../src/contabilidad/asientos_apertura.rs) carries the
snapshot's normalized document date into `document_date` and
`legacy_dfecdoc2`, and carries its due date into `legacy_dfecven2`. The snapshot
in [consolidacion.rs](../src/contabilidad/consolidacion.rs) maps `DFECDOC2` to
`A1FECDOC` and maps `DFECVEN2` to `A1FECVEN`, falling back to `DFECDOC2` when
`DFECVEN2` is blank. If multiple journal rows collapse into one document
balance, both fields use the first CSV row because SQL result ordering is
unavailable. Primary `due_date` stays independent. Date-row selection and
populated legacy parity remain unverified.
Separate currency templates resolve optional detail fields from rows in their
own currency. A combined template retains a detail value
only when it agrees across the rows in its group. MN and US balances are checked
independently. If one account has opposite debit/credit balances across the
two currencies, the template writes separate lines so each line has one side.
When the journal contains `te_amount`, the generator accumulates it by opening
group using the journal debit/credit side, including rows whose MN and US
amounts are zero. A nonzero group balance stops generation. CTMOVI25 exposes
only MN and US opening amounts, and the terminal currency identity is
unavailable. Blank or zero `te_amount` contributes nothing to this check.
When the source journal includes `te_amount` and its group balances are zero,
the generated template keeps the column and leaves its cells blank.
The date is the opening date; the subjournal is `00` in January and `92` in
another month. The voucher number is `AUTO`; `registrar-auto` assigns one
number to both currencies and writes one pending voucher. A mode with no
nonzero balances in its selected currencies produces an error.

The native inputs do not identify whether the legacy final closing voucher 17
was processed, so the command cannot confirm that it remains unprocessed. The
manual requires the same plan of accounts in both years; the command compares
account codes and native posting settings, but not account names. The recovered
opening entry confirms the
configured balance-level branches, but ancillary-field resolution and exact
generated line layout remain unverified against populated legacy output.

For an exercise opened under a new PCGE, CTUTIL30 can translate opening
balances through an explicit account-equivalence CSV. Create and fill the map
from reviewed PCGE equivalences:

```sh
contable ctutil30 plantilla > pcge-equivalences.csv
```

The file contains `source_account,target_account`. Each source and target must
exist in the prior and current chart. The target cannot be a title account; its
type, annex type, and reference currency must match the source, and its balance
level must be at least the source level. Every prior balance-account movement
through December needs an equivalence, and target-required balance dimensions
must exist in the journal rows.

Validate and generate a mapped opening voucher with the same period, closing,
finalization, and non-balance-account checks as `asientos-apertura`:

```sh
contable ctutil30 validar \
  prior-periods.csv prior-states.csv prior-journal.csv prior-accounts.csv \
  prior-rates.csv current-periods.csv current-accounts.csv closing.csv \
  pcge-equivalences.csv 2027-01-01 - prior-annexes.csv prior-document-types.csv \
  > opening-plan.csv
contable ctutil30 generar \
  prior-periods.csv prior-states.csv prior-journal.csv prior-accounts.csv \
  prior-rates.csv current-periods.csv current-accounts.csv closing.csv \
  pcge-equivalences.csv 2027-01-01 AMBAS - prior-annexes.csv prior-document-types.csv \
  > opening-pcge.csv
```

Register the generated opening entry through the voucher numbering and
registration path. The combined mode writes one voucher for MN and US; the
per-currency mode writes one voucher for each currency with balances. Use new
paths for the journal, state, and numbering outputs:

```sh
contable ctutil30 generar-registrar \
  prior-periods.csv prior-states.csv prior-journal.csv prior-accounts.csv \
  prior-rates.csv current-periods.csv current-states.csv current-journal.csv \
  current-accounts.csv closing.csv pcge-equivalences.csv numbering.csv \
  subjournals.csv 2027-01-01 AMBAS \
  - prior-annexes.csv prior-document-types.csv \
  - current-annexes.csv current-document-types.csv \
  journal-next.csv states-next.csv numbering-next.csv
contable ctutil30 generar-registrar-por-moneda \
  prior-periods.csv prior-states.csv prior-journal.csv prior-accounts.csv \
  prior-rates.csv current-periods.csv current-states.csv current-journal.csv \
  current-accounts.csv closing.csv pcge-equivalences.csv numbering.csv \
  subjournals.csv 2027-01-01 \
  - prior-annexes.csv prior-document-types.csv \
  - current-annexes.csv current-document-types.csv \
  journal-next.csv states-next.csv numbering-next.csv
```

Each command prints the currency, subjournal, and assigned voucher number. It
writes the registered journal, pending voucher states, and updated numbering
to the three new files. The commands reject an empty selected balance set and
do not overwrite their input files.

The generator groups balances using the target account's balance level and
posting controls, then writes the equivalent account code. It accepts `MN`,
`US`, or `AMBAS`. CTUTIL22 maintains this CSV map against the source and target
charts. Direct legacy equivalence DBF import, table updates, and the original
screen remain unimplemented. The recovered CTUTIL30 form identifies combined
and per-currency entry modes; generated grouping, conversion of every chart
setting, and output parity remain unverified.

## Maintain account equivalences with CTUTIL22

Use the same `source_account,target_account` CSV for CTUTIL22 and CTUTIL30.
Create its header, then review the source-to-target chart assignments:

```sh
contable ctutil22 plantilla > pcge-equivalences.csv
contable ctutil22 listar pcge-equivalences.csv prior-accounts.csv \
  current-accounts.csv
```

`prior-accounts.csv` holds the existing chart. `current-accounts.csv` holds the
new PCGE chart. Listing includes every active source account, including
accounts without an equivalence. Each row shows the account's name, type,
balance level, annex type, reference currency, and any assigned target
settings. An optional query matches either account code or name.

Add, change, or remove an equivalence by source account. Each command writes the
complete updated map to standard output, after validating every row against
both charts. Redirect it to a new file, review it, then replace the original:

```sh
contable ctutil22 agregar pcge-equivalences.csv prior-accounts.csv \
  current-accounts.csv 101001 101001 > pcge-equivalences.next.csv
contable ctutil22 modificar pcge-equivalences.csv prior-accounts.csv \
  current-accounts.csv 101001 101002 > pcge-equivalences.next.csv
contable ctutil22 eliminar pcge-equivalences.csv prior-accounts.csv \
  current-accounts.csv 101001 > pcge-equivalences.next.csv
```

The mapped accounts must exist, must not be title accounts, and must have the
same account type, annex type, and reference currency. The target balance
level must be at least the source balance level. One source account can have
only one equivalence. The commands retain the map's row order and do not write
to the input file.

The manual documents entry by analytical account and a completeness report
before the new chart is used (§2.3, pp.43–48). CTUTIL22's recovered form
confirms the title-account restriction and mapping fields. The CSV workflow
does not import the legacy equivalence DBF, update companion tables, or
reproduce the legacy screen and report layout.

## Migrate a company with CTUTIL10

CTUTIL10 applies the reviewed CTUTIL22 map to voucher and account-parameter
fields in a company dataset. The migration writes a new directory and leaves
the source unchanged. Its manifest names the tables and account fields to
update:

```sh
contable ctutil10 tablas-plantilla > pcge-tables.csv
contable ctutil10 validar current-company pcge-tables.csv \
  pcge-equivalences.csv pcge2026-accounts.csv CTPLAN.csv \
  > pcge-migration-plan.csv
contable ctutil10 aplicar current-company pcge-tables.csv \
  pcge-equivalences.csv pcge2026-accounts.csv CTPLAN.csv \
  company-pcge2026
```

`SOURCE_CHART_PATH.csv` is relative to `SOURCE_DIR`. The target chart is copied
to that path in the output directory. The manifest columns are
`source_table,path,key_columns,account_fields`. Manifest paths must be relative
CSV paths. List key columns in order, or use `-` only for a one-row settings
file. List account fields in the CSV header spelling. For example:

```csv
source_table,path,key_columns,account_fields
CTCOMD,CTCOMD.csv,"CSUBDIA,CCOMPRO,DSECUE","CCUENTA,DCUENTA"
```

Every nonblank account value must exist in the source chart and have a reviewed
CTUTIL22 equivalence. The equivalence must satisfy CTUTIL22's account type,
annex, currency, and balance-level rules. The plan includes every listed
reference and marks parity partial. `aplicar` validates the whole manifest
before it writes to a staging directory, then renames that directory into the
requested output path. It also writes `CTUTIL10-MIGRATION.csv` in the copy.

The recovered screen and update messages confirm a PCGE migration after account
equivalences are configured, including voucher and account-parameter updates.
The complete DBF table and field set is not recovered. This CSV workflow updates
only manifest-listed fields; exact runtime ordering, companion-table handling,
and populated legacy comparison remain unverified. The recovered form limits
the process to company codes 0001–0005 and requires a common-company update
first. The CSV adapter has no company metadata, so it cannot enforce either
constraint.

## Review parameter equivalences with CTUTIL50

CTUTIL50 checks account references in thirteen parameter groups before a new
PCGE is used. Start with the normalized reference template:

```sh
contable ctutil50 plantilla > parameter-references.csv
```

Each data row identifies a `parameter_group`, the source record key, the
account field, and its source-chart account. Use these group names:
`purchases_53`, `sales_56`, `honorarios_54`, `fasb52_58`,
`exchange_regularization_55`, `bank_accounts`, `transfers`, `retentions_57`,
`cash_purchases_59`, `automatic_cheques_60`, `bank_movements`, `perceptions`,
and `non_domiciled_purchases_n3`. Record keys and field names preserve the
source reference but are otherwise opaque to this audit.

Extract references from selected account columns in a normalized CSV:

```sh
contable ctutil50 extraer-csv sales-settings.csv sales_56 - \
  igv_account,isc_account,other_non_base_account,discount_account \
  > sales-references.csv
```

`GROUP` is one of the thirteen names above. `KEY_COLUMN` names a unique column
whose value identifies one row; use `-` for a one-row settings file. Pass the
account-field headers as a comma-separated list. The command skips blank
account values and writes the common reference schema. It does not discover
which legacy fields are account references; the caller names them explicitly.

Review missing account equivalences against the source and target charts:

```sh
contable ctutil50 revisar parameter-references.csv pcge-equivalences.csv \
  prior-accounts.csv current-accounts.csv > ctutil50.csv
typst compile --input data=ctutil50.csv reports/ctutil50.typ ctutil50.pdf
```

The report lists only source accounts with no CTUTIL22 mapping. It contains no
detail rows when every supplied reference has an equivalence. This is a partial
CSV-native audit: it does not extract the thirteen legacy DBF tables, verify
their field mappings, or rewrite parameter tables on entry to the new exercise.
The manual says CONCAR updates those tables automatically after equivalences
are complete (§2.3.3, pp.46–48). Emit a complete mapping plan for normalized
parameter references with:

```sh
contable ctutil50 actualizar parameter-references.csv pcge-equivalences.csv \
  prior-accounts.csv current-accounts.csv > parameter-updates.csv
```

The plan has one row per reference and keeps the parameter group, record key,
field, source account, and mapped target account. It fails if any reference is
inactive in the source chart or has no equivalence, so it never emits a partial
update plan. This command writes only the CSV plan; it does not modify the
source references or edit DBF tables.

Apply one parameter group to a normalized CSV when its row key and account
field match the plan:

```sh
contable ctutil50 aplicar-csv PARAMETER.csv parameter-updates.csv \
  pcge-equivalences.csv prior-accounts.csv current-accounts.csv \
  GROUP KEY_COLUMN > parameter-pcge.csv
```

`GROUP` is one of the thirteen names above. `KEY_COLUMN` names the CSV column
used to match `record_key`; each referenced key must match exactly one row. Use
`-` for a one-row settings CSV; its plan rows must use `record_key=settings`.
Each `parameter_field` must match a CSV header. The command requires every
selected field to still equal its `source_account`, then writes the mapped
`target_account` to a new CSV. It preserves row order and leaves the input
unchanged. The adapter does not infer which legacy fields belong in the plan.

Apply the purchase groups represented by CTCOMP01's one-row settings CSV:

```sh
contable ctcomp01 aplicar-equivalencias purchase-settings.csv \
  parameter-updates.csv pcge-equivalences.csv prior-accounts.csv \
  current-accounts.csv > purchase-settings-pcge.csv
```

For this adapter, CTUTIL50 reference rows use `record_key=settings` and a
`parameter_field` matching one of `isc_account`, `igv_account`,
`cash_igv_account`, `perception_account`, or `detraction_account`. The command
applies rows from `purchases_53` and `cash_purchases_59`; it skips other groups
in the complete CTUTIL50 plan. It checks that each planned source account is
still in the named settings field and that each target exists as an active,
non-title account in the target chart with a valid CTUTIL22 equivalence. It
rejects update rows whose target no longer matches that equivalence. It emits
the full settings CSV and leaves the input untouched. This normalized adapter
does not establish the legacy field mapping for Table 53 or Table 59; the
remaining parameter groups and legacy update parity remain open.

Apply the normalized Table 56 sales settings from the same CTUTIL50 plan:

```sh
contable ventas-parametros aplicar-equivalencias sales-settings.csv \
  parameter-updates.csv pcge-equivalences.csv prior-accounts.csv \
  current-accounts.csv > sales-settings-pcge.csv
```

Use `record_key=settings` and `parameter_field` `igv_account`, `isc_account`,
`other_non_base_account`, or `discount_account` for `sales_56` references. The
command updates only those fields, checks the source values and validated
CTUTIL22 equivalences, and skips the other groups. This normalized adapter does
not verify the legacy Table 56 field mapping or update the other parameter
groups.

## Verify account references with CTUTIL60

Create a template for manually prepared references. Extract selected account
fields from each normalized table export with the same CSV contract:

```sh
contable ctutil60 plantilla > account-references.csv
contable ctutil60 extraer-csv SOURCE.csv SOURCE_TABLE KEY_COLUMN[,KEY_COLUMN...]|- \
  ACCOUNT_FIELD[,ACCOUNT_FIELD...] > source-references.csv
```

Each reference row uses `source_table,record_key,account_field,account_code`.
The key columns must identify each source row. The extractor stores their
ordered names and values as a JSON array in `record_key`. Use `-` only for a
one-row settings file. `SOURCE_TABLE` records the table name. The extractor
omits blank account fields and leaves the source file unchanged. Pass each
extracted file to `verificar`; the command accepts multiple reference CSVs.

Compare one or more extracted reference files with the PCGE chart and render
the findings:

```sh
contable ctutil60 verificar bank-references.csv transfer-references.csv \
  pcge2026-accounts.csv \
  > ctutil60.csv
typst compile --input data=ctutil60.csv reports/ctutil60.typ ctutil60.pdf
```

The command emits every supplied reference whose code is absent from the
chart. The Typst report marks this result partial. It checks the normalized
references and chart supplied by the caller; it does not discover the legacy
screen's full set of DBF fields or create accounts. The recovered form caption
names PCGE 2026, while its verification tooltip names PCGE 2027, so the target
version needs confirmation from a populated legacy run.

Homologate missing account references in a copied dataset. Prepare a table
manifest with `source_table,path,key_columns,account_fields`, then list each
source and target account in `source_account,target_account`:

```sh
contable ctutil60 tablas-plantilla > ctutil60-tables.csv
contable ctutil60 equivalencias-plantilla > account-equivalences.csv
contable ctutil60 homologar normalized-company ctutil60-tables.csv \
  account-equivalences.csv pcge2026-accounts.csv accounts.csv migrated-company
typst compile --root . \
  --input data=migrated-company/CTUTIL60-HOMOLOGACION.csv \
  reports/ctutil60-homologacion.typ CTUTIL60-HOMOLOGACION.pdf
```

Manifest paths are relative `.csv` paths below the source directory. List the
key columns in order, or use `-` for a one-row settings table; list the account
fields in their CSV header spelling. Quote manifest cells that contain more
than one comma-separated column, for example
`CTCOMD,CTCOMD.csv,"CSUBDIA,CCOMPRO","CCUENTA,DCUENTA"`. Every nonblank
referenced account absent from the supplied target chart must have one explicit
mapping. Each target account must exist in that chart. The command copies
the whole source directory, rewrites
only the listed account fields, replaces `TARGET_CHART_PATH` in the copy with
the supplied target chart, and writes the changed rows to
`CTUTIL60-HOMOLOGACION.csv` in the new directory. The source and any existing
output directory are left untouched. The output is published only after all
manifest, mapping, and table checks pass. Account creation, complete legacy
DBF field discovery, title-account compatibility, and exact legacy behavior
remain open.

## Prepare electronic book workpapers

Select the electronic books and chart details for the latest processed month:

```sh
contable ctcpl557 journal.csv accounts.csv subjournals.csv periods.csv \
  states.csv MN movimientos S N S S all empty > electronic-books.csv
typst compile --input data=electronic-books.csv \
  reports/ctcpl557.typ electronic-books.pdf
```

The three book flags select Diario 5.1, Diario Simplificado 5.2, and Mayor 6.1.
Use `S` or `N` for each. The next flag includes off-balance accounts when set to
`S`. The 5.3 and 5.4 options accept `all`, `empty`, or `none`. Use `-` for the
states path when `glosa` is `movimientos`; `principal` requires a states CSV.
If it has no `description` column, principal glosa values are blank.

The CSV selects movements from the latest processed month by currency and
glosa. It carries journal rows under each selected book label and account rows
for each `all` chart option. Its `line` value follows sorted subjournal and
voucher order. The output is a partial review workpaper. It does not generate
official SUNAT PLE text files, and its fields and legacy ordering remain
unverified.

## Generate the PLE format 5.1 Diario file

Generate the format 5.1 text file for a definitively consolidated month:

```sh
mkdir -p ./ple
contable ctple51 journal.csv accounts.csv periods.csv states.csv \
  ple-vouchers.csv 2025-03 MN 03 principal 20123456789 ./ple
```

The command writes the PLE file into the existing output directory and prints
its path. For the sample arguments, the output is:

```text
./ple/LE2012345678920250300050100001111.TXT
```

Create a voucher mapping file with one CUO and entry number per voucher:

```csv
subjournal,voucher,cuo,entry_number,sales_reference,purchase_reference,consignment_reference,structured_cuo
01,000001,202503-01,M001,,,,
```
The command refuses to overwrite an existing file. `accounts.csv` uses the
normalized `code,name,type` chart. The chart code is the two-digit Table 17
value. The RUC has eleven digits.

The mapping CSV requires `subjournal`, `voucher`, `cuo`, and `entry_number`.
CUO values must be unique. The entry number starts with `A`, `M`, or `C` and
has up to ten characters. The three book-reference columns may be empty. The
optional `structured_cuo` column supplies SUNAT field 20 for formats 5.1 and
5.2. It accepts up to 27 characters, such as a CAR copied from RVIE or another
structured reference. Contable writes fields 14–19 as empty values when the
column is present. It does not derive the CAR. Omit the column to keep the
historical 13-field output. Format 6.1 rejects nonempty `structured_cuo` values.
The field follows [SUNAT Resolution 112-2021][sunat-ple-car]. The
command checks the selected month is closed, verifies finalized voucher hashes
and balances, and requires every emitted voucher to have a mapping. `principal`
uses the voucher description when the state CSV has one; `movimientos` uses the
line memo. The selected glosa must be nonempty. The command groups repeated
account lines within each voucher and nets debit against credit because format
5.1 identifies rows by voucher and
account and does not allow both amount fields to be nonzero. Different line
memos on repeated account rows cause an error.

The SQL menu entry CTPLE551 exposes this export as `ctple551` with the same
arguments. CTPLEC51 exposes the PLE 4.0 version as `ctplec51`. Its voucher
map must omit `structured_cuo` so the output keeps the 13-field format.

The SQL menu title for CTPLE553 adds “con Caja y Bancos”. Use the same inputs
with the bank-account registry before the journal path:

```sh
mkdir -p ./ple
contable ctple553 bank-accounts.csv journal.csv accounts.csv periods.csv \
  states.csv ple-vouchers.csv 2025-03 MN 03 principal 20123456789 ./ple
```

The command selects journal rows whose account appears in the registry's
`ledger_account` column, then writes the PLE 5.1 structure above. This account
selection is an interim interpretation of the menu title. The recovered
material does not establish the legacy selection rule or confirm the output
against a populated legacy file, so treat the route as partial.

Without `structured_cuo`, the output has thirteen fields separated by `|` and
follows the 2014 SUNAT format 5.1 structure named by the supplied manual for
PLE 4.0 and 5.0. When the map has that column, the output has 20 fields, with
fields 14–19 empty and its value in field 20. The exporter accepts field 20
from the mapping but does not build a CAR or other structured reference. It
uses the selected `MN` or `US` amount and corresponding filename currency flag.
Other current-schema fields, character encoding, and legacy identifier mapping
remain unverified. The file uses UTF-8 without a BOM; PLE encoding acceptance
is unverified. The [SUNAT format specification][sunat-ple-2014] defines the
historical record separators, fields, and filename structure.

[sunat-ple-2014]: <https://www.sunat.gob.pe/legislacion/superin/2014/anexo-121-2014.pdf>
[sunat-ple-car]: <https://www.sunat.gob.pe/legislacion/superin/2021/112-2021.pdf>

## Generate the PLE format 5.2 Diario Simplificado file

Use the same closed-month inputs and voucher mapping as format 5.1:

```sh
mkdir -p ./ple
contable ctple52 journal.csv accounts.csv periods.csv states.csv \
  ple-vouchers.csv 2025-03 MN 03 principal 20123456789 ./ple
```

The command writes a format 5.2 file into the existing output directory and
prints its path. With the sample arguments, the name is:

```text
./ple/LE2012345678920250300050200001111.TXT
```

The command uses the same Diario record structure, selected currency, chart
code, glosa, voucher references, and validation rules as format 5.1. When the
voucher map contains `structured_cuo`, the report includes field 20 and emits
20 fields per row. Its file name identifies book 050200. Remaining current
schema fields and legacy identifier mapping remain unverified.

The SQL menu entry CTPLE552 exposes this export as `ctple552` with the same
arguments. CTPLEC52 exposes the PLE 4.0 version as `ctplec52`. Its voucher
map must omit `structured_cuo` so the output keeps the 13-field format.

## Generate the PLE format 6.1 Libro Mayor file

Use the latest definitively consolidated month, select MN or US, and optionally
include chart accounts whose type is `O` (cuentas de orden):

```sh
mkdir -p ./ple
contable ctple61 journal.csv accounts.csv periods.csv states.csv \
  ple-vouchers.csv MN 03 principal N 20123456789 ./ple
```

The command writes `LE2012345678920250300060100001111.TXT` for a latest closed
month of March 2025 and prints its path. It emits the 13 fields from the 2014
SUNAT 6.1 structure, including the account-plan code, account, operation date,
selected glosa, selected-currency amount, optional sales/purchase/consignment
references, and status `1`. It verifies the month is definitive, the selected
month's vouchers are finalized and balanced, and every emitted voucher has a
CUO and entry number in the mapping CSV. Repeated account rows remain separate.

`include_order_accounts` is `S` or `N`; `N` omits accounts with type `O`.
`principal` reads the voucher description and `movimientos` reads the journal
memo. The output uses the 2014 SUNAT schema and UTF-8 without a BOM. Current
SUNAT schema acceptance, cross-book-reference mapping, legacy row ordering,
states 8/9 for prior-period adjustments, and exact legacy output parity remain
unverified. The CONCAR manual describes this generator in §7.5.7.2 (pp.265–267);
the 13-field structure comes from page 17 of the linked 2014 SUNAT specification.
The SQL menu entries CTPLE561 and CTPLEC61 expose the same exporter as
`ctple561` and `ctplec61`.

CTPLE562 adds “con Caja y Bancos” to the Libro Mayor menu title. Pass the bank
account registry before the journal path:

```sh
mkdir -p ./ple
contable ctple562 bank-accounts.csv journal.csv accounts.csv periods.csv \
  states.csv ple-vouchers.csv MN 03 principal N 20123456789 ./ple
```

The command selects journal rows whose account appears in `ledger_account`
and writes the same PLE 6.1 structure. This account selection is an interim
interpretation of the menu title. The recovered material does not establish
the legacy selection rule or confirm the output against a populated legacy
file, so treat the route as partial.

## Emit the cash movement workpaper

Select a consolidated month, class-10 account range, currency, glosa, and
report options:

```sh
contable ctlibr11 periods.csv states.csv journal.csv accounts.csv rates.csv \
  2026-12 ACCOUNT_START ACCOUNT_END MN principal S S 2026-12-07 S > caja.csv
typst compile --root / --input data=caja.csv \
  --input company="Company name" \
  --input company_extended="Extended company name" \
  reports/ctlibr11.typ caja.pdf
```

The command checks that the month is consolidated. It reports selected-month
movements and calculates each account's opening balance from earlier journal
lines in the selected currency. `principal` uses the voucher description from
the states CSV when its `description` column is present; `movimientos` uses the
journal memo. The two `S` or `N` flags select the extended company name and
print date. Use `-` for the report date when print date is `N`. The final flag
prints the optional contra-account summary when set to `S`. That summary adds
non-class-10 lines once for each voucher that contains a selected cash
movement. Rows marked `_deleted=true` are excluded from opening balances,
selected movements, and contra totals. The journal accepts either
`currency,amount` or `mn_amount,us_amount` columns; bimonetary rows use the
selected currency amount.

This is a partial readable workpaper. To emit the SUNAT Format 1.1 PLE file,
prepare one mapped row per movement:

```csv
movement,cuo,entry_number,cash_account,unit_code,cost_center,origin_currency,document_type,document_series,document_number,accounting_date,due_date,reference_glosa,structured_reference
1,202612-0001,M00001,101101,,CC01,PEN,00,,,,,,140100&20261200&202612-0001&M00001
```

Then write the pipe-delimited PLE file:

```sh
mkdir -p ./ple
contable ctple11 caja.csv ple-caja-movements.csv general-tables.csv \
  20123456789 MN ./ple
```

The `movement` value is the 1-based order of `record_type=movement` rows in
the CTLIBR11 workpaper. Rebuild the mapping if that workpaper changes. The
mapping supplies the CUO, the 2–10 character entry number beginning with A,
M, or C, the cash account code, source currency, document type, and structured
register reference. Unit code, cost center, document series/number, accounting
date, due date, and reference glosa are optional. The exporter validates
source currency against Table 04 and document type against Table 10. The
operation date and description come from the workpaper movement row.

The file has the 19 required Format 1.1 fields, current-period operation status
`1`, a trailing pipe, and CRLF line endings. It uses book code `010100`,
company RUC, period, and currency flag in the filename, and refuses to
overwrite an existing file.

The schema comes from SUNAT Annex 2 approved by RS 169-2015. The company
operation indicator is set to `1`, the content indicator to `1`, and status `1`
is used because CTLIBR11 selects movements in the reported month. The source
does not establish legacy CUO, entry-number, source-currency, document, or
structured-reference mapping. Prior-period omissions/modifications, optional
free-use fields, legacy output parity, UTF-8 acceptance, and PLE filing
acceptance remain unverified. [SUNAT Annex 2][sunat-ple-2015]

## Emit the nonofficial Libro Caja workpaper

Select a month, class-10 cash account, native currency, glosa mode, and whether
to print the current UTC date:

```sh
contable ctregb01 states.csv journal.csv accounts.csv \
  2026-12 CASH_ACCOUNT MN ambas S > libro-caja.csv
typst compile --root / --input data=libro-caja.csv \
  reports/ctregb01.typ libro-caja.pdf
```

The command validates finalized voucher hashes and currency balances through
the selected month. It does not require the month to be consolidated. The
opening balance sums earlier journal entries in the selected currency; detail
rows show the selected month. `principal` prints the voucher description,
`movimientos` prints the line memo, and `ambas` prints both. The `S` or `N`
flag includes or omits the current UTC date.

The manual calls this the nonofficial Libro Caja and describes the account,
currency, three glosa choices, and optional system date (manual §7.8.3,
p.336). The recovered form rejects accounts that are not cash and references
`CGLOSA` and `DXGLOSA`; this route currently uses class-10 account prefixes.
Their exact mapping to native CSV, the legacy account rule and balance rules,
pending-voucher parity, and printed layout remain unverified.

## Emit the nonofficial Libro Bancos por Cuenta-Anexo workpaper

Select the month, inclusive account range, report currency, glosa mode, line
spacing, and whether to include the current UTC date:

```sh
contable ctregb02 states.csv journal.csv accounts.csv centers.csv annexes.csv \
  document-types.csv 2026-12 101 109 XX ambas 1 S > libro-bancos.csv
typst compile --root / --input data=libro-bancos.csv \
  reports/ctregb02.typ libro-bancos.pdf
```

Use `-` in place of a reference catalog when it is not required. The
report supports `MN`, `US`, or `XX` (both native currencies), the three glosa
modes `principal`, `movimientos`, and `ambas`, spacing `1` or `2`, and system
date `S` or `N`. It reads canonical `currency,amount` journal rows. `XX`
includes rows from both currencies without converting them. The report joins
annex names using the account's configured annex type and preserves document
type, number, and date when those journal columns exist.

The command checks finalized voucher hashes and currency balances through the
selected month, without requiring consolidation. It carries earlier journal
debits and credits into each account-annex opening balance and emits selected-
month movements and totals. The manual confirms the month, account range,
three report currency choices, three glosa choices, spacing, and optional
system date (manual §7.8.4, p.337). The recovered form confirms document and
voucher dates, subjournal, voucher number, glosa, and separate MN/US debit and
credit columns. The balance formulas, legacy account ordering, exact field
mapping to imported CSVs, and printed layout remain unverified; CSV and Typst
output are marked partial.

## Emit the legacy Libro Caja General workpaper

Select the month, inclusive account range, native currency output, glosa mode,
and print options:

```sh
contable ctregb03 states.csv journal.csv accounts.csv centers.csv annexes.csv \
  document-types.csv 2026-12 101 109 XX ambas S S S > caja-general.csv
typst compile --root / --input data=caja-general.csv \
  --input company="Company name" \
  --input company_extended="Full company name" \
  reports/ctregb03.typ caja-general.pdf
```

The command supports `MN`, `US`, or `XX` (both currencies without conversion),
the `principal`, `movimientos`, and `ambas` glosa choices, a contra-account
summary flag, a print-date flag, and an extended-company-name flag. Use `-` for
an optional reference catalog that is not needed. The report validates
finalized voucher hashes and currency balances through the selected month,
carries prior journal debits and credits into account opening balances, and
prints selected-month movements with separate native-currency columns.

When the contra-account summary is enabled, the report groups out-of-range
account lines from selected vouchers by account and includes them once per
voucher. The recovered code confirms the summary option and legacy MN/US
columns, but does not establish that pairing rule. The manual says this format
was current through June 2010 (§7.8.5, pp.338–339). Balance rules, account
ordering, source-field mapping, contra-account pairing, and printed layout
remain unverified. CSV and Typst output are marked partial.

## Emit the Libro Bancos con Voucher Referencial workpaper

Select the month, inclusive account range, report currency, glosa mode, line
spacing, and print-date option:

```sh
contable ctregb04 states.csv journal.csv accounts.csv centers.csv annexes.csv \
  document-types.csv 2026-12 101 109 XX ambas 1 S > bancos-referenciales.csv
typst compile --root / --input data=bancos-referenciales.csv \
  reports/ctregb04.typ bancos-referenciales.pdf
```

The report supports `MN`, `US`, or `XX` (both native currencies), the
`principal`, `movimientos`, and `ambas` glosa choices, spacing `1` or `2`, and
an optional UTC print date. Use `-` for an optional catalog that is not
required. The command validates finalized voucher hashes and currency balances
through the selected month, then reports prior balances and monthly movements.
If the journal CSV supplies `reference_subjournal`, `reference_voucher`, and
`exchange_rate`, the workpaper carries those values through to the report.

The manual lists the account range, spacing, glosa, three report modes, and
optional system date (manual §7.8.6, pp.340–341). The recovered form identifies
the modes as MN, US, and bimonetary, and confirms reference-voucher and exchange
rate columns. The exact mapping of those values, balance rules, account order,
and printed layout remain unverified. CSV and Typst output are marked partial.

## Emit the current-account movement workpaper

Select a consolidated month and bank account from the bank-account catalog:

```sh
contable ctlibr12 periods.csv states.csv journal.csv accounts.csv rates.csv \
  bank-accounts.csv 2026-12 BCP principal S S 2026-12-31 \
  --references annexes.csv document-types.csv > banco.csv
typst compile --root / --input data=banco.csv \
  --input company="Company name" \
  --input company_extended="Extended company name" \
  reports/ctlibr12.typ banco.pdf
```

Append `--references ANNEXES|- DOCUMENT_TYPES|-` when chart settings enable
those voucher fields. Use `-` for a missing catalog. The selected bank account
supplies the bank name, financial-entity code, account
number, currency, and class-10 ledger account. The command derives the opening
balance from earlier journal entries, then reports the selected month's
movements and running balance. It excludes `_deleted=true` journal rows from
balances, movements, and enrichment fields. `principal` uses the voucher
description from the states CSV when its `description` column is present;
`movimientos` uses the journal memo. Payment method and the optional
`bank_reference` column come from the selected bank journal lines. Counterparty
name and RUC come from
annexes on the other voucher lines when the account chart identifies their
annex type. Missing identity data stays blank; multiple identities are shown
as `varios`.

Bank-account entries that share the selected ledger account and currency are
rejected because the journal cannot identify which bank account a movement
belongs to. This is a partial readable workpaper. To emit the SUNAT Format 1.2
PLE file, prepare one mapping row per movement with the CUO, entry number, and
bank transaction number. Identity columns can stay blank when the workpaper
supplies an 11-digit RUC and name:

```csv
movement,cuo,entry_number,transaction_number,document_type,document_number,person_name
1,202612-0001,M00001,BCP-00017,6,20123456789,Proveedor S.A.
```

Export with the active general tables so the exporter can validate the bank
entity and payment-method codes:

```sh
contable ctple12 banco.csv ple-banco-movements.csv general-tables.csv \
  20123456789 ./ple
```

The `movement` value is the 1-based order of `record_type=movement` rows in
the CTLIBR12 workpaper. Rebuild the mapping if that workpaper changes. The
exporter requires each CUO, entry number, transaction number, identity name,
and movement amount. It writes the 15 required Format 1.2 fields with
current-period status `1`, and refuses to overwrite an existing file. A blank
identity type and number use the workpaper RUC when it has 11 digits;
otherwise both become `-`. The exporter validates bank entity, payment
method, and identity type against active Tables 03, 01, and 02.

The company operation and content indicators are set to `1`; prior-period
omissions/modifications and optional free-use fields are not emitted. The
source does not establish legacy CUO, entry-number, or transaction mapping.
Legacy output parity, UTF-8 acceptance, and PLE filing acceptance remain
unverified. [SUNAT Annex 2][sunat-ple-2015]

[sunat-ple-2015]: <https://spij.minjus.gob.pe/Graficos/Peru/2015/Junio/30/RS-169-2015-SUNAT-ANX-2.pdf>

## Emit the Libro Mayor workpaper

Select a currency, inclusive account range, glosa, and report header options:

```sh
contable ctlibr61 journal.csv accounts.csv periods.csv states.csv \
  MN ACCOUNT_START ACCOUNT_END principal S S 2026-12-06 > mayor.csv
typst compile --input data=mayor.csv \
  --input company="Company name" \
  --input company_extended="Extended company name" \
  reports/ctlibr61.typ mayor.pdf
```

The command takes its period from the latest processed month. It includes
journal lines through that month, groups them by account, and keeps a running
debit-minus-credit balance. `principal` reads voucher descriptions from the
states CSV when its `description` column is present; `movimientos` reads the
journal memo. The two `S` or `N` flags select the extended company name and
print date. Use `-` for the report date when print date is `N`.

This is a partial readable workpaper. It does not emit the official SUNAT 6.1
text file, and legacy field mapping, grouping, and layout remain unverified.

## Emit the CTMAYO40 cost-center ledger

Select a month range, an inclusive account range, and the principal voucher
description or movement memo. The workpaper retains MN and US amounts
separately and includes cost-center, annex, and document details when those
columns and catalogs are available:

```sh
contable ctmayo40 journal.csv accounts.csv states.csv cost-centers.csv \
  subjournals.csv 2025-01 2025-06 101001 129999 principal \
  --balances CTBALH.csv > ctmayo40.csv
typst compile --input data=ctmayo40.csv \
  --input company="Company name" \
  reports/ctmayo40.typ ctmayo40.pdf
```

Use `movimientos` to print the detail memo. The journal and status files must
cover one accounting year. The command includes only finalized, hash-verified
vouchers. When the selected range starts after January, earlier finalized
movements become the account opening balance and subjournal `00` is omitted
from the selected-period detail. When it starts in January, subjournal `00`
remains in the detail. Append `--references ANNEXES|- DOCUMENT_TYPES|-` to
resolve optional annex and document descriptions.

This is a partial port of the SQL distribution's Reporte Mayor con Centro de
Costos. When `--balances CTBALH.csv` is supplied for a range after January, the
opening balance sums `BMNDEBE`, `BMNHABER`, `BUSDEBE`, and `BUSHABER` through the
month before the selected start, then adds finalized January opening vouchers
from subjournals `00` and `0000`. This follows the SQL query's accumulator path.
Without that option, the command reconstructs opening balances from current-year
journal rows. Comparison with populated CONCAR results, exercise-year mapping,
and exact report layout remain open.

## Emit the CTDOCU30 account analysis

CTDOCU30 filters journal details by an inclusive date range and can group by
primary annex, cost center, or income type. It emits either detail rows
(`datos`) or signed totals by the selected grouping (`resumen`). The output
keeps MN and US amounts separately: debit is negative and credit is positive,
matching the recovered SQL query. It reads `mn_amount` and `us_amount` when
present; otherwise it places `amount` in the currency named by `currency`. The
general-table catalog supplies labels from Tables 05, 06, 26,
and 71; the annex catalog supplies primary and reference-annex labels.

The `datos` workpaper emits a group header, an account header, each movement,
the account subtotal, and the group subtotal, followed by the grand total. The
`resumen` workpaper emits one signed total per group and a grand total. The SQL
query joins `CTCOMD` to `CTCOMC` by subjournal and voucher, and to `CTPLAN`
by account. It left-joins primary and reference annexes plus Tables 05, 26,
and 71 for descriptions. Pending and finalized vouchers both remain in the
report.

```sh
contable tablas importar CTG.csv - > general-tables.csv
contable anexos importar CAN.csv annex-types.csv > annexes.csv
contable ctdocu30 journal.csv states.csv accounts.csv general-tables.csv \
  annexes.csv 2025-01-01 2025-12-31 anexo datos principal \
  --cuentas 60 - --anexo P 000001 009999 > ctdocu30.csv
typst compile --input data=ctdocu30.csv \
  reports/ctdocu30.typ ctdocu30.pdf
```

Use `-` for either catalog when its labels are unavailable. CTDOCU30 reads the
chart's `legacy_PINGEGR` value for income-type grouping and
`alternate_income_expenses_format` for the Table 71 filter.
`--incluir-sin-anexo` includes blank primary annexes for an annex-grouped
query. `--anexo-referencia TYPE START END`, `--centros START END`,
`--areas START END`, `--tipo-ingreso CODE|-`, and
`--formato-ingreso START END` add the recovered reference-annex, cost-center,
area, income-type, and Table 71 format filters. Use `-` for an open bound.
Choose `centro-costo` or `tipo-ingreso` as the grouping argument to produce
those views. The glosa argument selects `principal`, `movimientos`, or `ambas`;
the CSV keeps both fields and the Typst report follows that selection. Detail
rows use the recovered group-specific ordering before account and voucher.

The recovered SQL query joins detail and voucher headers without a status
predicate, so the port does not silently exclude pending rows or claim a
finalized-hash check. Voucher status is included in the CSV. The recovered
query's group/account order and signed totals are represented in the workpaper.
The report adds income type as a deterministic tie-break when the recovered SQL
order leaves two income groups with the same Table 71 code. SQL collation,
exact printed layout, and comparison with populated SQL results remain open.

## Maintain the CTTRI01 monthly tax-period registry

CTTRI01 stores one SQL control row per tax period. The native commands read and
write that exported `CTLQIC` table as CSV. `LQ_CFLAG=S` means the period is
closed; other stored flags display as processed, matching the recovered grid.
The available-period command lists months absent from the table for an
explicit year. Closing changes only the flag, closer alias, and close timestamp.

```sh
contable cttri01 periodos plantilla > CTLQIC.csv
contable cttri01 periodos pendientes CTLQIC.csv 2025 > open-tax-periods.csv
contable cttri01 periodos listar CTLQIC.csv UT0030.csv > tax-periods.csv
contable cttri01 periodos cerrar CTLQIC.csv 202503 USER1 2025-04-18T16:30:00 \
  > CTLQIC-closed.csv
```

The registry preserves the SQL columns `LQ_CPERIODO`, `LQ_CREGIMEN`,
`LQ_CFLAG`, and the create, close, and modify audit fields. `listar` joins
optional `UT0030.csv` aliases through `TU_ALIAS` to display `TU_NOMUSU`; pass
`-` when user names are unavailable. Redirect a close operation to a new file
so the input remains intact.

Calculate the sales stage from SQL table exports:

```sh
contable cttri01 ventas calcular 202503 CTVENT.csv CTDOCF.csv CTTABL.csv \
  CTLQFC.csv CTLQFD.csv CTCOMD.csv > CTTRI01-sales.csv
```

`CTVENT.csv` is the selected month's `CT{company}VENTYYMM` export. `CTDOCF`
supplies referenced-document dates; pass `-` when that table is unavailable.
The command maps sales rows into the legacy `CTLQID` columns and calculates
sales casillas 100, 200, 202, 105, 106, 127, and 109 plus the recovered IGV
totals. It reads IGV rates from Table 56, the fallback rate from Table 93, and
formula definitions from `CTLQFC`/`CTLQFD` with journal detail from `CTCOMD`.
Formula account and subjournal filters accept exact values or an `X` suffix for
a prefix, as recovered from the SQL formula query.

This remains a partial CTTRI01 port. The sales output is only one stage, not a
complete monthly declaration. The purchase workflow below handles its base,
coefficient, and total stages. Rental, perception, and retention calculations
are documented below, as are debt calculation and saving the monthly tables.
Legacy Excel output and comparison with populated SQL results remain open.

Calculate the purchase-base stage from SQL exports:

```sh
contable cttri01 compras calcular 202503 CTCOMP.csv CTTABL.csv \
  CTLQFC.csv CTLQFD.csv CTCOMD.csv > CTTRI01-purchase-bases.csv
```

`CTCOMP.csv` is the selected month's `CT{company}COMPYYMM` export. The command
uses Table 53 `SUB` rows to classify subjournals, applies the recovered
column/rate rules, and writes the purchase bases from `pProcesoLiqCompras` in
the `CTLQID` CSV shape. It also evaluates configured formulas 172, 169, and
182 against `CTCOMD`.

This is the purchase-base stage, not the final purchase tax calculation. Use
the `liquidar` command below to calculate the coefficient and totals. Rental,
perception, and retention calculations are separate stages. Debt calculation
and declaration saving follow below. Legacy Excel output and comparison with
populated SQL results remain open.

Calculate the purchase stage, including its rolling coefficient and tax totals:

```sh
contable cttri01 compras liquidar 202503 CTCOMP.csv CTTABL.csv \
  CTLQFC.csv CTLQFD.csv CTCOMD.csv CTTRI01-sales.csv ./CTVENT-history \
  > CTTRI01-purchases.csv
```

`CTTRI01-sales.csv` must be the same-period output from `ventas calcular`.
`CTVENT-history` must contain one CSV for each of the previous 11 months, named
`CTVENT-YYYYMM.csv`; use a header-only CSV when that month has no rows. The
command recreates the 12 monthly coefficient casillas, rounds the coefficient
to four decimals, calculates the Table 53/93/56 purchase totals, and applies the
recovered coefficient formulas for casillas 111, 117, and 178. Requiring each
month export makes an omitted export an explicit error instead of silently
treating it as an empty SQL period.

CTTRI02 lets the operator adjust the prior eleven months used by that
coefficient. The current month is read-only in the legacy form. Create the
editable CSV from a completed purchase workpaper, edit its `amount` values, and
apply it to recalculate the coefficient and dependent purchase totals:

```sh
contable cttri02 plantilla 202503 CTTRI01-purchases.csv \
  > CTTRI01-coefficient-edits.csv
# Edit the 33 prior-month rows in CTTRI01-coefficient-edits.csv.
contable cttri02 aplicar 202503 CTTRI01-purchases.csv \
  CTTRI01-coefficient-edits.csv CTTABL.csv > CTTRI01-purchases-adjusted.csv
```

The template identifies each source month and each editable casilla: 1731x is
taxable domestic sales, 1732x exports, and 1733x non-taxed sales. `aplicar`
requires all 33 prior-month values once, keeps the current-month values from
the workpaper, and rounds edited amounts to whole units as the form does when a
field loses focus. It calculates casilla 173 from the 12-month totals, using 1
when the denominator is zero, then rebuilds the purchase totals including 111,
117, and 178. The command writes a new CSV and does not update SQL tables.
Legacy numeric display formatting and comparison against a populated SQL
result remain open.

Calculate perception detail and Casilla 900 from SQL exports:

```sh
contable cttri01 percepciones detalle 202503 CTTABL.csv CTPLAN.csv \
  CTCOMD.csv CTANEX.csv > CTTRI01-perceptions.csv
typst compile --input data=CTTRI01-perceptions.csv \
  reports/cttri01-percepciones.typ CTTRI01-perceptions.pdf
contable cttri01 percepciones calcular 202503 CTTABL.csv CTPLAN.csv \
  CTCOMD.csv CTANEX.csv > CTTRI01-perception-casilla.csv
contable cttri01 percepciones sunat-facturas 202503 CTTABL.csv CTPLAN.csv \
  CTCOMD.csv CTANEX.csv > CTTRI01-percepciones-PI.txt
contable cttri01 percepciones sunat-comprobantes 202503 CTTABL.csv CTPLAN.csv \
  CTCOMD.csv CTANEX.csv > CTTRI01-percepciones-P.txt
```

The detail command rebuilds the SQL perception query from `CTCOMD`, `CTANEX`,
`CTTABL`, and `CTPLAN` exports. It reads the validated `CTAPCO` and `CTAPCR`
accounts and their `ZZSUB` and `SUBPCR` subjournals. The first query branch
selects debit rows from the `CTAPCO` account and `ZZSUB` journals. The second
selects `CTAPCR` rows in `SUBPCR` journals and sums matching debit rows by
subjournal, voucher, account, annex, document type, and document number. Both
branches join the annex RUC and use SQL `UNION` distinct semantics. A stable
CSV order replaces SQL's unspecified row order. The `calcular` command sums
the returned perception amounts, rounds Casilla 900 to an integer using the
recovered rounding rule, and writes the standard `CTLQID` workpaper columns
plus a `parity=partial` marker.

The two SUNAT commands emit the legacy ASCII, pipe-delimited records without a
header or dialog. `sunat-facturas` uses the CTAPCO/ZZSUB query branch and writes
RUC, the Table 06 SUNAT document code, perception series/number/date, and the
absolute amount with two decimals. `sunat-comprobantes` uses the CTAPCR/SUBPCR
branch and writes RUC, perception document, amount, the source document's
Table 06 suffix code and reference fields, and the voucher value. Both retain
the trailing pipe on each record. The caller supplies the output filename;
CONCAR's suggested name and Save File dialog are not part of the portable CLI.

The CLI takes the four-digit calendar year in `YYYYMM`. Legacy `AnoC` converts
the first two digits of `PUEJER` with a pivot at 50: `50`–`99` become
1950–1999, and `00`–`49` become 2000–2049. The CLI period must use that
converted year. Exact SQL collation, legacy grid layout, and comparison with a
populated SQL installation remain open. Renta and debt parity, custom formula
editing, legacy Excel output, and full declaration parity also remain open.

Calculate monthly retention detail and Casilla 901 from SQL exports:

```sh
contable cttri01 retenciones detalle 202503 CTTABL.csv CTPLAN.csv \
  CTCOMC.csv CTCOMD.csv CTANEX.csv > CTTRI01-retentions.csv
typst compile --input data=CTTRI01-retentions.csv \
  reports/cttri01-retenciones.typ CTTRI01-retentions.pdf
contable cttri01 retenciones calcular 202503 CTTABL.csv CTPLAN.csv \
  CTCOMC.csv CTCOMD.csv CTANEX.csv > CTTRI01-retention-casilla.csv
contable cttri01 retenciones sunat-pdt 202503 CTTABL.csv CTPLAN.csv \
  CTCOMC.csv CTCOMD.csv CTANEX.csv > CTTRI01-retentions-pdt.txt
contable cttri01 retenciones sunat-declarafacil 202503 CTTABL.csv CTPLAN.csv \
  CTCOMC.csv CTCOMD.csv CTANEX.csv > CTTRI01-retentions-declarafacil.txt
```

The SQL query uses the valid `CTAR` account from Table 93 and Table 93 `SUBR`
subjournals registered in Table 02. It filters the selected month and calendar
year. Its signed retention total adds debit `DMNIMPOR` and subtracts other
sides, grouped by subjournal, voucher, annex, source document number, and
retention document number. The inner aggregate joins `CTCOMC`; the outer detail
query does not require a matching voucher header. It sums `DIMPBMN` for the
outer SQL grouping and joins `CTANEX` to obtain RUC. The `calcular` command
sums absolute row retention amounts and rounds Casilla 901 to an integer using
the recovered rule.

The two SUNAT commands emit ten ASCII fields separated by `|`, with a trailing
delimiter, CRLF line endings, and no header or BOM. The fields are RUC, source
series and number, source date, absolute retention amount, retention document
type, series and number, retention date, and voucher amount. The CLI formats
valid dates as `dd/mm/yyyy` and leaves invalid dates blank. The recovered VB
code writes locale-formatted date values, so exact legacy date rendering is
unverified.
Table 06 document codes control series and number splitting. The retention
document type and series are truncated to 2 and 4 characters. The number is
truncated to 8 characters, or 15 for type `99`. A missing numeric amount is
zero.

Both commands share the recovered SQL selection and record layout. The legacy
PDT and Declara Fácil handlers call the same query builder. The separate
Declara Fácil query builder is not called by that handler. The CLI writes to
stdout; redirect it to a file. A period with no matching rows produces no
records.

The SQL query has no `ORDER BY`; the CLI uses a deterministic key order. The
SQL collation and exact legacy row order remain unverified. The commands
have not been compared with populated SQL results. Legacy Excel output and
complete declaration parity remain open.

Calculate the renta stage and save its monthly factors:

```sh
contable cttri01 rentas calcular 202503 R1 0001 CTTABL.csv \
  CTTRI01-sales.csv CTFACR.csv > CTTRI01-renta.csv
contable cttri01 rentas guardar 202503 0001 CTTRI01-renta.csv CTFACR.csv \
  > CTFACR-updated.csv
```

`calcular` reads the selected month's sales casillas and Table LI values from
`CTTABL.csv`. `REGIMEN` selects the `LI/R<REGIMEN>` row; `LI/FCT` supplies the
coefficient factor. Casillas 3801 and 3802 use values from the company's
`CTFACR.csv` row for the selected month, or the most recent earlier month when
the selected month has no row. It calculates casillas 301, 315, 380, 902, 312,
and 904 and emits the full set of renta casillas in the `CTLQID` shape.

`guardar` upserts the values for casillas 3801, 3802, 3803, 380, and 315 into
the `CTFACR.csv` row keyed by company and month. Redirect its output to a new
file to preserve the exported table. Table LI's `TDESCRI` substrings provide
the factor and rate values. The recovered SQL query that sums selected 7-class
account movements does not feed any emitted casilla in the inspected method;
its legacy purpose remains unresolved. Populated SQL comparison remains open.

Calculate tax debt from the monthly stages and SQL formula exports:

```sh
contable cttri01 deuda calcular 202503 CTLQID-202502.csv CTLQFC.csv \
  CTLQFD.csv CTCOMD.csv CTTRI01-sales.csv CTTRI01-purchases.csv \
  CTTRI01-perception-casilla.csv CTTRI01-retention-casilla.csv \
  CTTRI01-renta.csv > CTTRI01-deuda.csv
```

Pass `-` for the previous-period file in January. For other months, provide
the preceding month's `CTLQID` export. The command uses prior casillas 184,
164, 165, and 304 to calculate the carry-forward casillas. It combines current
casillas 131, 178, 172, 169, 900, 901, and 312 from the five stage files above.
The `CTLQFC.csv` and `CTLQFD.csv` formulas for casillas 185, 187, 305, 328,
306, 317, and 319 read `CTCOMD.csv` using the selected period's journal date,
account, subjournal, and debit/credit rules. The result contains the derived
debt and credit casillas, including total payable Casilla 905.

The stage files must each contain at most one row per relevant casilla and
period. Missing casillas contribute zero. The workflow calculates automatic
debt values; declaration saving and value overrides are covered below.

## Save a CTTRI01 declaration to CSV

Create a CTLQID table template, then save the monthly control row and all
generated casillas as a paired CSV update:

```sh
contable cttri01 periodos plantilla > CTLQIC.csv
contable cttri01 declaracion plantilla > CTLQID.csv
contable cttri01 declaracion overrides plantilla > CTTRI01-overrides.csv
contable cttri01 declaracion guardar 202503 R1 USER1 \
  2025-04-18T16:30:00 CTLQIC.csv CTLQID.csv ./CTTRI01-202503 \
  CTTRI01-sales.csv CTTRI01-purchases.csv \
  CTTRI01-perception-casilla.csv CTTRI01-retention-casilla.csv \
  CTTRI01-renta.csv CTTRI01-deuda.csv CTTRI01-overrides.csv
```

To configure the CTTRI03 formula parameters, create a settings CSV and stage
formula drafts using the current SQL exports:

```sh
contable cttri01 formulas plantilla > CTTRI01-formulas.csv
contable cttri01 formulas preparar 202503 CTTABL.csv CTPLAN.csv CTLQFC.csv \
  CTLQFD.csv CTTRI01-formulas.csv ./CTTRI01-formula-drafts
```

The settings file has these columns:

```csv
period,casilla,parameter_type,calculation_mode,amount_mode,detail_type,detail
```

Use one row with `parameter_type=I` and blank formula/detail fields for a fixed
amount. For `parameter_type=P`, use `M` for
the selected month's movements or `S` for the balance through the selected
month, and use `A` for debit minus credit, `D` for debit, or `H` for credit.
Use at least one detail row for each `P` formula. Repeat the same period,
casilla, and formula modes on each detail row. `S`
details select Table 56 `SUB` codes. `C` details select chart accounts, or an
account prefix ending in `X`; casilla 301 reads exact account choices from
Table 56 `VTA` rows. The command checks each selection against those exports.

The new directory contains `CTLQFC-draft.csv` and `CTLQFD-draft.csv` with the
current tables' column order. Pass those two paths after the current formula
tables to `declaracion guardar`, as shown below. That command stamps the audit
fields and stages the merged CSV tables. Replacing a formula header also
replaces its entire detail group, so an `I` header clears old `CTLQFD` rows.
The formula editor does not update SQL Server. Recalculate the dependent stages
from the supplied exports after preparing formula drafts:

```sh
contable cttri01 formulas recalcular 202503 R1 C001 \
  CTTABL.csv CTPLAN.csv CTVENT.csv CTDOCF.csv \
  CTCOMP.csv CTCOMC.csv CTCOMD.csv CTANEX.csv CTFACR.csv \
  CTLQID-202502.csv CTLQFC.csv CTLQFD.csv ./CTVENT \
  ./CTTRI01-recalculated \
  ./CTTRI01-formula-drafts/CTLQFC-draft.csv \
  ./CTTRI01-formula-drafts/CTLQFD-draft.csv
```

Use `-` for the CTDOCF input when it is unavailable, and for the prior-period
CTLQID export when recalculating January. Omit both draft paths to use the
current formula tables. The command recalculates sales, purchases, perceptions,
retentions, renta, and debt in dependency order and writes the six workpapers
into a new output directory. Use those six files as inputs to declaration
saving. With drafts, the merged formula tables are used only for calculation;
pass the same current tables and drafts to declaration saving to persist the
formula edits. The command does not update SQL Server. Calculation results
still need comparison against a populated SQL database.

To save these drafts with a monthly declaration, provide the current formula
tables and the generated draft paths. Use `-` when no casilla override file is
needed:

```sh
contable cttri01 declaracion guardar 202503 R1 USER1 \
  2025-04-18T16:30:00 CTLQIC.csv CTLQID.csv ./CTTRI01-202503 \
  CTTRI01-sales.csv CTTRI01-purchases.csv \
  CTTRI01-perception-casilla.csv CTTRI01-retention-casilla.csv \
  CTTRI01-renta.csv CTTRI01-deuda.csv - \
  CTLQFC.csv CTLQFD.csv \
  ./CTTRI01-formula-drafts/CTLQFC-draft.csv \
  ./CTTRI01-formula-drafts/CTLQFD-draft.csv
```

Formula drafts must use the same columns and order as their corresponding
current tables. Draft rows must use the selected period. Header rows replace
matching `(period, casilla)` rows in `CTLQFC` and clear the corresponding
`CTLQFD` detail group. Each `(period, casilla)` group represented in the detail
draft also replaces that entire group, so include all desired detail rows for
each edited formula. The command stamps the supplied user and timestamp into
the formula rows' creator and modifier fields. When the formula paths are
omitted, formula tables are not included in the output directory.

The six workpapers must all use the selected period. The command rejects
duplicate casilla codes across those files. The optional overrides template
contains `LQ_DCODRUB,LQ_DIMPMN,LQ_DESCRIP,LQ_DCOBSER`. Set only the code and
amount to change an existing casilla. To add a code absent from all six
workpapers, also provide a nonempty description; the observation is optional.
The code must be numeric and fit six characters. The description and
observation must fit the CTLQID fields of 250 and 100 bytes. Duplicate codes
are rejected. Adding a custom code through this CSV is new behavior; the
recovered legacy form does not establish whether users can add arbitrary
casillas.

The generated table files replace the selected period's rows and preserve other
periods from both inputs. The new `CTLQIC` row has `LQ_CFLAG=N`, the selected
regime, creator and modifier aliases, and the supplied creation and modification
time. It clears the closed-by and closed-at fields. The new `CTLQID` rows retain each
casilla's description and observation and store amounts to five decimal places.
The command writes the updated files inside a new output directory and refuses
to overwrite an existing directory. It does not connect to or update SQL
Server.

This saves casillas produced by the six current stages and optional value
overrides or custom CSV casillas, and can persist `CTLQFC`/`CTLQFD` formulas
authored through the CTTRI03 settings CSV or edited directly. Custom-casilla
behavior and comparison with populated SQL results remain open. Treat the files
as a partial replacement until those paths are compared.

## View CTTRI04 sales parameter grids

CTTRI04 displays seven read-only projections of Table 56. Select the tab number
to write its `TCLAVE` and `DATO` columns to CSV:

```sh
contable cttri01 cttri04 listar 01 CTTABL.csv > CTTRI04-01.csv
contable cttri01 cttri04 listar 03 CTTABL.csv > CTTRI04-03.csv
contable cttri01 cttri04 listar 07 CTTABL.csv > CTTRI04-07.csv
contable cttri01 cttri04 parametros CTTABL.csv > CTTRI04-parameters.csv
```

Tabs `01` through `07` show account, document, subjournal, VTA, TIGV, ZIN, and
TISC rows. The projections use the fixed character slices from each Table 56
description. They preserve CTTABL row order. The `parametros` command writes
the 16 read-only variable-panel values in form order as
`SECCION,CAMPO,TCOD,TCLAVE,TIPO,VALOR`; absent keys produce empty text values.
The recovered query for `txtCCTAIGVDes` has a malformed key predicate. This
port uses the canonical `IGV` key shared by its neighboring account fields;
that one value needs runtime comparison. SQL ordering and comparison with
populated SQL results remain unverified.

## View CTTRI05 purchase parameter grids

Write one read-only CTTRI05 purchase-parameter grid to CSV by tab number:

```sh
contable cttri01 cttri05 listar 01 CTTABL.csv > CTTRI05-01.csv
contable cttri01 cttri05 listar 06 CTTABL.csv > CTTRI05-06.csv
contable cttri01 cttri05 listar 09 CTTABL.csv > CTTRI05-09.csv
contable cttri01 cttri05 listar 11 CTTABL.csv > CTTRI05-11.csv
contable cttri01 cttri05 listar 12 CTTABL.csv > CTTRI05-12.csv
```

Export the fixed variable and detail panels with:

```sh
contable cttri01 cttri05 parametros CTTABL.csv > CTTRI05-parameters.csv
```

The command supports tabs `01` through `06` and `09` through `12`. It emits
`TCLAVE` and the selected `DATO` columns from each row's `TDESCRI` value:

| Tab | Table | Key selection |
| --- | --- | --- |
| 01 | 53 | `CTA` prefix |
| 02 | 53 | `DOC` prefix |
| 03 | 53 | `SUB` prefix |
| 04 | 53 | `ZIN` prefix |
| 05 | 53 | `ZZOTR` prefix |
| 06 | 53 | `ZZSUB` prefix |
| 09 | 59 | `CTA` prefix, excluding `CTAIGV` |
| 10 | 59 | `DOC` prefix |
| 11 | 28 | all rows |
| 12 | 53 | `DUA` prefix |

The grid projections retain CTTABL row order and omit deleted rows. The
`parametros` command emits the form's fixed variable and detail controls in
display order as `SECCION,CAMPO,TCOD,TCLAVE,TIPO,VALOR`. Text values are empty
when a selected key is absent. The `chkCCTAORD` value is `true` only when the
first character of Table 53 key `ORDIGV` is `S`; otherwise it is `false`. The
other values remain text. These commands do not change CTTABL. SQL collation,
ordering, and comparison with populated SQL results remain unverified.

## Inspect CTTRI06 calculation details

CTTRI06 shows the source rows behind selected tax casillas. Supply the monthly
`CTVENT.csv` and `CTCOMP.csv` exports, `CTDOCF.csv` for note and annulment
reference dates, and `CTTABL.csv` for Table 53 subjournals:

```sh
contable cttri01 cttri06 202503 100 CTVENT-202503.csv CTDOCF.csv - - \
  > CTTRI06-100.csv
contable cttri01 cttri06 202503 114 - - CTCOMP-202503.csv CTTABL.csv \
  > CTTRI06-114.csv
```

The command supports casillas 100, 102, 105, 106, 107, 110, 113, 114, 116,
119, 120, and 122. Pass `-` for tables a selected casilla does not use. It
outputs the seven CTTRI06 detail fields with `PERIODO`, `CASILLA`, and `FILA`
columns. The final `FILA=TOTAL` row carries the rounded amount shown beside the
legacy grid. The command expects period-specific CTVENT or CTCOMP exports. It
does not connect to SQL Server. SQL collation, row order, date formatting, and
comparison with populated SQL results remain unverified.

## Inspect a CTTRI07 tax calculation

Write the detailed movements and grouped summary for one CTTRI01 casilla:

```sh
contable cttri01 cttri07 202503 317 CTLQFC.csv CTLQFD.csv CTCOMD.csv \
  > CTTRI07-317.csv
contable cttri01 cttri07 202503 301 CTLQFC.csv CTLQFD.csv CTCOMD.csv \
  > CTTRI07-301.csv
```

The command supports casillas 127, 112, 172, 169, 182, 326, 327, 305, 328,
306, 317, 185, 187, 319, and 301. It emits `DETALLE` and `RESUMEN` rows in a
single CSV. Parameter formulas read their date mode, debit/credit mode, account
filters, and subjournal filters from `CTLQFC.csv` and `CTLQFD.csv`. Pass a
matching draft pair to use a staged formula when it contains the selected
period and casilla:

```sh
contable cttri01 cttri07 202503 317 CTLQFC.csv CTLQFD.csv CTCOMD.csv \
  CTLQFC-draft.csv CTLQFD-draft.csv > CTTRI07-317-draft.csv
```

When casilla 301 has no formula, the command lists current-month movements on
accounts starting with `7` and emits an absolute rounded `TOTAL`. The `TOTAL`
row for parameter formulas is zero in the recovered screen code. Exercise-year
mapping, SQL ordering, amount-side behavior, and comparison with populated
legacy results remain unverified.

## Edit CTTRI08 rental parameters

CTTRI08 edits the rate or value on an existing Table LI row. List the two
parameter groups, then save one value at a time by its displayed ID or key:

The legacy module name is available directly as `cttri08`; it forwards to the
same CSV workflow as `cttri01 cttri08`.

```sh
contable cttri08 regimenes listar CTTABL.csv > CTTRI08-regimes.csv
contable cttri08 otros listar CTTABL.csv > CTTRI08-other.csv
contable cttri08 regimenes guardar ID TASA CTTABL.csv \
  > CTTABL-next.csv
contable cttri08 otros guardar TCLAVE VALOR CTTABL-next.csv \
  > CTTABL-final.csv
```

Replace `ID` or `TCLAVE` with a key from the corresponding list, and replace
`TASA` or `VALOR` with the new value.
The regime list uses IDs from the `R`-prefixed Table LI keys. The other list
uses the full Table LI key. Each save requires an existing active key and a
nonempty value of at most 30 characters. It keeps the first 30 description
characters after trimming it, pads that text back to 30 characters, writes the
new value after it, and preserves every other CTTABL column and row. The form
does not add or delete parameters or update audit fields. Import the resulting
CSV through the deployment's SQL data workflow;
these commands do not connect to SQL Server. The accepted value formats and
exact SQL result parity remain unverified.

## Save the CTTRI01 company regime

After a successful monthly liquidation save, CONCAR stores the selected
one- or two-character regime in `CTCIAS.CT_REGSUN`. Stage the same company
setting in a CSV copy with:

```sh
contable cttri01 regimen guardar CODCIA REGIMEN CTTABL.csv CTCIAS.csv \
  > CTCIAS-next.csv
```

`REGIMEN` must match one of the `Rxx` values in Table LI. The command changes
only the selected company's `CT_REGSUN` value and preserves its other columns
and rows. If the exported `CTCIAS.csv` predates this field, the output adds
`CT_REGSUN` with blank values for other companies, matching the legacy schema
migration default. Import the resulting CSV through the deployment's SQL data
workflow; this command does not connect to SQL Server.

## Emit the CTBALC01 balance consultation

CTBALC01 selects one month and currency. Its optional movement setting retains
accounts with debit or credit activity even when the opening and closing
balances are zero. The CSV contains posting-account rows, prefix-based title
account totals, and the grand total; Typst renders the same workpaper.

```sh
contable ctbalc01 journal.csv accounts.csv 2025-03 MN > ctbalc01.csv
contable ctbalc01 journal.csv accounts.csv 2025-03 MN \
  --incluir-movimientos --balances CTBALH.csv > ctbalc01-movements.csv
typst compile --input data=ctbalc01.csv \
  reports/ctbalc01.typ ctbalc01.pdf
```

Add `--incluir-movimientos` to enable the legacy checkbox. Without `--balances`,
the command reconstructs balances from journal rows and groups details by
account and primary annex for the zero-balance selection. With `--balances`, it
reads the exported SQL `CTBALH.csv`; rows before the selected month carry forward
their net debit and credit, and a nonzero `BMNSALI` or `BUSSALI` resets that
currency's opening balance. The selected month's debit and credit come from
`BMNDEBE`/`BMNHABER` or `BUSDEBE`/`BUSHABER`. The accumulator input requires
`--incluir-movimientos`. Fiscal-period mapping, comparison with populated SQL
results, and exact visual parity remain open.

Export the voucher lines for one level-1 posting account with:

```sh
contable ctbalc01 detalle journal.csv accounts.csv 2025-03 MN 101001 \
  --annexes annexes.csv --tables general-tables.csv > ctbalc01-detalle.csv
typst compile --input data=ctbalc01-detalle.csv \
  reports/ctbalc01-detalle.typ ctbalc01-detalle.pdf
```

The detail selects the exact account, selected month, and currency. It emits
subjournal and voucher identifiers, posting date, annex, cost center, debit and
credit, document fields, area, glosa, reference annex, and an account total.
`--annexes` and `--tables` add descriptions from the normalized annex catalog
and the `table,code,name` general-table catalog. Both lookups are optional; the
CSV always retains the corresponding codes. The command follows the recovered
CTBALC12 account detail query, which filters nonzero selected-currency amounts
and has no voucher-state predicate. It supports balance level 1. The annex
summary below covers the first level for balance-level 2 and 3 accounts;
interactive double-click behavior and the later CTBALC14/16/18 drill-through
remain unimplemented. The level-2 CTBALC13 voucher detail has a separate
CSV/Typst command below. If the journal includes `dfeccom2`, the CTBALC01
detail uses it for the month filter and displayed voucher date; blank values
are excluded like SQL NULLs. Otherwise, it uses normalized `date`, whose
mapping to `DFECCOM2` remains unverified. SQL collation and exact printed
layout remain unverified.

For a level-2 or level-3 posting account, export its annex balances with:

```sh
contable ctbalc01 anexos journal.csv accounts.csv 2025-03 MN 121001 \
  --annexes annexes.csv > ctbalc01-anexos.csv
typst compile --input data=ctbalc01-anexos.csv \
  reports/ctbalc01-anexos.typ ctbalc01-anexos.pdf
```

The command groups the account's journal rows by annex and reports a signed
opening balance, the selected month's debit and credit, and the closing
balance. It compares the first two characters of `voucher` with the selected
month: lower prefixes contribute to opening, equal prefixes contribute to the
selected month, and higher prefixes are skipped. The recovered `pDetCta` SQL
uses the same voucher-prefix comparisons and has no date or year predicate.
`--incluir-movimientos` retains annexes with activity even when the closing
balance is zero. The optional annex catalog adds names; the output keeps annex
type and code either way. The SQL's dataset year scope, populated result
comparison, and exact printed layout remain unverified. The following CTBALC13
command adds the selected level-2 annex's
monthly voucher detail. CTBALC18 level-3, CTBALC14 document, and CTBALC16/17
voucher drill-throughs have separate commands below.

## Emit the CTBALC13 annex voucher detail

For one level-2 posting account and annex, export the selected month's voucher
lines with:

```sh
contable ctbalc13 detalle journal.csv accounts.csv 2025-03 MN 121001 03 00042 \
  --annexes annexes.csv --tables general-tables.csv > ctbalc13.csv
typst compile --input data=ctbalc13.csv reports/ctbalc13.typ ctbalc13.pdf
```

The CSV retains the account and annex codes, subjournal, voucher, posting date,
cost center, selected-currency debit and credit, document dates, area, glosa,
and reference annex. The optional annex and general-table catalogs add names
for the annex, Table 05 cost centers, and Table 26 areas. A missing Table 05 or
26 join is `\N` in its name field and displays as blank, matching the recovered
SQL's `ISNULL(RTRIM(code) + ':' + description, '')`. A present row with an empty
description displays `code:`. A final total row contains the selected month's
debit and credit sums. The level-2 generic annex uses blank type and code; pass
`'' ''` for those two CLI arguments.

This command follows the `sTrp=01` branch of recovered
`frmCTBALC13_Load`: it selects the exact account and annex, uses the selected
currency amount, excludes zero selected-currency rows, and has no
voucher-state predicate. If the journal includes `dfeccom2`, the command uses
that exact legacy date field for selection and the displayed voucher date;
blank values are excluded like SQL NULLs. Without it, the command uses
normalized `date`, whose mapping to `DFECCOM2` remains unverified. SQL
collation and populated SQL comparison also remain unverified. The CTBALC13
P&L routes follow below.

## Emit the CTBALC13 profit-and-loss detail

Use route `02` for the selected account and annex, or route `03` to add an
exact cost-center filter. `acumulado` covers January through the selected month;
`mensual` selects only the selected month, matching the recovered `sOPC` branch:

```sh
contable ctbalc13 resultados journal.csv accounts.csv 2025-03 MN \
  02 acumulado 701101 03 00042 --annexes annexes.csv \
  --tables general-tables.csv > ctbalc13-results.csv
contable ctbalc13 resultados journal.csv accounts.csv 2025-03 MN \
  03 mensual 701101 03 00042 0101 --annexes annexes.csv \
  --tables general-tables.csv > ctbalc13-results-center.csv
typst compile --input data=ctbalc13-results.csv \
  reports/ctbalc13-resultados.typ ctbalc13-results.pdf
typst compile --input data=ctbalc13-results-center.csv \
  reports/ctbalc13-resultados.typ ctbalc13-results-center.pdf
```

Both routes select the account and annex, split the selected currency into
debit and credit, omit zero-amount movement rows, and include a total row. Route
`03` also selects `DCENCOS` exactly. Neither route filters voucher status. The
optional catalogs add annex, cost-center, and area labels. Missing Table 05/26
joins use `\N` in the separate name fields and render blank; a present empty
description renders `code:`. This follows the recovered SQL's
`ISNULL(RTRIM(code) + ':' + description, '')`. If the journal includes
`dfeccom2`, both routes use it for the recovered `DFECCOM2` period filter;
blank values are excluded like SQL NULLs. Without it, they use normalized
`date`, whose mapping to `DFECCOM2` remains unverified. SQL collation/order,
populated result comparison, and exact layout remain unverified.

## Emit the CTBALC14 document drill-down

Export voucher movements for one account, annex, and document with:

```sh
contable ctbalc14 detalle journal.csv accounts.csv 2025-03 MN balance \
  121001 03 00042 FT F001-000123 --annexes annexes.csv \
  --tables general-tables.csv > ctbalc14.csv
typst compile --input data=ctbalc14.csv reports/ctbalc14.typ ctbalc14.pdf
```

Use `results` or `results-by-center` for the recovered P&L drill-downs. The
balance route filters the selected month. Both P&L routes include January
through the selected month of the same calendar year. All three select the
exact account, annex, document type, and number, split the selected currency
into debit and credit, include a final total row, and have no voucher-state
predicate. The `results-by-center` route follows its recovered SQL, which does
not add a cost-center predicate; it displays the center on each matching row.
The report shows posting date, center, document dates, area, glosa, and
reference annex. The optional annex and general-table catalogs add labels;
without them, output keeps raw codes.

The output follows the `sTrp=01/02/03` branches in recovered
`frmCTBALC14_Load`. If the journal includes `dfeccom2`, all three routes use
that exact legacy field for period selection and the displayed voucher date;
blank values are excluded like SQL NULLs. Without it, the command uses
normalized journal `date`, whose mapping to `DFECCOM2` remains unverified. SQL
collation, duplicate-key join behavior, the exact legacy layout, and comparison
against populated results remain unverified. The CTBALC16 voucher dialog has a
separate command below.

## Emit the CTBALC16 voucher detail

Export the recovered voucher header, detail rows, and optional attachment
metadata with:

```sh
contable ctbalc16 detalle CTCOMC.csv CTCOMD.csv UTFREC.csv 01 000001 \
  > ctbalc16.csv
typst compile --input data=ctbalc16.csv reports/ctbalc16.typ ctbalc16.pdf
```

Use `-` in place of `UTFREC.csv` when attachment metadata is unavailable. The
`CTCOMC.csv` must include `CSUBDIA`, `CCOMPRO`, `CFECCOM2`, `CFLAG`, `CGLOSA`,
`CORIG`, `CUSER`, `CSITUA`, `CCODMON`, `CTIPO`, `CTIPCAM`, `CTIPCOM`, `CHORA`,
and `CDATE`. `CTCOMD.csv` must include `DSUBDIA`, `DCOMPRO`, `DSECUE`, `DCUENTA`,
`DCODANE`, `DCENCOS`, `DDH`, `DUSIMPOR`, `DMNIMPOR`, `DTIPDOC`, `DNUMDOC`,
`DFECDOC2`, and `DXGLOSA`.
Export `UTFREC` with the fields described under
[voucher status and detail](#list-voucher-status-and-details). Use `\N` for
SQL NULL text values. When either source file includes `_deleted`, rows marked
`true` are ignored before header selection or detail totals.

The command selects the exact subjournal and voucher. It emits the header,
detail rows ordered by `DSECUE`, and separate MN/US debit and credit totals.
It maps `CSITUA=F` to `Finalizado` and other values to `Pendiente`, matching the
screen. The raw SQL query has no status or date filter. Optional UTFREC input
lists XML/PDF attachment numbers and whether each BLOB is present. CTBALC16
shows those controls only for origin `XM`; use the existing extraction route
for file bytes:

```sh
contable ctmovi02 adjuntos extraer UTFREC.csv XML 01 000001 01 voucher.xml
```

SQL collation, `DSECUE` ordering, header formatting, duplicate attachment
ordering, exact layout, and comparison with populated legacy results remain
unverified. Use CTBALC17 below to inspect one selected detail line.

## Emit the CTBALC17 voucher line detail

When the voucher detail selection identifies a line sequence, export its
recovered fields and catalog labels with:

```sh
contable ctbalc17 detalle CTCOMD.csv CTPLAN.csv CTANEX.csv CTTABL.csv \
  01 000001 0003 > ctbalc17.csv
typst compile --input data=ctbalc17.csv reports/ctbalc17.typ ctbalc17.pdf
```

Pass `-` for any unavailable label catalog. The selected detail still emits:
missing account or annex names stay blank, and missing Table 05, S1, or 26
labels show the raw cost-center, payment-method, or area code.

The CTCOMD SQL projection must include `DSECUE`, `DSUBDIA`, `DCOMPRO`,
`DCUENTA`, `DVANEXO`, `DCODANE`, `DCENCOS`, `DMEDPAG`, `DDH`, `DUSIMPOR`,
`DMNIMPOR`, `DTIPDOC`, `DNUMDOC`, `DFECDOC2`, `DFECVEN2`, `DXGLOSA`, `DAREA`,
`DVANEXO2`, `DCODANE2`, `DTIPDOR`, `DNUMDOR`, `DFECDO2`, `DTIPTAS`, `DIMPTAS`,
`DIMPBUS`, and `DIMPBMN`. The related SQL projections need `PCUENTA`, `PDESCRI`,
and `PTASA` from CTPLAN; `AVANEXO`, `ACODANE`, and `ADESANE` from CTANEX; and
`TCOD`, `TCLAVE`, and `TDESCRI` from CTTABL. Use `\N` for SQL NULL text
values. A full DBF export may include `_deleted`; when present, rows marked
`true` are excluded from all three label lookups.

The command selects the exact subjournal, voucher, and `DSECUE` sequence. It
resolves account and annex names, cost-center/payment/area labels, and the
exchange-rate description through Table 28 or 29 according to `PTASA`. The
recovered form uses blank account and annex names when those lookups return no
row. Its general-table label helper falls back to the raw code. The lookup
catalogs are optional in the CLI; pass `-` when one is unavailable. The
recovered query has no status or date filter and no ordering. A duplicate
selected line is rejected because the decompiled screen does not establish
which duplicate the SQL reader would display. Exact SQL text/date formatting,
query collation, layout, and comparison with populated SQL results remain
unverified.

## Emit the CTBALC18 level-3 document balance

For one level-3 posting account and annex, export document opening balances and
the selected month's movement with:

```sh
contable ctbalc18 detalle journal.csv accounts.csv 2025-03 MN 121001 03 00042 \
  --annexes annexes.csv > ctbalc18.csv
typst compile --input data=ctbalc18.csv reports/ctbalc18.typ ctbalc18.pdf
```

The command groups the account and annex's journal rows by document type and
number. Earlier periods carry a signed opening balance; the selected month
keeps debit and credit separate and derives the closing balance. The optional
annex catalog adds a name. If the journal has `dfeccom`, the command compares
its first four characters with the legacy `YYMM` cutoff, matching
`LEFT(DFECCOM,4)`. Otherwise, it derives that key from normalized `date`; this
fallback mapping remains unverified. The legacy query obtains document and due
dates with an unordered `TOP 1` lookup keyed by account, annex type, and
document; this implementation uses the first matching row in the normalized
CSV. SQL collation, populated SQL comparison, and printed layout remain open.

This implements the default `sTrp=01` query path. The alternate `sOPC=SS`
selection for `sTrp=02/03` is available with the P&L command below. SQL ordering,
populated SQL comparison, and exact printed layout remain open.

## Emit CTBALC18 profit-and-loss document balances

The P&L routes group one account and annex by document type and number. Route
`02` reports the account and annex. Route `03` adds one exact cost-center
filter. `acumulado` includes matching entries through the selected month with
a zero opening balance. `con-saldo-inicial` separates earlier months into a
signed opening balance and the selected month into debit and credit. The
recovered SQL compares `LEFT(DFECCOM,4)` with the selected `YYMM` period key.

```sh
contable ctbalc18 resultados journal.csv accounts.csv 2025-03 MN 02 acumulado \
  701001 03 00042 --annexes annexes.csv > ctbalc18-pyg.csv
contable ctbalc18 resultados journal.csv accounts.csv 2025-03 MN 03 con-saldo-inicial \
  701001 03 00042 CC001 --annexes annexes.csv > ctbalc18-pyg-center.csv
typst compile --input data=ctbalc18-pyg.csv reports/ctbalc18-resultados.typ \
  ctbalc18-pyg.pdf
```

The CSV records the selected month and its year separately. The route has no
voucher-state predicate. If the journal has `dfeccom`, the collector uses its
first four characters for the recovered monthly predicate; otherwise it
derives the key from normalized `date`, whose mapping remains unverified. The
first matching CSV row supplies dates for the unordered document-date lookup.
SQL collation, populated SQL comparison, and printed layout remain open.

## Emit the CTBALH11 account comparison by year

CTBALH11 compares monthly debit, credit, and net amounts between one and three
calendar years. It accepts an inclusive account range. Use `- -` to select the
first and last numeric active posting accounts in CTPLAN. Rows marked deleted
in CTPLAN are excluded when `_deleted` is present. The optional opening column
shows each selected year's January `BMNSALI` or `BUSSALI` on the first included
month for that year.

```sh
contable ctbalh11 CTPLAN.csv 2023-04 2025-09 MN 100000 799999 \
  --saldo-inicial CTBALH23.csv CTBALH24.csv CTBALH25.csv \
  --cierre 2023 CTCOMC23.csv CTCOMD23.csv \
  --cierre 2024 CTCOMC24.csv CTCOMD24.csv \
  --cierre 2025 CTCOMC25.csv CTCOMD25.csv > ctbalh11.csv
typst compile --root .. --input data=../ctbalh11.csv \
  reports/ctbalh11.typ ctbalh11.pdf
```

Each `CTBALH` export needs `BCUENTA`, `BFECPRO2`, and the selected currency's
opening, debit, and credit fields. Pass `--cierre YEAR CTCOMC.csv CTCOMD.csv`
for each year whose finalized closing vouchers should be applied. The recovered
query replaces December net with signed detail from finalized vouchers whose
number starts with `12`, when that year's header table contains a finalized
`99` subjournal voucher with the same prefix. It sums `DMNIMPOR` in both MN and
US modes. Without the year's closing exports, December net is debit minus
credit. The CSV records which years have closing exports and marks parity
partial. Exact dynamic columns, SQL collation, and comparison with populated SQL
results remain open.

When either closing export includes `_deleted`, rows marked deleted are omitted
from header selection and detail totals.

## Emit the CTBALA07 sums-and-balances report

CTBALA07 accepts a month and currency, then emits either monthly or accumulated
account balances. The accumulated mode uses journal `document_date` and the
voucher state CSV to include finalized entries. The monthly mode uses voucher
`date` and carries prior months in the selected calendar year into opening
balances. Optional order accounts and the investment, transfer, and result
columns follow the recovered report shape.

```sh
contable ctbala07 journal.csv accounts.csv states.csv 2025-03 MN mensual > ctbala07.csv
contable ctbala07 journal.csv accounts.csv states.csv 2025-03 MN acumulado > ctbala07-acumulado.csv
contable ctbala07 - accounts.csv - 2025-03 MN mensual \
  --balances CTBALH.csv --tables CTTABL.csv > ctbala07-sql.csv
typst compile --input data=ctbala07.csv --input columns=132 \
  reports/ctbala07.typ ctbala07.pdf
typst compile --input data=ctbala07.csv --input columns=80 \
  reports/ctbala07.typ ctbala07-80.pdf
```

Add `--incluir-cuentas-orden` to retain order accounts. The report reconstructs
amounts from finalized journal rows by default and replaces the legacy Excel
output with CSV and Typst. With `--balances` and `--tables`, it reads `CTBALH`
movement accumulators and the `TCOD=CG` include/exclude account prefixes from
`CTTABL`; monthly mode sums earlier period net movement and selected-month
debit/credit, while accumulated mode sums both through the selected period.
That path also emits the synthetic `X`/`RESULTADO` row when its closing result
is nonzero. It calculates the result from Table 13 (Nature) by default; pass
`--resultado funcion` to use Table 11. Monthly mode carries the prior month's
result as the opening balance. Accumulated mode uses a zero opening balance.
The CSV records this selection in `result_format`, and the Typst heading shows
it. The SQL path calculates the MN result from the selected Table 11 or 13
rubrics. In US mode, the recovered SQL subtracts `BUSDEBE` from itself, so the
report omits the zero synthetic result row. The native journal path calculates
from the selected currency's debit and credit totals. Other SQL result and
presentation parity remains unverified.
`JOURNAL` and `STATES` may be `-` in this mode. Nonzero `X` title accounts
receive debit and credit subtotals from matching account-code prefixes; the
title balance is netted after those amounts are aggregated. CSV marks these as
`title` rows and Typst labels them `Cuenta título`. The signed opening balance
is emitted separately from debit and credit: monthly mode carries prior-period
net movement into that field (debit positive, credit negative), and accumulated
mode leaves it at zero. Rows display `+` for chart levels 2 and 3, following
the recovered `PVNIVEL` expression. Fiscal-period mapping, exact date and
classification rules, populated SQL comparison, and printed layout remain
open.

The Typst `columns` input accepts `80` or `132` and defaults to `132`. The
132-column view uses one wide table. The 80-column view uses a portrait page
and splits balances and movements from the complementary transfer, asset, and
result columns. The manual does not show the legacy split or paper geometry;
this layout remains partial.

## Emit the CTMAYO02 Libro Mayor

Section 7.5.2 selects one currency, an inclusive account range, and either the
principal or movement glosa. The portable command emits CSV; Typst renders it
as a report:

```sh
contable ctmayo02 journal.csv accounts.csv states.csv MN 101001 129999 principal S > ctmayo02.csv
typst compile --input data=ctmayo02.csv \
  --input company_extended="Company S.A. — Razón Social Completa" \
  reports/ctmayo02.typ ctmayo02.pdf
```

Pass `-` for `STATES.csv` when selecting `movimientos`; `principal` reads the
voucher description from that file and `movimientos` reads the journal memo.
Use `N` to omit the extended company name. Optional reference catalogs follow
`--references COST_CENTERS|- ANNEXES|- DOCUMENT_TYPES|-`.

The recovered CTMAYO02 handler orders detail by account, subjournal, and
voucher, and excludes subjournal `00` from detail. The CSV port uses the
selected year's `00` debit and credit rows as each account's opening balance;
subjournal `92` remains a movement. Keep each journal file to one accounting
year. The report carries opening amounts into account and general totals and
marks parity partial because equivalence to the legacy account accumulators,
their signs, and the printed layout remains unverified. The extended company
name is supplied to Typst because a native company profile is not yet
represented in the CSV data model. Shared-ledger rows labeled `MN/US` contribute
the selected currency columns.

## Emit the CTMAYO07 ledger between months

The SQL form selects a currency, account range, inclusive month range, glosa,
and optional print date. The native command emits the selected currency as CSV
and a Typst report:

```sh
contable ctmayo07 journal.csv accounts.csv - MN \
  101 201 2025-01 2025-02 movimientos N - > ctmayo07.csv
typst compile --input data=ctmayo07.csv reports/ctmayo07.typ ctmayo07.pdf
```

Pass `STATES.csv` and select `principal` to use voucher descriptions. Set the
print-date flag to `S` and supply `YYYY-MM-DD` to include a report date. For
reference validation, optionally pass a cost-center path before `--references`,
then provide the annex and document-type CSV paths.
The native report filters journal movements to the selected inclusive months
and derives opening balances from earlier rows in the selected currency. Shared
ledger rows labeled `MN/US` contribute their selected currency columns. The
recovered SQL calculation, accumulator use, signs, ordering, and printed layout
remain unverified, so the output marks parity partial.

## Emit the CTMAYO08 ledger between ranges

The SQL form selects a currency, account range, inclusive month range, glosa,
and optional print date. It describes the output as movements without netting
account balances. The native command keeps debit and credit separate in CSV
and Typst:

```sh
contable ctmayo08 journal.csv accounts.csv - MN \
  101 201 2025-01 2025-02 movimientos N - > ctmayo08.csv
typst compile --input data=ctmayo08.csv reports/ctmayo08.typ ctmayo08.pdf
```

Pass `STATES.csv` and select `principal` to use voucher descriptions. Set the
print-date flag to `S` and supply `YYYY-MM-DD` to include a report date. For
reference validation, optionally pass a cost-center path before
`--references`, then provide the annex and document-type CSV paths.
The workpaper includes movement rows and separate debit and credit totals. Rows
labeled `MN/US` contribute the selected currency columns. It does not emit an
opening or net balance. The recovered query, opening rule, accumulator use,
ordering, and printed layout remain unverified, so the report marks parity
partial.

## Emit the CTMAYO06 summarized ledger

The SQL form selects a currency, month, inclusive account range, class-separated
sheets, heading mode, and one- or two-line spacing. The CSV workpaper groups
selected-currency journal activity from January through the selected month by
account and can split the report by the chart's account type:

```sh
contable ctmayo06 journal.csv accounts.csv MN 2025-06 \
  101 799 S 6.1 2 > ctmayo06.csv
typst compile --root . --input data=../ctmayo06.csv \
  reports/ctmayo06.typ ctmayo06.pdf
```

Use `standard` or `6.1` for the heading mode, and `1` or `2` for row spacing.
The form defaults to class-separated sheets and standard headings. The native
workpaper uses the shared validated ledger, reports per-account debit, credit,
and net movement totals, and includes selected currency columns from rows
labeled `MN/US`. It marks parity partial. The exact SQL accumulator, class
mapping, standard and 6.1 headings, and printed layout remain unverified.

## Emit the CTMAYO43 flat ledger between months

Set the visible columns with CTMAYO44, then emit the ledger for one currency
and an inclusive month range:

```sh
contable ctmayo44 disponibles
contable ctmayo44 plantilla > fields.csv
contable ctmayo44 mover fields.csv memo 1 > fields-glosa-first.csv
contable ctmayo43 journal.csv accounts.csv states.csv MN \
  2025-01 2025-12 principal N --fields fields-glosa-first.csv \
  > ctmayo43.csv
typst compile --input data=ctmayo43.csv reports/ctmayo43.typ ctmayo43.pdf
```

CTMAYO44 accepts `listar`, `agregar`, `quitar`, and `mover`. Each command reads
an optional `CONFIG.csv` (`-` selects the native template) and writes a new
configuration to standard output. Redirect it to a new file to preserve the
input. The template selects all nine native fields. CTMAYO43 reads those fields
in order and replaces Excel or text output with CSV and Typst. Set its order
account argument to `S` to include chart rows whose type is `O`, or `N` to omit
them. Pass `-` for the state path with `movimientos` glosa. Optional reference
validation uses `--cost-centers CSV|-` and
`--references ANNEXES|- DOCUMENT_TYPES|-`.

The recovered form exposes the currency, month range, glosa, order-account
checkbox, and CTMAYO44 field selector. Its query, field identifiers, saved
defaults, opening treatment, ordering, and printed layout are not established.
Rows labeled `MN/US` contribute the selected currency columns. The CSV/Typst
workpaper marks parity partial and emits only selected period movements without
an opening row or totals.

## Emit the CTMAYO01 bimonetary Libro Mayor

Section 7.5.1 selects an inclusive account range and one of the two glosa
sources. The report keeps MN and US movements and balances in separate columns.
The journal accepts `currency,amount` or `mn_amount,us_amount` columns. A row
with both amounts uses one workpaper row with `MN/US` in its currency field;
single-currency rows retain their `MN` or `US` label. Each movement records the
detail exchange rate from `DTIPCAM` when the journal export includes
`exchange_rate`. If the detail rate is blank, the report uses the selected
voucher's `exchange_rate` from the states CSV when supplied. Supply `-` for the
states path when selecting `movimientos` glosa without voucher metadata.

```sh
contable ctmayo01 journal.csv accounts.csv states.csv \
  ACCOUNT_START ACCOUNT_END principal S 2026-12-07 > ctmayo01.csv
typst compile --input data=ctmayo01.csv \
  --input company="Company name" \
  reports/libro-mayor-bimoneda.typ ctmayo01.pdf
```

Set the print-date flag to `N` and use `-` as the date to omit it. If journal
rows need reference validation, append the optional cost-center catalog before
`--references annexes.csv document-types.csv`. The CSV/Typst output is partial;
opening balances, ordering, signs, remaining printed columns, and populated
legacy comparison remain unverified. The native `libro-mayor-bimoneda`
command remains available with the same arguments.

## Emit the CTMAYO03 account-annex movement

Section 7.5.4 reports December movements by account and annex in MN and US for
an inclusive account range:

```sh
contable ctmayo03 journal.csv accounts.csv annexes.csv 2025-12 \
  121001 129999 --references centers.csv document-types.csv \
  > ctmayo03.csv
typst compile --root / --input data=ctmayo03.csv --input month=2025-12 \
  reports/ctmayo03.typ ctmayo03.pdf
```

Pass `-` for either optional reference catalog when it is not needed. The
annex catalog is required to name each account-annex group. The CSV lists
December journal rows with an annex, grouped by account and annex, then emits
an annex total. It accepts `currency,amount` or `mn_amount,us_amount` journal
columns. A dual-currency journal line fills both MN and US amount columns in one
movement row. It validates the journal, account references, and supplied annex
and document catalogs. It includes all rows in the selected month and does not
add a prior balance. The manual does not establish opening balances,
posting-state selection, signs, or printed layout, so the CSV and Typst report
mark parity as partial.

## Emit the CTMAYO04 summarized ledger

Section 7.5.6 groups the ledger at two digits, three digits, or full account
codes for a selected currency and inclusive month range:

```sh
contable ctmayo04 periods.csv states.csv journal.csv accounts.csv rates.csv \
  2025-01 2025-12 3 MN centers.csv --references annexes.csv document-types.csv \
  > ctmayo04.csv
typst compile --root / --input data=ctmayo04.csv \
  --input month-start=2025-01 --input month-end=2025-12 \
  --input digits=3 --input currency=MN \
  reports/ctmayo04.typ ctmayo04.pdf
```

The report includes each selected group's opening balance, monthly debit and
credit, and closing balance. The 2- and 3-digit modes require the matching
chart title account; 8 digits reports each posted chart account. The final
month must be consolidated, and the balance validator checks the period
history through it. The journal accepts `currency,amount` or
`mn_amount,us_amount` columns, and the report reads the selected native amount
without converting journal entries. The manual and recovered form establish
the digit choices and month range, but do not settle row inclusion,
carry-forward treatment, signs, or layout, so the output marks parity as partial.

## Emit the CTMAYO05 large-format ledger

Section 7.5.5 selects a currency, inclusive account range, glosa mode, and
whether to print the report date:

```sh
contable ctmayo05 journal.csv accounts.csv states.csv MN 101001 129999 ambas S 2025-12-31 > ctmayo05.csv
typst compile --root / --input data=ctmayo05.csv --input currency=MN --input glosa=ambas reports/ctmayo05.typ ctmayo05.pdf
```

Use `principal`, `movimientos`, or `ambas`. The principal glosa comes from
the voucher state file; the movement glosa comes from journal rows. Pass `-`
for the states file when selecting movement glosas only. Use `N -` to omit
the date, or `S YYYY-MM-DD` to print the supplied date. The ledger includes
all selected journal rows, including rows labeled `MN/US`, and calculates a
running balance in the selected currency. Exact columns, ordering, date
defaults, and legacy parity remain unverified, so the report marks itself
partial.

## Maintain budgets with CTPRES30

Section 9.1 maintains a monthly budget by cost center/account or by profit-and-
loss account. A CSV row represents one account and month:

```csv
period,currency,basis,cost_center,statement,account,amount
2025-01,MN,cost-center,001,,601001,1200.00
2025-01,MN,income,,13,601001,1200.00
2025-01,MN,income,,,601002,900.00
```

Create an empty budget file and add or edit rows by writing a new file:

```sh
contable ctpres30 inicializar > budget.csv
contable ctpres30 agregar budget.csv accounts.csv cost-centers.csv \
  2025-01 MN cost-center 001 - 601001 1200.00 \
  --general-tables general-tables.csv > budget-next.csv
contable ctpres30 modificar budget-next.csv accounts.csv cost-centers.csv \
  2025-01 MN cost-center 001 - 601001 1350.00 \
  --general-tables general-tables.csv > budget-updated.csv
```

Use `income` with statement `11` (function), `13` (nature), `21` (alternate
function), or `23` (alternate nature) to scope a budget row to one format. Use
statement `-` for one account-month amount that applies to each P&L format
assigned to that account. Do not mix a format-neutral row with format-scoped
rows for the same account, currency, and month. Set cost center to `-` for
income budgets; set statement to `-` for cost-center budgets. Account
eligibility comes from the chart's cost-center flag or income-statement format
assignments.
Cost-center codes come from `cost-centers.csv`. `listar` accepts optional
period, basis, center, and account filters. `exportar` writes the complete
file. `eliminar` takes the same key fields as `agregar` without the amount.

Import mode `overwrite` replaces matching keys; `new-only` keeps existing
rows and adds only new keys. The input file uses the same seven columns:

```sh
contable ctpres30 importar budget.csv budget-input.csv accounts.csv \
  cost-centers.csv overwrite --general-tables general-tables.csv \
  > budget-updated.csv
```

The budget file holds one currency, matching the legacy General Table 93MONPRE
setting. Pass `--general-tables CTG.csv` to validate that every budget row uses
the configured `MN` or `US` currency. Without the option, standalone CSV
maintenance trusts the budget file's currency. The legacy CTPRES30 form
requires an active MONPRE setting before it opens. The native `period` field
uses `YYYY-MM`; the exact legacy encoding
of six-character `PR_MES2` is not recovered. Amounts are nonnegative and have
at most two decimals. A format-neutral income row follows the manual's old
maintenance model, which records one amount per account and month. How legacy
reports apply that amount when an account has multiple P&L formats remains
unverified. The manual's Shift+arrow bulk-entry gesture is replaced by explicit
CSV rows for each account and month. This command maintains budgets; it does not
emit the execution report in section 9.4. The period mapping remains partial.

The SQL menu's CTPRES31 name exposes the same CSV workflow. Its recovered
screen offers overwrite-existing and new-only import choices; select the
matching policy explicitly:

```sh
contable ctpres31 importar budget.csv budget-input.csv accounts.csv \
  cost-centers.csv overwrite > budget-updated.csv
contable ctpres31 importar budget-updated.csv budget-input.csv accounts.csv \
  cost-centers.csv new-only > budget-with-new-rows.csv
```

This replaces the Excel sheet with the seven-column native budget CSV. The
recovered SQL form's exact workbook columns and database update behavior remain
unknown, so this mapping is partial.

Use the legacy CTPRES11 name for the monthly, MN-only budget workflow (§9.2):

```sh
contable ctpres11 inicializar > budget.csv
contable ctpres11 agregar budget.csv accounts.csv cost-centers.csv \
  2025-01 001 601001 1200.00 > budget-next.csv
contable ctpres11 agregar budget-next.csv accounts.csv cost-centers.csv \
  2025-01 XXXXXX 701001 4500.00 > budget-income.csv
contable ctpres11 listar budget-income.csv 2025-01 XXXXXX
```

The manual's `XXXXXX` center means the budget belongs to the account rather
than a cost center. CTPRES11 maps that row to a format-neutral income budget;
an ordinary center maps to a cost-center budget. Both use the shared CTPRES30
CSV schema and validation, so CTPRES30 reports can read them without a second
budget store. `listar`, `exportar`, `importar`, `modificar`, and `eliminar`
use the same shared schema. CTPRES11 fixes the currency to MN, as the manual
specifies. The native period is `YYYY-MM`; the exact six-character legacy
`PR_MES2` mapping remains unrecovered, and populated legacy parity has not
been compared.

## Report budgets with CTPRES13

Section 9.3 reports budget amounts for an inclusive month range in MN or US.
It can keep cost centers as separate breaks. Use the sale rate for the selected
date when the report currency differs from the budget currency:

```sh
contable ctpres13 budget.csv accounts.csv cost-centers.csv rates.csv \
  MN 2025-01 2025-12 2025-12-31 S 1 > ctpres13.csv
typst compile --root / --input data=ctpres13.csv \
  reports/ctpres13.typ ctpres13.pdf
```

Pass `-` for `RATES.csv` and `RATE_DATE` when source and report currencies are
the same. Use `N` to combine centers by account; `S` keeps each center and adds
center totals. Set spacing to `1` or `2`. The CSV uses one column per selected
month and includes account names and monthly and overall totals. It marks
parity as partial. The exact `PR_MES2` mapping, legacy conversion precision,
account ordering, and printed layout remain unverified.

## Compare budget execution with CTPRES12

Section 9.4 compares the selected month's budget and execution with the
accumulated amounts through that month. The output uses the selected month as
the limit and accumulates from January of that year:

```sh
contable ctpres12 budget.csv journal.csv accounts.csv cost-centers.csv rates.csv \
  MN 2025-06 2025-06-30 8 S 001 099 1 > ctpres12.csv
typst compile --root / --input data=ctpres12.csv reports/ctpres12.typ ctpres12.pdf
```

Choose `2`, `3`, or `8` account digits. With `S`, CTPRES12 uses cost-center
budgets and requires an inclusive center range; with `N`, it uses income-format
budgets and combines by account. If the report currency differs from the budget
currency, pass the selected month's rate date and a rates CSV. The budget is
converted with the US sale rate. Pass `-` for unused center or rate paths and
dates. Percentages show execution as a share of budget, so budget equals 100%.

The workpaper sums the current journal's selected-currency rows through the
month limit. The journal accepts `currency,amount` or `mn_amount,us_amount`
columns, and the report reads the selected native currency amount without
converting journal execution. Its native sign convention treats accounts
beginning with `7` as credit-normal and other accounts as debit-normal, and it
uses the journal date.
The manual does not define these calculation details, opening treatment,
consolidated-voucher selection, account ordering, or the printed layout. The
report marks parity partial.

## Report monthly budget execution with CTPRES40

CTPRES40 compares finalized execution and budget by month from January through
the selected limit. It supports the recovered center range or checklist, the
unclassified-account option, and account grouping by Table 12 or 72 rubric. The
command writes a long-form CSV for Typst:

```sh
contable ctpres40 budget.csv journal.csv states.csv accounts.csv cost-centers.csv rates.csv \
  MN 2025-06 2025-06-30 001 099 > ctpres40.csv
typst compile --root / --input data=ctpres40.csv reports/ctpres40.typ ctpres40.pdf
```

For a checked center list, pass `- -` in place of the center range and provide
a CSV with a `code` column:

```sh
contable ctpres40 budget.csv journal.csv states.csv accounts.csv cost-centers.csv rates.csv \
  MN 2025-06 2025-06-30 - - --selected-centers selected-centers.csv > ctpres40.csv
```

`--include-unclassified` uses the recovered all-account mode: it includes
cost-center accounts even when `PINGEGR` is unset and classifies every included
account code starting with `7` as income; other codes are expenses.
`--rubric-table 12 GENERAL_TABLES.csv` groups by imported `cost_format`, while
`--rubric-table 72 GENERAL_TABLES.csv` groups by
`alternate_costs_format`. The catalog must use `table,code,name` columns.

Without `--include-unclassified`, the chart must retain the imported
`legacy_PINGEGR` column, and the report includes only cost-center accounts
classified as income (`I`) or expense (`G`). With the flag, all cost-center
accounts use the recovered prefix rule: account codes beginning with `7` are
income; all others are expenses. Both modes use finalized voucher rows after
checking their stored hashes and balance.
The report matches journal and status rows by date, subjournal, and voucher.
This keeps reused voucher numbers in another year separate while the report
accumulates execution from January through the selected month. It rejects a
subjournal/voucher pair with more than one date within a year.
Income credits and expense debits increase their respective totals. Income
debits and expense credits reduce them. The month percentage is
`100 - execution × 100 / budget`; the accumulated percentage is
`execution × 100 / budget - 100`. A zero budget yields zero percent.

Pass `- -` for rates and rate date when the budget and output currencies match.
Otherwise, the supplied US sale rate converts each budget row at the selected
date. Journal execution accepts `currency,amount` or `mn_amount,us_amount` rows
and selects the requested currency's stored amount. The SQL-specific currency
pairing, annual scope, exchange-day mapping, rounding, and printed layout remain
unverified. CSV rows and the Typst report mark this route partial.

## Build the CTPCDCB consolidated-balance workpaper

CTPCDCB exposes a month, currency, exchange-rate day, cost-center range, and
reference-annex range. Its recovered code writes separate cost-by-account and
reference-annex balance sections. Use the native workpaper with exported budget,
journal, account, center, annex, and CTANAR data:

```sh
contable ctpcdcb budget.csv journal.csv accounts.csv cost-centers.csv rates.csv \
  CTANAR.csv annexes.csv MN 2025-06 2025-06-30 001 099 000001 999999 \
  > ctpcdcb.csv
typst compile --root / --input data=ctpcdcb.csv reports/ctpcdcb.typ ctpcdcb.pdf
```

Pass `-` for an unused rate file and rate date, or pass `- -` for the full
reference-annex range. The cost section uses CTPRES12's budget and journal
calculations with eight-digit accounts, the selected month, and the center
range. The balance section groups the selected `A1MNSALDO` or `A1USSALDO`
field from CTANAR by `A1VANEXO`, `A1CODANE`, and `A1CUENTA`; this is the
current balance in the supplied CTANAR snapshot and is not recalculated for the
selected month. It includes every matching CTANAR account because the recovered
cash-and-bank account selection is unknown. Currency conversion, exact account
eligibility, balance formulas, legacy grouping, and printed layout remain
unverified; both output formats mark parity partial.

## Report budget execution with sign change using CTPRES17

Section 9.5 uses the same month, currency, account depth, cost-center break,
and rate-day controls as the budget execution report, but displays the balance
to execute with a negative sign:

```sh
contable ctpres17 budget.csv journal.csv accounts.csv cost-centers.csv rates.csv \
  MN 2025-06 2025-06-30 8 S 001 099 1 > ctpres17.csv
typst compile --root / --input data=ctpres17.csv reports/ctpres17.typ ctpres17.pdf
```

The command shares CTPRES12's budget and execution selection. It calculates
the signed balance as execution minus budget and its percentage as that
balance divided by budget, so an unspent balance is negative. The manual says
the percentage changes sign but does not define its formula. Account signs,
journal-date selection, opening treatment, voucher status selection, and
legacy layout remain unverified; the report marks parity partial.

## Compare budget and profit and loss with CTPRES15

Section 9.6 compares account-based budget entries with the selected month's
profit and loss statement. Choose function or nature and its standard or
alternate format:

```sh
contable ctpres15 periods.csv states.csv budget.csv journal.csv accounts.csv \
  formats.csv rates.csv - - - MN 2025-06 2025-06-30 funcion standard S \
  > ctpres15.csv
typst compile --root / --input data=ctpres15.csv \
  reports/ctpres15.typ ctpres15.pdf
```

Use `funcion` or `naturaleza`, `standard` or `alternate`, and `S` to show
account details or `N` to show only format totals. The command maps these
choices to Tables 11, 13, 21, and 23. Use `-` for an unused exchange-rate date
or optional cost-center, annex, and document-type files. When budget and report
currencies differ, provide the rate date and the rate CSV. The report contains
monthly budget and journal amounts, their variance, and execution as a share of
budget. Its CSV and Typst output mark parity partial. The legacy account signs,
consolidated-voucher selection, annual accumulation, conversion precision,
variance formula, and printed layout remain unverified.

## Report analytical budget execution with CTPRES16

Section 9.7 compares budget and journal execution through an inclusive month
limit and an account range. It supports summary, summary with detail, and
detailed output, with account levels and break digits selected for the view:

```sh
contable ctpres16 budget.csv journal.csv accounts.csv rates.csv \
  MN 2025-06 2025-06-30 auto detail 2 2 3 600000 699999 N \
  "Gastos administrativos" "Área de soporte" > ctpres16.csv
typst compile --root / --input data=ctpres16.csv \
  reports/ctpres16.typ ctpres16.pdf
```

Pass `-` for an unused rate file or rate date. Select `income` or
`cost-center` when the budget file contains both bases; `auto` accepts a file
with only one. The workpaper shows the budget accumulated through the limit,
execution before the limit month, execution in that month, execution total,
remaining budget, and execution as a percentage of budget. If the currencies
differ, the command converts budget amounts with the selected daily sale rate.
Journal execution reads the selected native currency from `currency,amount` or
`mn_amount,us_amount` rows; it does not convert journal amounts.
For `income` budgets, rows from each stored statement format are summed by
account because the recovered CTPRES16 form has no statement-format selector.
The CSV and Typst report mark parity partial: that aggregation choice, journal
date and opening-balance treatment, account signs, selection of finalized
vouchers, budget and conversion rules, positive-balance behavior, and printed
layout still need comparison with a populated legacy result.

## Maintain project budgets with CPPROA01

Sections 9.8 and 9.8.1 require project and partida annexes. The native CSV
stores both annex type codes with the project, year, month, partida, and the MN
and US amounts:

```sh
contable cpproa01 inicializar > project-budget.csv
contable cpproa01 agregar project-budget.csv annexes.csv R PROY001 0000 00 D PART001 \
  60000.00 2000.00 > project-budget-next.csv
contable cpproa01 agregar project-budget-next.csv annexes.csv R PROY001 2025 01 D PART001 \
  5000.00 150.00 > project-budget-updated.csv
contable cpproa01 reporte project-budget-updated.csv annexes.csv R PROY001 PROY999 \
  > cpproa01.csv
typst compile --root / --input data=cpproa01.csv \
  reports/cpproa01.typ cpproa01.pdf
```

The example types `R` and `D` follow the manual's example; pass the types
configured for your project and partida annexes. The report takes the project
type because the project range must select a single annex type. Enter the
overall total as year `0000`, month `00`. For each project/partida, the sum of
all monthly rows cannot exceed that total in either currency. The command also
supports modify, delete, exact consultation, search, list, export, and CSV
import. Its report CSV and Typst output mark parity partial: General Table 93
control setup, the original spreadsheet layout, and exact report sorting still
need comparison with populated legacy data. Enter the `0000/00` total before its
monthly rows; the command needs the total to validate the cap after each
change. The separate §9.8.2 CTPROA05 execution report is not part of this
command.

## Report project budget execution with CTPROA05

CTPROA05 implements the separate execution report in §9.8.2. It reads the
project budgets maintained by CPPROA01, the voucher journal and state files,
the chart of accounts, cost centers, annexes, and consolidation status:

```sh
contable ctproa05 periods.csv states.csv project-budget.csv journal.csv \
  accounts.csv cost-centers.csv annexes.csv R PROY001 2025-01 001 099 MN \
  > ctproa05.csv
typst compile --root / --input data=ctproa05.csv \
  reports/ctproa05.typ ctproa05.pdf
```

The selected month must have a consolidation preview or be within the
definitive close. The command verifies finalized voucher hashes through month
end and reads the selected project's rows using the chart's project and
reference-partida annex types. It reports annual total,
selected-month and year-to-date budgets, selected-month and year-to-date
execution, and the year-to-date budget balance in MN or US. Cost-center bounds
are inclusive; use `- -` to include all centers. Execution is combined across
the selected center range by partida.

The CSV and Typst output mark parity partial. The native report signs execution
as debit minus credit and calculates balance as budget-to-date minus
execution-to-date. The recovered routine exposes corresponding monthly,
accumulated, and total fields, but the original sign formulas, account and
center accumulation, and exact printed layout remain unverified. No populated
legacy result was supplied for comparison.

## Update legacy detraction codes with CTDETRA01

CTDETRA01 applies the recovered 3-to-5 digit mapping to CSV exports of the
general table, chart accounts, annexes, and voucher details. It updates
`TCLAVE` only where `TCOD=28`, plus `AC_CTASDET`, `ATASDET`, and `DTIPTAS`:

```sh
contable ctdetr01 migrar CTTABE.csv accounts.csv annexes.csv CCD.csv migrated/
contable ctdetra01 migrar CTTABE.csv accounts.csv annexes.csv CCD.csv migrated-sql/
```

Each input must expose the corresponding legacy column names. The command
rewrites each input as CSV under the same filename in a new output directory
and leaves the source files intact. The output directory's parent must exist.
The output directory must not already exist. Deleted rows keep their field
values. Re-running the command on migrated files leaves the five-digit codes
intact. The migration updates only the 26 code pairs recovered from CTDETRA01;
it does not rebuild the full
Table 28 description/rate catalog or change native purchase-posting behavior.

## Transfer configuration between installations

Package the native configuration CSV files for transfer to another Contable
installation, following manual section 12.13.1:

```sh
contable transferir-configuracion exportar contable-config-31 \
  accounts.csv annexes.csv exchange-rates.csv general-tables.csv
contable transferir-configuracion verificar contable-config-31
contable transferir-configuracion cargar contable-config-31 receiving-company
```

The output directory contains those four CSV files and `manifest.csv`. The
manifest records each file's byte length and SHA-256 digest. Export requires a
new output directory whose parent already exists; source files stay unchanged.
Export, verification, and loading check CSV syntax, required columns, file
lengths, and hashes. Loading verifies the package before creating a new dataset
directory containing all four CSVs and the manifest. The destination directory
must not exist, and its parent must already exist. Use the destination CSV paths
as inputs on the receiving installation. Loading does not merge into an existing
dataset.

The legacy CTMANT02 name accepts the same native bundle operations:

```sh
contable ctmant02 exportar contable-config-31 \
  accounts.csv annexes.csv exchange-rates.csv general-tables.csv
contable ctmant02 verificar contable-config-31
contable ctmant02 cargar contable-config-31 receiving-company
```

Manual §12.13.1 and the recovered CTMANT02 form describe transferring the same
four catalogs to a selected unit and directory. The portable route writes a
CSV bundle and manifest instead of legacy DBF files; exact DBF filenames and
layout remain unported.

## Back up a dataset with CTBACK01

Create a compressed, verifiable snapshot of one dataset directory:

```sh
contable ctback01 crear company-2025 company-2025.zip
contable ctback01 verificar company-2025.zip
```

Back up several company/year datasets in one run with a selection CSV:

```csv
company,year,dataset
alpha,2024,data/alpha/2024
alpha,2025,data/alpha/2025
beta,2025,data/beta/2025
```

```sh
contable ctback01 crear-lote backup-selection.csv backup-output
```

Each dataset path is relative to the selection file. Company values are
filename slugs made from letters, digits, hyphens, and underscores. The year
uses four digits. The output directory must be new; the command writes one
`COMPANY-YEAR.zip` archive for each row and removes the new directory if any
archive fails.

The source directory represents one company and accounting year. The archive
preserves its relative file paths and includes a CSV manifest with each file's
byte length and SHA-256 digest. Creation refuses an existing archive, a backup
path inside its source directory, symbolic links, non-regular files, and files
that change while the archive is being written. Keep the dataset idle during
backup so its files describe one consistent accounting state.

This is the CSV-native CTBACK01 workflow. It produces one ZIP archive per
dataset directory. Batch mode covers the manual's company and year selection.
The legacy routine's separate DBF archive groups and exact archive names are
not reproduced.

## Restore a dataset with CTBACK01

Restore a CSV-native backup into a new dataset directory:

```sh
contable ctback01 restaurar company-2025.zip company-2025-restored
```

The command prints the number of restored files and the destination path after
it verifies the archive. It checks every member against the manifest before it
creates the destination, then checks each file again while writing. It refuses
an existing destination and removes the new directory if a write fails. The
manifest stays in the archive; the restored directory contains only the
dataset files. Restore does not merge data into an existing dataset.

## Show product and dataset information

Show Contable's version and the canonical path to an existing directory used
as a dataset root:

```sh
contable acerca ./data/company
```

The command requires a directory and writes a CSV with `product`, `version`,
and `dataset_directory` rows. The version comes from the Cargo package
metadata.

## Configure SUNAT credentials and query an electronic invoice

Create or update the CTSEGS CONSUT settings row and validate its OAuth
credentials without sending an invoice query:

```sh
contable ctprxm plantilla > ctprxm-settings.csv
export CONTAB_SUNAT_SOL_USER=sol-user
read -rsp 'SUNAT SOL password: ' CONTAB_SUNAT_SOL_PASSWORD
printf '\n'
export CONTAB_SUNAT_SOL_PASSWORD
export CONTAB_SUNAT_CLIENT_ID=client-id
read -rsp 'SUNAT client secret: ' CONTAB_SUNAT_CLIENT_SECRET
printf '\n'
export CONTAB_SUNAT_CLIENT_SECRET
contable ctprxm guardar ctprxm-settings.csv ctprxm-settings-next.csv \
  20100066603 CONTAB_SUNAT_SOL_USER CONTAB_SUNAT_SOL_PASSWORD \
  CONTAB_SUNAT_CLIENT_ID CONTAB_SUNAT_CLIENT_SECRET - - DUBU
contable ctprxm validar ctprxm-settings-next.csv 20100066603 \
  > sunat-credentials.csv
export CONTAB_SUNAT_SETTINGS_CSV=ctprxm-settings-next.csv
export CONTAB_SUNAT_RUC=20100066603
```

`plantilla` writes the CTSEGS columns. `guardar` reads the credential columns
as environment-variable names, checks the SOL values, validates OAuth, and
writes or updates the CONSUT row in a new CSV. It keeps secret values out of
CSV and preserves other rows. Rows use service code and company RUC as their
key. `listar` displays the saved references and audit fields. `validar
SETTINGS.csv RUC` reads the CONSUT row, requests a short-lived OAuth token,
and emits an authorization status without writing the token. The older
`ctprxm validar` command continues to validate environment-configured
credentials. Pass `-` for either URL to store SUNAT's default endpoint.

Select the saved settings for REST and SOAP requests with
`CONTAB_SUNAT_SETTINGS_CSV`. Set `CONTAB_SUNAT_RUC` to the configured company
for REST requests, and `CONTAB_SUNAT_SOAP_RUC` for SOAP requests. The existing
REST and SOAP environment variables remain available when no settings CSV is
selected. Blank API and token URLs use SUNAT's default endpoints. CTSEGS
field mapping and environment-reference storage are implemented; exact
legacy audit date formatting, helper request behavior, and populated SQL
result parity remain unverified.

`CONTAB_SUNAT_RUC` selects the company credentials. The RUC argument to
`sunat cpe consultar` still identifies the invoice issuer.

After selecting the saved settings or exporting the REST credentials, query
one electronic invoice:

```sh
contable sunat cpe consultar 20100066603 01 F001 749 29/06/2018 236.00 \
  > cpe-result.csv
```

The CSV repeats the queried CPE fields and contains SUNAT's result codes, their
recovered Spanish descriptions, and any observations. `parity_status` is
`partial`. A response with
`success=false` is still written to CSV; HTTP and authentication failures exit
with an error. The CSV writes one row per observation and one blank observation
row when there are none. Unknown status codes keep their raw code and have a
blank description.

The command follows the REST request and OAuth client-credentials flow in
[SUNAT's consultation manual](https://cpe.sunat.gob.pe/sites/default/files/inline-files/Manual-de-Consulta-Integrada-de-Comprobante-de-Pago-por-ServicioWEB_v2.pdf).
The default API base is
`https://api.sunat.gob.pe/v1/contribuyente/contribuyentes`; the default token
base is `https://api-seguridad.sunat.gob.pe/v1/clientesextranet`. Set
`CONTAB_SUNAT_API_BASE_URL` or `CONTAB_SUNAT_TOKEN_BASE_URL` to use another
provider. Each base URL must use HTTPS. The token base must end before the
client ID path segment.

The command accepts RUC, document type, series, number, issue date, and amount.
It requires an 11-digit RUC, a two-character document type, a valid
`dd/MM/yyyy` date, and a nonnegative amount with up to eight integer and two
decimal digits. The request timeout is five seconds.

The older SOAP checker is available separately:

```sh
export CONTAB_SUNAT_SOAP_RUC=20100066603
export CONTAB_SUNAT_SOAP_USERNAME=sol-user
read -rsp 'SUNAT SOAP password: ' CONTAB_SUNAT_SOAP_PASSWORD
export CONTAB_SUNAT_SOAP_PASSWORD
printf '\n'
contable sunat cpe consultar-soap 20100066603 01 F001 749 6 20100066603 \
  29/06/2018 236.00 '' > cpe-soap-result.csv
```

The SOAP command sends the recovered `validaCDPcriterios` fields in their
legacy order with a WS-Security username token over HTTPS. It writes the input
fields and SUNAT status code/message as one CSV row. `CONTAB_SUNAT_SOAP_RUC`,
`CONTAB_SUNAT_SOAP_USERNAME`, and `CONTAB_SUNAT_SOAP_PASSWORD` provide the
Clave SOL RUC, secondary username, and password. The SOAP UsernameToken joins
the RUC and secondary username in its `Username` field. `CONTAB_SUNAT_SOAP_URL`
overrides the service URL. The default is
`https://e-factura.sunat.gob.pe/ol-it-wsconsvalidcpe/billValidService`, listed
in [SUNAT's web services catalog](https://orientacion.sunat.gob.pe/01-servicios-web-disponibles).
This credential format follows the [SUNAT programmer manual](https://cpe.sunat.gob.pe/sites/default/files/inline-files/manual_programador%20%281%29.pdf).

Both paths mark output `partial`: live legacy comparisons, service behavior
under configured credentials, and exact user-visible parity have not been
verified.

`CONTAB_SUNAT_CLIENT_ID` and `CONTAB_SUNAT_CLIENT_SECRET` hold the SUNAT API
credentials. The client secret is not accepted as a command-line argument.
SOAP credentials are read from the environment and are not accepted as command
arguments.
