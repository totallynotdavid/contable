#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/ctcobr80.csv") }
#let rows = csv(source)
#if rows.len() < 2 { panic("CTCOBR80 CSV needs a header and criteria row") }
#let expected = (
  "record_type", "parity", "month", "account_start", "account_end", "currency",
  "subtotal_option", "spacing", "source_row", "account", "name", "account_type",
  "annex_type", "annex", "annex_name", "balance",
)
#if rows.first().len() != expected.len() or rows.first().zip(expected).any(((actual, expected)) => actual != expected) {
  panic("CSV columns do not match the CTCOBR80 contract")
}
#let records = rows.slice(1)
#let criteria-rows = records.filter(row => row.at(0) == "criteria")
#if criteria-rows.len() != 1 { panic("CTCOBR80 needs one criteria row") }
#let criteria = criteria-rows.first()
#if criteria.at(1) != "partial" { panic("CTCOBR80 criteria row is missing its partial marker") }
#if criteria.at(5) not in ("MN", "US") { panic("Invalid CTCOBR80 currency") }
#if criteria.at(6) not in ("none", "2", "3", "2+3", "4") { panic("Invalid CTCOBR80 subtotal option") }
#if criteria.at(7) not in ("1", "2") { panic("Invalid CTCOBR80 line spacing") }
#let data-rows = records.filter(row => row.at(0) != "criteria")
#let amount-pattern = regex("^-?[0-9]+\\.[0-9]{2}$")
#for row in data-rows {
  if row.len() != expected.len() or row.at(1) != "partial" {
    panic("CTCOBR80 row is malformed or missing its partial marker")
  }
  if row.at(0) not in ("detail", "subtotal") {
    panic("Invalid CTCOBR80 record type " + row.at(0))
  }
  if row.at(15).match(amount-pattern) == none { panic("Invalid CTCOBR80 balance " + row.at(15)) }
}
#let title = "Transferencia de saldos mensuales · CTCOBR80"
#let cell(row, index) = if row.at(0) == "subtotal" {
  text(weight: "bold")[#row.at(index)]
} else {
  row.at(index)
}
#let row-inset = if criteria.at(7) == "2" { 6pt } else { 3pt }
#set document(title: title)
#set page(paper: "a4", flipped: true, numbering: "1", margin: (x: 1.2cm, y: 1.3cm))
#set text(size: 8pt)
#align(center)[#text(size: 15pt, weight: "bold")[#title]]
#align(center)[Mes #criteria.at(2) · Moneda #criteria.at(5) · Cuentas #criteria.at(3)–#criteria.at(4)]
#align(center)[Subtotales: #criteria.at(6)]
#v(6pt)
#if data-rows.filter(row => row.at(0) == "detail").len() == 0 {
  align(center)[No hay saldos para los filtros indicados.]
} else {
  table(
    columns: (0.8fr, 0.8fr, 2.5fr, 0.7fr, 0.75fr, 2fr, 1.15fr),
    align: (left, left, left, center, left, left, right),
    stroke: none,
    inset: (x: 3pt, y: row-inset),
    table.header(repeat: true,
      [*Tipo*], [*Cuenta*], [*Descripción*], [*Tipo cuenta*], [*Anexo*], [*Nombre anexo*], [*Saldo*],
    ),
    ..data-rows.map(row => (
      cell(row, 0), cell(row, 9), cell(row, 10), cell(row, 11),
      cell(row, 13), cell(row, 14), cell(row, 15),
    )).flatten(),
  )
}
#v(6pt)
#align(left)[#text(size: 8pt, weight: "bold")[Aviso: la selección de filas, subtotales y presentación con CONCAR no están verificadas.]]
