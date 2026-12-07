#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/ctdocu18.csv") }
#let rows = csv(source)
#if rows.len() < 2 { panic("CTDOCU18 CSV needs a header and criteria row") }
#let headings = rows.first()
#let expected = (
  "record_type", "parity", "balance_level", "form", "glosa_mode",
  "page_by_account", "print_datetime", "printed_at", "date_start", "date_end",
  "account_start", "account_end", "account", "account_name", "date",
  "subjournal", "voucher", "sequence", "document_type", "document_number",
  "document_date", "due_date", "glosa", "mn_debit", "mn_credit",
  "mn_balance", "us_debit", "us_credit", "us_balance",
)
#if headings.len() != expected.len() or headings.zip(expected).any(((actual, expected)) => actual != expected) {
  panic("CSV columns do not match the CTDOCU18 contract")
}
#let data-rows = rows.slice(1)
#let criteria-rows = data-rows.filter(row => row.at(0) == "criteria")
#if criteria-rows.len() != 1 { panic("CTDOCU18 needs one criteria row") }
#let criteria = criteria-rows.first()
#if criteria.at(1) != "partial" { panic("CTDOCU18 criteria row is missing its partial marker") }
#if criteria.at(2) not in ("2", "3") { panic("Invalid balance level") }
#if criteria.at(3) not in ("chico", "grande") { panic("Invalid report form") }
#if criteria.at(4) not in ("principal", "movimiento") { panic("Invalid glosa mode") }
#if criteria.at(5) not in ("S", "N") { panic("Invalid account pagination option") }
#if criteria.at(6) not in ("S", "N") { panic("Invalid print date option") }
#let date-pattern = regex("^[0-9]{4}-[0-9]{2}-[0-9]{2}$")
#if criteria.at(8).match(date-pattern) == none or criteria.at(9).match(date-pattern) == none or criteria.at(8) > criteria.at(9) {
  panic("Invalid selected date range")
}
#let amount-pattern = regex("^-?[0-9]+[.][0-9]{2}$")
#let report-rows = data-rows.filter(row => row.at(0) != "criteria")
#for row in report-rows {
  if row.len() != expected.len() or row.at(1) != "partial" {
    panic("CTDOCU18 row is malformed or missing its partial marker")
  }
  if row.at(0) not in ("account_opening", "detail", "account_total", "grand_total") {
    panic("Invalid CTDOCU18 record type " + row.at(0))
  }
  for amount in row.slice(23, 29) {
    if amount.match(amount-pattern) == none {
      panic("Invalid CTDOCU18 amount " + amount)
    }
  }
}
#let account-index = 12
#let account-name-index = 13
#let date-index = 14
#let subjournal-index = 15
#let voucher-index = 16
#let document-type-index = 18
#let document-number-index = 19
#let document-date-index = 20
#let due-date-index = 21
#let glosa-index = 22
#let amount-indices = (23, 24, 25, 26, 27, 28)
#let account-rows = report-rows.filter(row => row.at(0) != "grand_total")
#let account-groups = ()
#for row in account-rows {
  if account-groups.len() == 0 or account-groups.last().account != row.at(account-index) {
    account-groups.push((
      account: row.at(account-index),
      account_name: row.at(account-name-index),
      entries: (),
    ))
  }
  account-groups.last().entries.push(row)
}
#let grand-total = report-rows.filter(row => row.at(0) == "grand_total")
#if grand-total.len() != 1 { panic("CTDOCU18 needs one grand total row") }
#let grand-total = grand-total.first()
#let record-label(row) = if row.at(0) == "account_opening" {
  "Saldo anterior"
} else if row.at(0) == "account_total" {
  "Saldo de la cuenta"
} else if row.at(0) == "grand_total" {
  "Total general"
} else {
  row.at(date-index)
}
#let account-cells(row) = (
  [#record-label(row)],
  [#row.at(subjournal-index)-#row.at(voucher-index)],
  [#row.at(document-type-index) #row.at(document-number-index)],
  [#row.at(document-date-index)],
  [#row.at(due-date-index)],
  [#row.at(glosa-index)],
  [#row.at(23)], [#row.at(24)], [#row.at(25)],
  [#row.at(26)], [#row.at(27)], [#row.at(28)],
)
#let columns = if criteria.at(3) == "grande" {
  (0.75in, 0.62in, 0.82in, 0.7in, 0.7in, 2fr, 0.72in, 0.72in, 0.72in, 0.72in, 0.72in, 0.72in)
} else {
  (0.62in, 0.55in, 0.68in, 0.58in, 0.58in, 1.5fr, 0.58in, 0.58in, 0.62in, 0.58in, 0.58in, 0.62in)
}
#let alignments = (left, left, left, left, left, left, right, right, right, right, right, right)
#set document(title: "Estado de cuenta por nivel · CTDOCU18")
#set page(
  paper: if criteria.at(3) == "grande" { "a3" } else { "a4" },
  flipped: true,
  numbering: "1",
  margin: (x: 1cm, y: 1cm),
)
#set text(size: if criteria.at(3) == "grande" { 8pt } else { 6pt })
#align(center)[#text(size: 15pt, weight: "bold")[Estado de cuenta por nivel · CTDOCU18]]
#align(center)[Nivel de saldo #criteria.at(2) · Cuentas #criteria.at(10)–#criteria.at(11)]
#align(center)[Fechas de comprobante #criteria.at(8)–#criteria.at(9) · Glosa: #criteria.at(4)]
#if criteria.at(6) == "S" { align(right)[Fecha y hora de emisión: #criteria.at(7)] }
#v(5pt)
#text(size: 7pt)[Trabajo parcial. Voucher date filters the journal. Currency balances stay separate. Balance signs, legacy selection, and printed layout remain unverified.]
#v(7pt)
#if account-groups.len() == 0 {
  align(center)[No hay movimientos para las cuentas y fechas seleccionadas.]
} else {
  for (group-index, group) in account-groups.enumerate() {
    if criteria.at(5) == "S" and group-index > 0 { pagebreak(weak: true) }
    align(left)[#text(size: 10pt, weight: "bold")[#group.account · #group.account_name]]
    table(
      columns: columns,
      align: alignments,
      stroke: none,
      inset: (x: 2pt, y: 2pt),
      table.header(repeat: true,
        [*Fecha / saldo*], [*Comp.*], [*Documento*], [*Fecha doc.*], [*Vencimiento*],
        [*Glosa*], [*MN debe*], [*MN haber*], [*MN saldo*],
        [*US debe*], [*US haber*], [*US saldo*],
      ),
      ..group.entries.map(row => account-cells(row)).flatten(),
    )
    v(5pt)
  }
}
#align(left)[#text(size: 10pt, weight: "bold")[Total general]]
table(
  columns: columns,
  align: alignments,
  stroke: none,
  inset: (x: 2pt, y: 2pt),
  table.header(repeat: true,
    [*Fecha / saldo*], [*Comp.*], [*Documento*], [*Fecha doc.*], [*Vencimiento*],
    [*Glosa*], [*MN debe*], [*MN haber*], [*MN saldo*],
    [*US debe*], [*US haber*], [*US saldo*],
  ),
  ..account-cells(grand-total),
)
