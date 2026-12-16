# Contable

Contable is a Rust port of the Concar accounting software, under development.
It uses CSV for accounting data and Typst for reports. Its current journal
checks and account totals cover only part of the original system.

```sh
cargo install --path .
```

```sh
contable journal-check journal.csv accounts.csv
```

- Enter vouchers, check each currency independently, and summarize movements.
- Create opening voucher templates with CTMOVI25 or map prior balances to a new
  PCGE with CTUTIL30.
- Emit cumulative account balances through a consolidated month.
- Identify monthly vouchers with a zero other-account credit through CTVARI06.
- Report monthly general balances and movements with Typst.
- Prepare a historical and adjusted general-balance report with Typst.
- Report monthly and year-to-date profit and loss account activity with Typst.
- Analyze profit and loss account activity by rubric, with optional ACM accounts.
- Emit a readable bimonetary Libro Mayor with Typst.
- Summarize monthly ledger movements by account with CTMAYO06 and Typst.
- Summarize a selected month's journal by subjournal and account prefix with
  CTDIAR05 and Typst.
- Maintain Format 3.9 intangible account mappings in CSV and emit its Typst
  report.
- Maintain Format 3.15 account levels in CSV and emit its Typst report.
- Maintain yearly Format 3.16 capital and shareholder settings in CSV and emit
  its Typst report.
- Maintain and emit user-defined financial ratios from account and rubric operands.
- Emit the partial CTAREA04 monthly cash-movement workpaper with Typst.
- Summarize monthly cost-center activity by Table 12 rubric with Typst.
- Compare cost-center activity by Table 12 rubric through a selected month.
- Emit account-annex balance reports in one or both currencies with Typst.
- Emit annex and cost-center statements with Typst.
- Emit account statements by reference annex with Typst.
- Emit annual reference-annex, cost-center, and account workpapers with Typst.
- Graph selected financial-statement accounts or rubrics by period with
  CTGRAF01.
- Emit account-level statements by balance level with Typst.
- Emit columnar annex/account balances in MN, US, or both with Typst.
- Maintain monthly cost-center and profit-and-loss budgets in CSV.
- Report monthly budgets in MN or US with CTPRES13 and Typst.
- Compare budget execution with CTPRES12 and CTPRES17, and compare execution
  by function or nature with CTPRES15; all have Typst reports.
- Report analytical budget execution with CTPRES16 and Typst.
- Maintain project and partida budgets in MN and US with CPPROA01 and Typst.
- Report project budget execution by month and cost-center range with CTPROA05
  and Typst.
- Maintain additional PLE 14.1 sales records in CSV with CTCPL510.
- Consult, search, and modify generated sales-register rows with CTREGV12.
- Prepare the 14.1 sales-register workpaper and Typst report with CTREGV13.
- Prepare the export sales-register workpaper and Typst report with CTREGV21.
- Review the state-assumed IGV sales register with CTREGV16 and Typst.
- Prepare the legacy SUNAT export-register workpaper with CTREGV17 and Typst.
- Emit the bimonetary sales register with CTREGV18 and Typst.
- Emit the standard sales and income register with CTREGV33 and Typst.
- Review monthly sales with CTCPL510 additions through CTPLEC22 and Typst.
- Generate a partial PLE 14.1 sales file and CSV/Typst review with CTCPL514.
- Generate PLE 5.1, 5.2, and 6.1 text files from a consolidated journal and
  voucher map.
- Prefill current-month PLE 8.2 fields from CTGND rows and emit the reviewed
  non-domiciled purchase register.
- Generate a partial monthly purchase-register workpaper with CTREGC27.
- Review monthly PDB exchange rates with CTPDB04 and Typst.
- Consult, search, and modify generated purchase archives with CTREGC22.
- Emit a partial purchase-register review with CTREGC23 and Typst.
- Emit a compact internal purchase-register report with CTREGC34 and Typst.
- Emit a purchase-register report with deduction details through CTREGC44 and
  Typst.
- Prepare a partial CTREGC45 reintegro workpaper from reviewed CSV amounts and
  render it with Typst.
- Emit the partial CTREGC04 small bimonetary purchase workpaper from the monthly
  archive and reviewed conversion values.
- Compare stored monthly purchase totals by provider with a partial CSV/Typst
  workpaper.
- Report configured automatic account activity by annex with running balances.
- Maintain bank account records in CSV and validate their chart accounts.
- Create new exercises with CTUTIL05 options 1, 2, and 3 using CSV catalogs in
  a year-specific directory.
- Emit partial corporate bank-balance totals with CTBANC03 and Typst.
- Emit partial compact bank-account balances with CTBANC04 and Typst.
- Import Concar charts of accounts and preserve legacy DBF data.
- Create and verify compressed CSV dataset backups with CTBACK01.
- Generate a chart of accounts with Typst.

See the [manual](docs/readme.md) for workflows, CSV formats, architecture, and
the legacy binary analysis.
