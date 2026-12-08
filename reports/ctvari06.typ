#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/ctvari06.csv") }
#let rows = csv(source)
#if rows.len() < 2 { panic("CTVARI06 CSV needs a header and criteria row") }
#let headings = rows.first()
#let expected = (
  "record_type", "parity", "month", "subjournal_filter", "currency",
  "date", "subjournal", "voucher", "description", "balance_debit",
  "balance_credit", "other_debit", "other_credit", "review_candidate",
)
#if headings.len() != expected.len() or headings.zip(expected).any(((actual, expected)) => actual != expected) {
  panic("CSV columns do not match the CTVARI06 contract")
}
#let data-rows = rows.slice(1)
#let criteria-rows = data-rows.filter(row => row.at(0) == "criteria")
#if criteria-rows.len() != 1 { panic("CTVARI06 needs one criteria row") }
#let criteria = criteria-rows.first()
#if criteria.at(1) != "partial" { panic("CTVARI06 criteria row is missing its partial marker") }
#let report-rows = data-rows.filter(row => row.at(0) != "criteria")
#let detail-rows = report-rows.filter(row => row.at(0) == "detail")
#let total-rows = report-rows.filter(row => row.at(0) == "grand_total")
#if total-rows.len() != 1 or report-rows.last().at(0) != "grand_total" {
  panic("CTVARI06 needs one final grand-total row")
}
#if report-rows.len() != detail-rows.len() + total-rows.len() {
  panic("Invalid CTVARI06 record type")
}
#let amount-pattern = regex("^-?[0-9]+[.][0-9]{2}$")
#for row in report-rows {
  if row.len() != headings.len() or row.at(1) != "partial" {
    panic("CTVARI06 row is malformed or missing its partial marker")
  }
  if row.at(0) not in ("detail", "grand_total") { panic("Invalid CTVARI06 record type") }
  for value in row.slice(9, 13) {
    if value.match(amount-pattern) == none { panic("Invalid CTVARI06 amount " + value) }
  }
}
#for row in detail-rows {
  if row.at(13) not in ("S", "N") { panic("Invalid CTVARI06 review marker") }
}
#let grand-total = total-rows.first()
#set document(title: "Comprobantes mensuales por revisar · CTVARI06")
#set page(paper: "a4", flipped: true, margin: (x: 0.8cm, y: 0.8cm), numbering: "1")
#set text(size: 8pt)
#align(center)[#text(size: 14pt, weight: "bold")[Comprobantes mensuales por revisar · CTVARI06]]
#align(center)[Mes #criteria.at(2) · Subdiario #if criteria.at(3) == "XX" { "todos" } else { criteria.at(3) } · Moneda #criteria.at(4)]
#v(5pt)
#text(size: 7pt)[Trabajo parcial. El manual indica revisar los comprobantes con Haber de Otras Cuentas en 0.00. La selección, clasificación contable y presentación heredada requieren comparación con un resultado original poblado.]
#v(7pt)
#if detail-rows.len() == 0 { align(center)[No hay comprobantes para los filtros seleccionados.] }
#table(
  columns: (0.7fr, 0.9fr, 0.9fr, 2.1fr, 1fr, 1fr, 1fr, 1fr, 0.8fr),
  align: (left, left, left, left, right, right, right, right, center),
  stroke: none,
  inset: (x: 3pt, y: 2pt),
  table.header(repeat: true,
    [*Subdiario*], [*Comprobante*], [*Fecha*], [*Glosa*],
    [*Activo + pasivo + patrimonio + ganancias y pérdidas Debe*],
    [*Activo + pasivo + patrimonio + ganancias y pérdidas Haber*],
    [*Otras cuentas Debe*], [*Otras cuentas Haber*], [*Revisar*],
  ),
  ..detail-rows.map(row => (
    [#row.at(6)], [#row.at(7)], [#row.at(5)], [#row.at(8)],
    [#row.at(9)], [#row.at(10)], [#row.at(11)], [#row.at(12)],
    [#if row.at(13) == "S" { "Sí" } else { "No" }],
  )).flatten(),
  [*Total*], [], [], [],
  [*#grand-total.at(9)*], [*#grand-total.at(10)*],
  [*#grand-total.at(11)*], [*#grand-total.at(12)*], [],
)
