#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/ctbalc14.csv") }
#let rows = csv(source)
#let expected = (
  "record_type", "parity", "month", "currency", "mode", "account", "account_name",
  "annex_type", "annex", "annex_name", "document_type", "document_number",
  "subjournal", "voucher", "date", "cost_center", "cost_center_name", "debit",
  "credit", "document_date", "due_date", "area", "area_name", "glosa",
  "reference_annex",
)
#if rows.len() < 2 { panic("CTBALC14 CSV needs a header and criteria row") }
#if rows.first().len() != expected.len() or rows.first().zip(expected).any(((actual, expected)) => actual != expected) {
  panic("CSV columns do not match the CTBALC14 contract")
}
#let criteria = rows.at(1)
#if criteria.len() != expected.len() or criteria.at(0) != "criteria" or criteria.at(1) != "partial" {
  panic("CTBALC14 criteria is malformed or lacks its partial marker")
}
#if criteria.at(2).match(regex("^[0-9]{4}-(0[1-9]|1[0-2])$")) == none or criteria.at(3) not in ("MN", "US") or criteria.at(5) == "" or criteria.at(10) == "" or criteria.at(11) == "" {
  panic("CTBALC14 criteria has an invalid selection")
}
#let amount-pattern = regex("^-?[0-9]+[.][0-9]{2}$")
#let date-pattern = regex("^[0-9]{4}-[0-9]{2}-[0-9]{2}$")
#let records = rows.slice(2)
#if records.len() == 0 or records.last().at(0) != "total" {
  panic("CTBALC14 CSV needs a final total row")
}
#let total = records.last()
#if total.len() != expected.len() or total.at(1) != "partial" or total.at(12) != "X" or total.at(15) != "TOTAL" or total.at(2) != criteria.at(2) or total.at(3) != criteria.at(3) or total.at(5) != criteria.at(5) or total.at(10) != criteria.at(10) or total.at(11) != criteria.at(11) {
  panic("CTBALC14 total does not match the selected criteria")
}
#for amount in total.slice(17, 19) {
  if amount.match(amount-pattern) == none { panic("Invalid CTBALC14 total " + amount) }
}
#let movements = records.slice(0, records.len() - 1)
#for row in movements {
  if row.len() != expected.len() or row.at(0) != "movement" or row.at(1) != "partial" {
    panic("CTBALC14 movement row is malformed or lacks its partial marker")
  }
  if row.at(2) != criteria.at(2) or row.at(3) != criteria.at(3) or row.at(4) != criteria.at(4) or row.at(5) != criteria.at(5) or row.at(7) != criteria.at(7) or row.at(8) != criteria.at(8) or row.at(9) != criteria.at(9) or row.at(10) != criteria.at(10) or row.at(11) != criteria.at(11) {
    panic("CTBALC14 movement does not match the selected criteria")
  }
  if row.at(14).match(date-pattern) == none { panic("Invalid CTBALC14 journal date " + row.at(14)) }
  for amount in row.slice(17, 19) {
    if amount.match(amount-pattern) == none { panic("Invalid CTBALC14 amount " + amount) }
  }
}
#let company = sys.inputs.at("company", default: "")
#let annex = if criteria.at(7) == "" and criteria.at(8) == "" { criteria.at(9) } else if criteria.at(8) == "" { criteria.at(7) } else if criteria.at(9) == "" { criteria.at(7) + "-" + criteria.at(8) } else { criteria.at(7) + "-" + criteria.at(8) + ": " + criteria.at(9) }
#let label(code, name) = if code == "" { name } else if name == "" { code } else { code + ": " + name }
#let document(row) = if row.at(10) == "" and row.at(11) == "" { "" } else if row.at(10) == "" { row.at(11) } else if row.at(11) == "" { row.at(10) } else { row.at(10) + "-" + row.at(11) }
#let cells(row) = (
  [#row.at(12)], [#row.at(13)], [#row.at(14)], [#label(row.at(15), row.at(16))],
  [#row.at(17)], [#row.at(18)], [#document(row)], [#row.at(19)], [#row.at(20)],
  [#label(row.at(21), row.at(22))], [#row.at(23)], [#row.at(24)],
)
#set document(title: "Detalle por documento · CTBALC14")
#set page(width: 29.7cm, height: 21cm, numbering: "1", margin: (x: 1cm, y: 0.9cm))
#set text(size: 8pt)
#if company != "" { align(center)[#text(size: 11pt, weight: "bold")[#company]] }
#align(center)[#text(size: 14pt, weight: "bold")[#criteria.at(4) · CTBALC14]]
#align(center)[Periodo: #criteria.at(2) · Moneda: #criteria.at(3) · Cuenta: #criteria.at(5) · #criteria.at(6)]
#align(center)[Anexo: #annex · Documento: #document(criteria)]
#v(4pt)
#text(fill: red)[Paridad parcial: se usa dfeccom2 cuando está disponible; si falta, se usa date y su equivalencia con DFECCOM2 no está verificada. El orden SQL y la presentación heredada no se han comparado con resultados poblados.]
#v(5pt)
#if movements.len() == 0 {
  align(center)[No hay movimientos para los criterios seleccionados.]
} else {
  table(
    columns: (0.7fr, 1fr, 1fr, 1.6fr, 1fr, 1fr, 1.3fr, 1fr, 1fr, 1.4fr, 2fr, 1fr),
    align: (left, left, left, left, right, right, left, left, left, left, left, left),
    stroke: none,
    inset: (x: 2pt, y: 2.5pt),
    table.header(repeat: true,
      [*Subdiario*], [*Comprobante*], [*Fecha comp.*], [*Centro costo*],
      [*Debe*], [*Haber*], [*Documento*], [*Fecha doc.*], [*Vencimiento*],
      [*Área*], [*Glosa*], [*Anexo ref.*],
    ),
    ..movements.map(row => cells(row)).flatten(),
  )
}
#align(right)[*Total* · Debe: #total.at(17) · Haber: #total.at(18)]
