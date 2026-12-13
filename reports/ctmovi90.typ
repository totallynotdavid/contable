#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/ctmovi90.csv") }
#let rows = csv(source)
#let expected = (
  "record_type", "parity", "month", "date", "subjournal", "voucher",
  "sequence", "account", "currency", "side", "amount", "annex",
  "cost_center", "document_type", "document_number", "document_date",
  "tax_rate_type", "tax_rate", "tax_base", "igv_rate_code", "igv_rate",
  "igv_amount", "igv_without_credit", "sales_igv_rate_code", "sales_igv_rate",
  "sales_igv_amount", "memo", "source_row",
)
#if rows.len() < 2 { panic("CTMOVI90 CSV needs a header and criteria row") }
#let headings = rows.first()
#if headings.len() != expected.len() or headings.zip(expected).any(((actual, wanted)) => actual != wanted) {
  panic("CSV columns do not match the CTMOVI90 workpaper")
}
#let data-rows = rows.slice(1)
#let criteria-rows = data-rows.filter(row => row.at(0) == "criteria")
#if criteria-rows.len() != 1 { panic("CTMOVI90 needs one criteria row") }
#let criteria = criteria-rows.first()
#if criteria.len() != headings.len() or criteria.at(1) != "partial" {
  panic("CTMOVI90 criteria row is malformed or missing its partial marker")
}
#let detail-rows = data-rows.filter(row => row.at(0) == "detail")
#for row in detail-rows {
  if row.len() != headings.len() or row.at(1) != "partial" {
    panic("CTMOVI90 row is malformed or missing its partial marker")
  }
}
#set document(title: "Consulta de comprobantes con tasa IGV · CTMOVI90")
#set page(paper: "a3", flipped: true, margin: (x: 0.8cm, y: 0.8cm))
#set text(size: 7pt)
#align(center)[#text(size: 14pt, weight: "bold")[Consulta de comprobantes con tasa IGV · CTMOVI90]]
#align(center)[Mes #criteria.at(2)]
#v(5pt)
#block(fill: rgb("#fff1c2"), inset: 6pt)[
  *Reporte parcial.* Muestra las líneas del mes con campos de tasa o IGV poblados en el diario CSV nativo. No calcula impuestos. La selección de filas, el orden y la presentación exacta de CONCAR no se han verificado.
]
#v(5pt)
#if detail-rows.len() == 0 { align(center)[No hay líneas con campos de tasa o IGV en el mes seleccionado.] }
#table(
  columns: (0.8fr, 0.5fr, 0.7fr, 0.5fr, 0.7fr, 0.5fr, 0.6fr, 0.6fr, 0.6fr, 0.6fr, 0.8fr, 1.1fr, 1.4fr),
  align: (left, left, left, left, left, left, right, right, right, right, left, left, left),
  stroke: none,
  table.header(repeat: true,
    [*Fecha*], [*Subd.*], [*Comprobante*], [*Sec.*], [*Cuenta*], [*Mon.*],
    [*Importe*], [*Tasa*], [*Base tasa*], [*IGV*], [*Tipo documento*], [*Número doc.*], [*Glosa*],
  ),
  ..detail-rows.map(row => (
    row.at(3), row.at(4), row.at(5), row.at(6), row.at(7), row.at(8),
    row.at(10), row.at(17), row.at(18), row.at(21), row.at(13), row.at(14), row.at(26),
  )).flatten(),
)
#v(5pt)
#text(size: 6pt)[El CSV conserva los códigos y valores IGV originales, incluido el IGV no acreditable.]
