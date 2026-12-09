#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/ctbala08.csv") }
#let rows = csv(source)
#let report-title = sys.inputs.at(
  "report_title",
  default: "Balance de comprobación · CTBALA08",
)
#if rows.len() < 2 { panic("CTBALA08 CSV needs a header and criteria row") }
#let headings = rows.first()
#let expected = (
  "record_type", "parity", "month", "account_start", "account_end", "currency",
  "subtotal_option", "spacing", "account", "name", "account_type", "level",
  "debit", "credit", "debit_balance", "credit_balance", "extended_company_name",
)
#if headings.len() != expected.len() or headings.zip(expected).any(((actual, expected)) => actual != expected) {
  panic("CSV columns do not match the CTBALA08 contract")
}
#let records = rows.slice(1)
#let criteria_rows = records.filter(row => row.at(0) == "criteria")
#if criteria_rows.len() != 1 { panic("CTBALA08 needs one criteria row") }
#let criteria = criteria_rows.first()
#if criteria.at(1) != "partial" { panic("CTBALA08 criteria row is missing its partial marker") }
#if criteria.at(5) not in ("MN", "US") { panic("Invalid CTBALA08 currency") }
#if criteria.at(6) not in ("none", "2", "3", "2+3", "4") { panic("Invalid CTBALA08 subtotal option") }
#if criteria.at(7) not in ("1", "2") { panic("Invalid CTBALA08 line spacing") }
#let data-rows = records.filter(row => row.at(0) != "criteria")
#let details = data-rows.filter(row => row.at(0) != "grand_total")
#let grand-totals = data-rows.filter(row => row.at(0) == "grand_total")
#if grand-totals.len() != 1 { panic("CTBALA08 needs one grand total row") }
#let amount-pattern = regex("^-?[0-9]+\\.[0-9]{2}$")
#for row in data-rows {
  if row.len() != expected.len() or row.at(1) != "partial" {
    panic("CTBALA08 row is malformed or missing its partial marker")
  }
  if row.at(0) not in ("detail", "subtotal", "grand_total") {
    panic("Invalid CTBALA08 record type " + row.at(0))
  }
  for value in (row.at(12), row.at(13), row.at(14), row.at(15)) {
    if value.match(amount-pattern) == none { panic("Invalid CTBALA08 amount " + value) }
  }
}
#let cell(row, index) = if row.at(0) in ("subtotal", "grand_total") {
  text(weight: "bold")[#row.at(index)]
} else {
  row.at(index)
}
#let row-inset = if criteria.at(7) == "2" { 6pt } else { 3pt }
#set document(title: report-title)
#set page(paper: "a4", flipped: true, numbering: "1", margin: (x: 1.2cm, y: 1.3cm))
#set text(size: 8pt)
#align(center)[#text(size: 15pt, weight: "bold")[#report-title]]
#if criteria.at(16) not in ("", "-") {
  align(center)[#criteria.at(16)]
}
#align(center)[Mes #criteria.at(2) · Moneda #criteria.at(5) · Cuentas #criteria.at(3)–#criteria.at(4)]
#align(center)[Subtotales: #criteria.at(6)]
#v(6pt)
#if details.len() == 0 {
  align(center)[No hay movimientos para el período y los filtros indicados.]
} else {
  table(
    columns: (0.85fr, 1.05fr, 2.7fr, 0.7fr, 0.65fr, 1.25fr, 1.25fr, 1.25fr, 1.25fr),
    align: (left, left, left, center, center, right, right, right, right),
    stroke: none,
    inset: (x: 3pt, y: row-inset),
    table.header(repeat: true,
      [*Tipo*], [*Cuenta*], [*Descripción*], [*Tipo cuenta*], [*Nivel*],
      [*Debe*], [*Haber*], [*Saldo debe*], [*Saldo haber*],
    ),
    ..details.map(row => (
      cell(row, 0), cell(row, 8), cell(row, 9), cell(row, 10), cell(row, 11),
      cell(row, 12), cell(row, 13), cell(row, 14), cell(row, 15),
    )).flatten(),
    ..grand-totals.map(row => (
      cell(row, 0), cell(row, 8), cell(row, 9), cell(row, 10), cell(row, 11),
      cell(row, 12), cell(row, 13), cell(row, 14), cell(row, 15),
    )).flatten(),
  )
}
#v(6pt)
#align(left)[#text(size: 8pt, weight: "bold")[Aviso: la paridad de cálculos y presentación con CONCAR no está verificada.]]
