#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/ctbalc18.csv") }
#let rows = csv(source)
#let expected = (
  "record_type", "parity", "month", "currency", "account", "account_name",
  "annex_type", "annex", "annex_name", "document_type", "document_number",
  "document", "document_date", "due_date", "opening_balance", "debit",
  "credit", "closing_balance",
)
#if rows.len() < 2 { panic("CTBALC18 CSV needs a header and criteria row") }
#if rows.first().len() != expected.len() or rows.first().zip(expected).any(((actual, expected)) => actual != expected) {
  panic("CSV columns do not match the CTBALC18 contract")
}
#let criteria = rows.at(1)
#if criteria.len() != expected.len() or criteria.at(0) != "criteria" or criteria.at(1) != "partial" {
  panic("CTBALC18 criteria is malformed or lacks its partial marker")
}
#if criteria.at(2).match(regex("^[0-9]{4}-(0[1-9]|1[0-2])$")) == none or criteria.at(3) not in ("MN", "US") or criteria.at(4) == "" or criteria.at(6) == "" or criteria.at(7) == "" {
  panic("CTBALC18 criteria has an invalid selection")
}
#let amount-pattern = regex("^-?[0-9]+[.][0-9]{2}$")
#let records = rows.slice(2)
#if records.len() == 0 or records.last().at(0) != "total" {
  panic("CTBALC18 CSV needs a final total row")
}
#let total = records.last()
#if total.len() != expected.len() or total.at(1) != "partial" or total.at(11) != "TOTAL" or total.at(2) != criteria.at(2) or total.at(3) != criteria.at(3) or total.at(4) != criteria.at(4) or total.at(6) != criteria.at(6) or total.at(7) != criteria.at(7) {
  panic("CTBALC18 total does not match the selected criteria")
}
#for amount in total.slice(14, 18) {
  if amount.match(amount-pattern) == none { panic("Invalid CTBALC18 total " + amount) }
}
#let documents = records.slice(0, records.len() - 1)
#for row in documents {
  if row.len() != expected.len() or row.at(0) != "document" or row.at(1) != "partial" {
    panic("CTBALC18 document row is malformed or lacks its partial marker")
  }
  if row.at(2) != criteria.at(2) or row.at(3) != criteria.at(3) or row.at(4) != criteria.at(4) or row.at(6) != criteria.at(6) or row.at(7) != criteria.at(7) {
    panic("CTBALC18 document does not match the selected criteria")
  }
  for amount in row.slice(14, 18) {
    if amount.match(amount-pattern) == none { panic("Invalid CTBALC18 amount " + amount) }
  }
}
#let company = sys.inputs.at("company", default: "")
#let annex-label = if criteria.at(8) == "" { criteria.at(6) + "-" + criteria.at(7) } else { criteria.at(6) + "-" + criteria.at(7) + ": " + criteria.at(8) }
#let cells(row) = (
  [#row.at(11)], [#row.at(12)], [#row.at(13)], [#row.at(14)],
  [#row.at(15)], [#row.at(16)], [#row.at(17)],
)
#set document(title: "Saldo por anexo y documento · CTBALC18")
#set page(numbering: "1", margin: (x: 1.2cm, y: 1.2cm))
#set text(size: 9pt)
#if company != "" { align(center)[#text(size: 11pt, weight: "bold")[#company]] }
#align(center)[#text(size: 14pt, weight: "bold")[Saldo por anexo y documento · CTBALC18]]
#align(center)[Periodo: #criteria.at(2) · Moneda: #criteria.at(3) · Cuenta: #criteria.at(4) · #criteria.at(5)]
#align(center)[Anexo: #annex-label]
#v(5pt)
#text(fill: red)[Paridad parcial: el corte mensual usa los primeros cuatro caracteres de DFECCOM cuando el CSV incluye dfeccom; la fecha normalizada es una alternativa no verificada. La fecha de documento heredada usa TOP 1 sin orden. El modo opcional de solo movimientos y la presentación heredada no se han comparado.]
#v(7pt)
#if documents.len() == 0 {
  align(center)[No hay documentos para los criterios seleccionados.]
} else {
  table(
    columns: (2.2fr, 1fr, 1fr, 1.2fr, 1.2fr, 1.2fr, 1.2fr),
    align: (left, left, left, right, right, right, right),
    stroke: none,
    inset: (x: 3pt, y: 3pt),
    table.header(repeat: true,
      [*Documento*], [*Fecha doc.*], [*Vencimiento*], [*Saldo inicial*],
      [*Debe*], [*Haber*], [*Saldo*],
    ),
    ..documents.map(row => cells(row)).flatten(),
  )
}
#align(right)[*Total* · Saldo inicial: #total.at(14) · Debe: #total.at(15) · Haber: #total.at(16) · Saldo: #total.at(17)]
