#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/ctregv18.csv") }
#let rows = csv(source)
#if rows.len() < 2 { panic("CTREGV18 CSV needs a header and criteria row") }
#let headings = rows.first()
#let expected = (
  "record_type", "parity", "month", "order", "total_by_date", "print_voucher_number",
  "print_datetime", "company", "summary_label", "document_date", "voucher_date",
  "subjournal", "voucher", "document_type", "series", "document_number", "customer_ruc",
  "customer_name", "transaction_currency", "mn_taxable_base", "mn_recalculated_base",
  "mn_exports", "mn_unaffected", "mn_igv", "mn_recalculated_igv", "mn_isc",
  "mn_other_taxes", "mn_discount", "mn_icbper", "mn_total", "us_taxable_base",
  "us_recalculated_base", "us_exports", "us_unaffected", "us_igv", "us_recalculated_igv",
  "us_isc", "us_other_taxes", "us_discount", "us_icbper", "us_total",
)
#if headings.len() != expected.len() or headings.zip(expected).any(((actual, wanted)) => actual != wanted) {
  panic("CSV columns do not match the CTREGV18 workpaper")
}
#let data-rows = rows.slice(1)
#let criteria-rows = data-rows.filter(row => row.at(0) == "criteria")
#if criteria-rows.len() != 1 { panic("CTREGV18 needs one criteria row") }
#let criteria = criteria-rows.first()
#if criteria.len() != headings.len() or criteria.at(1) != "partial" {
  panic("CTREGV18 criteria row is malformed or missing its partial marker")
}
#let report-rows = data-rows.filter(row => row.at(0) != "criteria")
#let detail-rows = report-rows.filter(row => row.at(0) == "detail")
#let amount-pattern = regex("^-?[0-9]+[.][0-9]{2}$")
#for row in report-rows {
  if row.len() != headings.len() or row.at(1) != "partial" or row.at(0) not in ("detail", "date_total", "grand_total") {
    panic("CTREGV18 row is malformed or missing its partial marker")
  }
  for index in range(19, headings.len()) {
    let value = row.at(index)
    if value != "" and value.match(amount-pattern) == none {
      panic("Invalid CTREGV18 amount " + value)
    }
  }
}
#let show-voucher = criteria.at(5) == "S"
#let printed-at = criteria.at(6)
#let document-number(row) = {
  let parts = (row.at(13), row.at(14), row.at(15)).filter(value => value != "")
  let number = parts.join("-")
  if show-voucher and row.at(12) != "" { number + " · " + row.at(12) } else { number }
}
#let display-row(row, currency) = if row.at(0) == "detail" {
  let start = if currency == "MN" { 19 } else { 30 }
  (
    row.at(9), document-number(row), row.at(17), row.at(11), row.at(18), currency,
    row.at(start), row.at(start + 1), row.at(start + 2), row.at(start + 3),
    row.at(start + 4), row.at(start + 5), row.at(start + 6), row.at(start + 7),
    row.at(start + 8), row.at(start + 9), row.at(start + 10),
  )
} else {
  let start = if currency == "MN" { 19 } else { 30 }
  (
    row.at(8) + if row.at(9) == "" { "" } else { " · " + row.at(9) },
    "", "", "", "", currency,
    row.at(start), row.at(start + 1), row.at(start + 2), row.at(start + 3),
    row.at(start + 4), row.at(start + 5), row.at(start + 6), row.at(start + 7),
    row.at(start + 8), row.at(start + 9), row.at(start + 10),
  )
}
#let table-headings = (
  [*Fecha doc.*], [*Documento*], [*Cliente*], [*Subdiario*], [*Moneda doc.*], [*Importes*],
  [*Base afecta*], [*Base reaj.*], [*Exportac.*], [*Inafecto*], [*IGV*], [*IGV reaj.*],
  [*ISC*], [*Otros*], [*Desc.*], [*ICBPER*], [*Total*],
)
#let display-rows = report-rows.map(row => (display-row(row, "MN"), display-row(row, "US"))).flatten()
#set document(title: "Registro de Ventas Bimoneda · CTREGV18")
#set page(paper: "a3", flipped: true, numbering: "1", margin: (x: 0.8cm, y: 0.8cm))
#set text(size: 7pt)
#align(center)[#text(size: 14pt, weight: "bold")[Registro de Ventas Bimoneda · CTREGV18]]
#align(center)[#criteria.at(7) · #criteria.at(2) · Orden #criteria.at(3)]
#if printed-at != "" { align(right)[Fecha y hora de emisión (UTC): #printed-at] }
#v(4pt)
#block(fill: rgb("#fff1c2"), inset: 6pt)[
  *Reporte parcial.* Usa los importes MN y US almacenados en el archivo mensual y no recalcula conversiones. Si una moneda falta en alguna fila, deja en blanco sus importes y su total. Implementa las seis órdenes del manual. La orden por tipo de documento conserva el orden del archivo entre tipos iguales; las columnas y la disposición exactas de CONCAR siguen sin comparar.
]
#v(4pt)
#if detail-rows.len() == 0 {
  align(center)[No hay comprobantes en el archivo mensual seleccionado.]
}
#table(
  columns: (0.8fr, 1.15fr, 1.5fr, 0.6fr, 0.55fr, 0.4fr, 0.7fr, 0.7fr, 0.7fr, 0.7fr, 0.7fr, 0.7fr, 0.65fr, 0.65fr, 0.6fr, 0.6fr, 0.7fr),
  align: (left, left, left, left, center, center, right, right, right, right, right, right, right, right, right, right, right),
  stroke: none,
  table.header(repeat: true, ..table-headings),
  ..display-rows,
)
