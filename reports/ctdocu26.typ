#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/ctdocu26.csv") }
#let rows = csv(source)
#if rows.len() < 2 { panic("CTDOCU26 CSV needs a header and criteria row") }
#let expected = (
  "record_type", "parity", "project_dimension", "currency", "date_start", "date_end",
  "project_type", "project_code", "project_name", "account", "account_name", "cost_center",
  "opening_debit", "opening_credit", "period_debit", "period_credit", "ending_debit", "ending_credit",
)
#if rows.first().len() != expected.len() or rows.first().zip(expected).any(((actual, wanted)) => actual != wanted) {
  panic("CSV columns do not match the CTDOCU26 contract")
}
#let records = rows.slice(1)
#let criteria-rows = records.filter(row => row.at(0) == "criteria")
#if criteria-rows.len() != 1 { panic("CTDOCU26 needs one criteria row") }
#let criteria = criteria-rows.first()
#if criteria.at(1) != "partial" or criteria.at(2) not in ("anexo", "referencia") or criteria.at(3) not in ("MN", "US") {
  panic("Invalid CTDOCU26 criteria")
}
#let date-pattern = regex("^[0-9]{4}-[0-9]{2}-[0-9]{2}$")
#if criteria.at(4).match(date-pattern) == none or criteria.at(5).match(date-pattern) == none or criteria.at(4) > criteria.at(5) {
  panic("Invalid CTDOCU26 date range")
}
#let amount-pattern = regex("^-?[0-9]+[.][0-9]{2}$")
#let data-rows = records.filter(row => row.at(0) != "criteria")
#if data-rows.len() == 0 { panic("CTDOCU26 needs a balance row") }
#for row in data-rows {
  if row.len() != expected.len() or row.at(1) != "partial" {
    panic("CTDOCU26 row is malformed or missing its partial marker")
  }
  if row.at(0) not in ("account_balance", "project_total", "grand_total") {
    panic("Invalid CTDOCU26 record type " + row.at(0))
  }
  for amount in row.slice(12, 18) {
    if amount.match(amount-pattern) == none { panic("Invalid CTDOCU26 amount " + amount) }
  }
}
#let detail-rows = data-rows.filter(row => row.at(0) == "account_balance")
#let total-rows = data-rows.filter(row => row.at(0) == "project_total")
#let grand-rows = data-rows.filter(row => row.at(0) == "grand_total")
#if grand-rows.len() != 1 { panic("CTDOCU26 needs one grand total") }
#let columns = (0.78fr, 0.68fr, 1.45fr, 0.75fr, 1.45fr, 0.75fr, 0.75fr, 0.75fr, 0.75fr, 0.75fr, 0.75fr)
#let alignments = (left, left, left, left, left, right, right, right, right, right, right)
#let cells(row) = (
  [#row.at(6)], [#row.at(7)], [#row.at(8)], [#row.at(9)], [#row.at(10)],
  [#row.at(12)], [#row.at(13)], [#row.at(14)], [#row.at(15)], [#row.at(16)], [#row.at(17)],
)
#let table-rows(rows) = table(
  columns: columns,
  align: alignments,
  stroke: none,
  inset: (x: 2pt, y: 2pt),
  table.header(repeat: true,
    [*Tipo anexo*], [*Proyecto*], [*Nombre*], [*Cuenta*], [*Descripción*],
    [*Inicio debe*], [*Inicio haber*], [*Período debe*], [*Período haber*],
    [*Cierre debe*], [*Cierre haber*],
  ),
  ..rows.map(row => cells(row)).flatten(),
)
#set document(title: "Balance por proyecto · CTDOCU26")
#set page(paper: "a4", flipped: true, margin: (x: 1cm, y: 1cm))
#set text(size: 8pt)
#align(center)[#text(size: 15pt, weight: "bold")[Balance por proyecto · CTDOCU26]]
#align(center)[Dimensión #criteria.at(2) · Moneda #criteria.at(3) · Fechas #criteria.at(4)–#criteria.at(5)]
#v(6pt)
#text(size: 7pt)[Trabajo parcial. La dimensión elegida representa el proyecto; las fechas usan la fecha del comprobante; los saldos usan debe menos haber. El código recuperado usa DFECCOM2 y no permite confirmar estas equivalencias, la selección de estado ni la fórmula exacta.]
#v(8pt)
#if detail-rows.len() == 0 {
  align(center)[No hay movimientos para los criterios seleccionados.]
} else {
  table-rows(detail-rows)
}
#v(8pt)
#align(left)[#text(weight: "bold")[Totales por proyecto]]
#if total-rows.len() > 0 { table-rows(total-rows) }
#v(8pt)
#align(left)[#text(weight: "bold")[Total general]]
table-rows(grand-rows)
