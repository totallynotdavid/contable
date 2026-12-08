#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/ctregv17.csv") }
#let rows = csv(source)
#if rows.len() < 2 { panic("CTREGV17 CSV needs a header and criteria row") }
#let headings = rows.first()
#let expected = (
  "record_type", "parity", "month", "currency", "order", "total_by_date",
  "subjournal_summary", "company", "company_extended", "use_extended_company",
  "summary_label", "document_date", "voucher_date", "subjournal", "voucher",
  "register_column", "document_type", "series", "document_number", "customer_ruc",
  "customer_name", "transaction_currency", "taxable_base", "recalculated_base",
  "exports", "unaffected", "igv", "recalculated_igv", "isc", "other_taxes",
  "discount", "icbper", "total",
)
#if headings.len() != expected.len() or headings.zip(expected).any(((actual, wanted)) => actual != wanted) {
  panic("CSV columns do not match the CTREGV17 workpaper")
}
#let data-rows = rows.slice(1)
#let criteria-rows = data-rows.filter(row => row.at(0) == "criteria")
#if criteria-rows.len() != 1 { panic("CTREGV17 needs one criteria row") }
#let criteria = criteria-rows.first()
#if criteria.len() != headings.len() or criteria.at(1) != "partial" {
  panic("CTREGV17 criteria row is malformed or missing its partial marker")
}
#let report-rows = data-rows.filter(row => row.at(0) != "criteria")
#let detail-rows = report-rows.filter(row => row.at(0) == "detail")
#let amount-pattern = regex("^-?[0-9]+[.][0-9]{2}$")
#for row in report-rows {
  if row.len() != headings.len() or row.at(1) != "partial" or row.at(0) not in ("detail", "date_total", "subjournal_total", "grand_total") {
    panic("CTREGV17 row is malformed or missing its partial marker")
  }
  for index in range(22, 33) {
    if row.at(index).match(amount-pattern) == none {
      panic("Invalid CTREGV17 amount " + row.at(index))
    }
  }
}
#let company-name = if criteria.at(9) == "S" { criteria.at(8) } else { criteria.at(7) }
#let first-cell(row) = if row.at(0) == "date_total" {
  row.at(10) + " " + row.at(11)
} else if row.at(0) == "subjournal_total" {
  row.at(10) + " " + row.at(13)
} else if row.at(0) == "grand_total" {
  row.at(10)
} else {
  row.at(11)
}
#let display-row(row) = if row.at(0) == "detail" {
  (
    row.at(11), row.at(12), row.at(13), row.at(14), row.at(16), row.at(17),
    row.at(18), row.at(19), row.at(20), row.at(22), row.at(23), row.at(24),
    row.at(25), row.at(26), row.at(27), row.at(28), row.at(29), row.at(30),
    row.at(31), row.at(32),
  )
} else {
  (
    first-cell(row), "", "", "", "", "", "", "", "", row.at(22), row.at(23),
    row.at(24), row.at(25), row.at(26), row.at(27), row.at(28), row.at(29),
    row.at(30), row.at(31), row.at(32),
  )
}
#set document(title: "Registro de Ventas para Exportaciones · CTREGV17")
#set page(paper: "a3", flipped: true, numbering: "1", margin: (x: 0.7cm, y: 0.7cm))
#set text(size: 6.5pt)
#align(center)[#text(size: 15pt, weight: "bold")[Registro de Ventas para Exportaciones · CTREGV17]]
#align(center)[#company-name · #criteria.at(2) · Moneda #criteria.at(3) · Orden #criteria.at(4)]
#v(4pt)
#block(fill: rgb("#fff1c2"), inset: 6pt)[
  *Reporte parcial.* El archivo mensual conserva los importes de exportación; se muestra un resumen fijo por subdiario conforme a una nota histórica de IGV. El manual presenta este formato como el registro SUNAT para exportadores vigente hasta junio de 2010 y enumera sus opciones, pero no define la selección de filas ni las columnas. Este trabajo no infiere esa clasificación, no convierte monedas y omite filas sin importes en la moneda elegida.
]
#v(4pt)
#if detail-rows.len() == 0 {
  align(center)[No hay comprobantes en el archivo mensual seleccionado.]
}
table(
  columns: (0.8fr, 0.7fr, 0.4fr, 0.6fr, 0.4fr, 0.6fr, 0.8fr, 0.8fr, 1.8fr, 0.8fr, 0.8fr, 0.8fr, 0.8fr, 0.6fr, 0.6fr, 0.6fr, 0.6fr, 0.6fr, 0.6fr, 0.8fr),
  align: (left, left, left, left, left, left, left, left, left, right, right, right, right, right, right, right, right, right, right, right),
  stroke: none,
  table.header(repeat: true,
    [*Fecha doc.*], [*Fecha compr.*], [*Subd.*], [*Comprob.*], [*Tipo*],
    [*Serie*], [*Número*], [*RUC*], [*Cliente*], [*Base afecta*],
    [*Base recalculada*], [*Exportaciones*], [*Inafecta*], [*IGV*],
    [*IGV recalc.*], [*ISC*], [*Otros*], [*Descuento*], [*ICBPER*], [*Total*],
  ),
  ..report-rows.map(display-row).flatten(),
)
