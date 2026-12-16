#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/ctbalc18-results.csv") }
#let rows = csv(source)
#let expected = (
  "record_type", "parity", "route", "scope", "year", "selected_month",
  "currency", "account", "account_name", "annex_type", "annex",
  "annex_name", "cost_center", "document_type", "document_number",
  "document", "document_date", "due_date", "opening_balance", "debit",
  "credit", "closing_balance",
)
#if rows.len() < 2 { panic("CTBALC18 results CSV needs a header and criteria row") }
#if rows.first().len() != expected.len() or rows.first().zip(expected).any(((actual, expected)) => actual != expected) {
  panic("CSV columns do not match the CTBALC18 results contract")
}
#let criteria = rows.at(1)
#if criteria.len() != expected.len() or criteria.at(0) != "criteria" or criteria.at(1) != "partial" {
  panic("CTBALC18 results criteria is malformed or lacks its partial marker")
}
#if criteria.at(2) not in ("02", "03") or criteria.at(3) not in ("acumulado", "con-saldo-inicial") or criteria.at(4).match(regex("^[0-9]{4}$")) == none or criteria.at(5).match(regex("^[0-9]{4}-(0[1-9]|1[0-2])$")) == none or criteria.at(6) not in ("MN", "US") or criteria.at(7) == "" or criteria.at(9) == "" or criteria.at(10) == "" {
  panic("CTBALC18 results criteria has an invalid selection")
}
#if criteria.at(2) == "03" and criteria.at(12) == "" { panic("CTBALC18 route 03 needs a cost center") }
#if criteria.at(2) == "02" and criteria.at(12) != "" { panic("CTBALC18 route 02 cannot have a cost center") }
#let amount-pattern = regex("^-?[0-9]+[.][0-9]{2}$")
#let records = rows.slice(2)
#if records.len() == 0 or records.last().at(0) != "total" {
  panic("CTBALC18 results CSV needs a final total row")
}
#let total = records.last()
#if total.len() != expected.len() or total.at(1) != "partial" or total.at(15) != "TOTAL" or total.at(2) != criteria.at(2) or total.at(3) != criteria.at(3) or total.at(4) != criteria.at(4) or total.at(5) != criteria.at(5) or total.at(6) != criteria.at(6) or total.at(7) != criteria.at(7) or total.at(9) != criteria.at(9) or total.at(10) != criteria.at(10) or total.at(12) != criteria.at(12) {
  panic("CTBALC18 results total does not match the selected criteria")
}
#for amount in total.slice(18, 22) {
  if amount.match(amount-pattern) == none { panic("Invalid CTBALC18 results total " + amount) }
}
#let documents = records.slice(0, records.len() - 1)
#for row in documents {
  if row.len() != expected.len() or row.at(0) != "document" or row.at(1) != "partial" {
    panic("CTBALC18 results document is malformed or lacks its partial marker")
  }
  if row.at(2) != criteria.at(2) or row.at(3) != criteria.at(3) or row.at(4) != criteria.at(4) or row.at(5) != criteria.at(5) or row.at(6) != criteria.at(6) or row.at(7) != criteria.at(7) or row.at(9) != criteria.at(9) or row.at(10) != criteria.at(10) or row.at(12) != criteria.at(12) {
    panic("CTBALC18 results document does not match the selected criteria")
  }
  for amount in row.slice(18, 22) {
    if amount.match(amount-pattern) == none { panic("Invalid CTBALC18 results amount " + amount) }
  }
}
#let company = sys.inputs.at("company", default: "")
#let report-title = if criteria.at(2) == "02" {
  "Estado de Ganancias y Pérdidas · resumen por documento · CTBALC18"
} else {
  "Estado de Ganancias y Pérdidas por Centro de Costo · CTBALC18"
}
#let annex-label = if criteria.at(11) == "" { criteria.at(9) + "-" + criteria.at(10) } else { criteria.at(9) + "-" + criteria.at(10) + ": " + criteria.at(11) }
#let cells(row) = (
  [#row.at(15)], [#row.at(16)], [#row.at(17)], [#row.at(18)],
  [#row.at(19)], [#row.at(20)], [#row.at(21)],
)
#set document(title: report-title)
#set page(numbering: "1", margin: (x: 1.2cm, y: 1.2cm))
#set text(size: 9pt)
#if company != "" { align(center)[#text(size: 11pt, weight: "bold")[#company]] }
#align(center)[#text(size: 13pt, weight: "bold")[#report-title]]
#align(center)[Año: #criteria.at(4) · Mes seleccionado: #criteria.at(5) · Moneda: #criteria.at(6)]
#align(center)[Cuenta: #criteria.at(7) · #criteria.at(8) · Anexo: #annex-label]
#if criteria.at(2) == "03" { align(center)[Centro de costo: #criteria.at(12)] }
#v(5pt)
#text(fill: red)[Paridad parcial: el corte mensual usa los primeros cuatro caracteres de DFECCOM cuando el CSV incluye dfeccom; la fecha normalizada es una alternativa no verificada. Las fechas de documento provienen de la primera fila CSV para una consulta heredada TOP 1 sin orden. La presentación heredada no se ha comparado.]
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
#align(right)[*Total* · Saldo inicial: #total.at(18) · Debe: #total.at(19) · Haber: #total.at(20) · Saldo: #total.at(21)]
