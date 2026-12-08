#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=ctpd3550.csv") }
#let rows = csv(source)
#if rows.len() < 2 { panic("CTPD3550 CSV needs a header and criteria row") }
#let headings = rows.first()
#let expected = (
  "record_type", "parity", "year", "company_ruc", "month", "document_type",
  "series", "document_date", "document_number", "customer_ruc",
  "customer_name", "total_sales_mn", "taxable_sales_mn", "export_sales_mn",
  "unaffected_sales_mn", "igv_mn", "source_month",
)
#if headings.len() != expected.len() or headings.zip(expected).any(((actual, wanted)) => actual != wanted) {
  panic("CSV columns do not match the CTPD3550 workpaper")
}
#let data-rows = rows.slice(1)
#let criteria-rows = data-rows.filter(row => row.at(0) == "criteria")
#if criteria-rows.len() != 1 { panic("CTPD3550 needs one criteria row") }
#let criteria = criteria-rows.first()
#if criteria.len() != headings.len() or criteria.at(1) != "partial" {
  panic("CTPD3550 criteria row is malformed or missing its partial marker")
}
#let missing-months = data-rows.filter(row => row.at(0) == "missing_month")
#let details = data-rows.filter(row => row.at(0) == "detail")
#let summaries = data-rows.filter(row => row.at(0) == "monthly_summary")
#let annual-totals = data-rows.filter(row => row.at(0) == "annual_total")
#if annual-totals.len() != 1 { panic("CTPD3550 needs one annual total row") }
#let annual = annual-totals.first()
#let amount-pattern = regex("^-?[0-9]+[.][0-9]{2}$")
#for row in data-rows {
  if row.len() != headings.len() or row.at(1) != "partial" or row.at(0) not in (
    "criteria", "missing_month", "detail", "monthly_summary", "annual_total",
  ) {
    panic("CTPD3550 row is malformed or missing its partial marker")
  }
  let amount-columns = if row.at(0) == "detail" { range(11, 16) }
    else if row.at(0) in ("monthly_summary", "annual_total") { range(11, 13) }
    else { () }
  for index in amount-columns {
    if row.at(index).match(amount-pattern) == none {
      panic("Invalid CTPD3550 amount " + row.at(index))
    }
  }
}
#set document(title: "Resumen Anual de Ventas · CTPD3550")
#set page(paper: "a4", flipped: true, margin: (x: 1cm, y: 1cm))
#set text(size: 8pt)
#align(center)[
  #text(size: 14pt, weight: "bold")[Resumen Anual de Ventas · CTPD3550]
  #linebreak()
  Ejercicio #criteria.at(2) · RUC #criteria.at(3)
]
#v(5pt)
#block(fill: rgb("#fff1c2"), inset: 7pt)[
  *Reporte parcial de revisión.* Se conservan los importes almacenados en `VT_MNTOTAL` y `VT_MNAFEC`. La fórmula de acumulación del CTPD3551 y el formato exacto del archivo PDT 3550 no se recuperaron; este CSV/PDF no es un archivo de importación SUNAT.
]
#v(5pt)
#if missing-months.len() > 0 {
  block(fill: rgb("#f5e6d3"), inset: 6pt)[
    *Meses sin comprobantes incluidos:* #missing-months.map(row => row.at(4)).join(", ").
  ]
}
#v(5pt)
#align(left)[*Totales del año*]
table(
  columns: (1fr, 1fr),
  align: (right, right),
  stroke: none,
  table.header([*Ventas totales MN*], [*Ventas gravadas MN*]),
  (annual.at(11), annual.at(12)),
)
#v(6pt)
#align(left)[*Totales por tipo de comprobante, serie y mes*]
#if summaries.len() == 0 {
  align(center)[No hay comprobantes de venta para el ejercicio seleccionado.]
} else {
  table(
    columns: (0.7fr, 1fr, 0.6fr, 1fr, 1fr),
    align: (left, left, center, right, right),
    stroke: none,
    table.header(repeat: true,
      [*Tipo doc.*], [*Serie*], [*Mes*], [*Ventas totales MN*], [*Ventas gravadas MN*],
    ),
    ..summaries.map(row => (
      row.at(5), row.at(6), row.at(4), row.at(11), row.at(12),
    )).flatten(),
  )
}
#v(6pt)
#align(left)[*Detalle de operaciones incluidas*]
#if details.len() == 0 {
  align(center)[No hay operaciones para mostrar.]
} else {
  table(
    columns: (0.45fr, 0.7fr, 0.6fr, 0.9fr, 2fr, 0.8fr, 0.8fr, 0.8fr, 0.8fr, 0.8fr),
    align: (center, left, left, left, left, right, right, right, right, right),
    stroke: none,
    table.header(repeat: true,
      [*Mes*], [*Emisión*], [*Tipo doc.*], [*Nro. doc.*], [*Cliente*],
      [*Ventas totales*], [*Base gravada*], [*Exportación*], [*Inafecto*], [*IGV*],
    ),
    ..details.map(row => (
      row.at(4), row.at(7), row.at(5), row.at(8), row.at(10), row.at(11),
      row.at(12), row.at(13), row.at(14), row.at(15),
    )).flatten(),
  )
}
