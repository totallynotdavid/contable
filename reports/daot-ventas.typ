#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/daot-ventas.csv") }
#let rows = csv(source)
#if rows.len() < 2 { panic("DAOT Ventas CSV needs a header and criteria row") }
#let headings = rows.first()
#let expected = (
  "record_type", "parity", "year", "mode", "archive_months",
  "foreign_customer_filter", "currency", "grouping", "annex_type",
  "customer_code", "ruc", "customer_name", "identity_conflict",
  "document_count", "month", "document_type", "series", "document_number",
  "document_date", "taxable_base", "unaffected_base", "igv", "total_amount",
  "document_currency",
)
#if headings.len() != expected.len() or headings.zip(expected).any(((actual, wanted)) => actual != wanted) {
  panic("CSV columns do not match the DAOT Ventas workpaper")
}
#let data-rows = rows.slice(1)
#let criteria-rows = data-rows.filter(row => row.at(0) == "criteria")
#if criteria-rows.len() != 1 { panic("DAOT Ventas needs one criteria row") }
#let criteria = criteria-rows.first()
#if criteria.len() != headings.len() or criteria.at(1) != "partial" {
  panic("DAOT Ventas criteria row is malformed or missing its partial marker")
}
#if criteria.at(3) not in ("R", "D") or criteria.at(4) != "12" {
  panic("DAOT Ventas criteria row has an invalid mode or archive count")
}
#if criteria.at(6) != "MN" {
  panic("DAOT Ventas amounts must use the stored MN values")
}
#if criteria.at(5) not in ("exclude-non-domiciled", "unavailable-in-monthly-archive") {
  panic("DAOT Ventas criteria row has an invalid foreign-customer filter")
}
#let report-rows = data-rows.filter(row => row.at(0) != "criteria")
#let summary-rows = report-rows.filter(row => row.at(0) == "customer_total")
#let detail-rows = report-rows.filter(row => row.at(0) == "detail")
#let amount-pattern = regex("^-?[0-9]+[.][0-9]{2}$")
#for row in report-rows {
  if row.len() != headings.len() or row.at(1) != "partial" or row.at(0) not in ("customer_total", "detail") {
    panic("DAOT Ventas row is malformed or missing its partial marker")
  }
  for index in range(19, 23) {
    if row.at(index) != "" and row.at(index).match(amount-pattern) == none {
      panic("Invalid DAOT Ventas amount " + row.at(index))
    }
  }
  if row.at(6) != "MN" {
    panic("DAOT Ventas amounts must use the stored MN values")
  }
  if row.at(0) == "detail" and row.at(23) not in ("MN", "US") {
    panic("DAOT Ventas detail row has an invalid document currency")
  }
}
#let customer-label(row) = row.at(11) + " (" + row.at(9) + ")" + if row.at(12) == "S" { " · revisar identidad" } else { "" }
#set document(title: "DAOT Ventas · resumen parcial")
#set page(paper: "a4", flipped: true, numbering: "1", margin: (x: 1cm, y: 1cm))
#set text(size: 8pt)
#align(center)[#text(size: 14pt, weight: "bold")[DAOT Ventas · resumen parcial]]
#align(center)[Ejercicio #criteria.at(2) · archivos mensuales: #criteria.at(4) · #if criteria.at(3) == "D" { "Detalle" } else { "Resumen" }]
#v(4pt)
#block(fill: rgb("#fff1c2"), inset: 6pt)[
  *Workpaper interno; no genera PDTVENT, INGRESOS.TXT ni un archivo PDT.* #if criteria.at(5) == "exclude-non-domiciled" { "Se aplicó el filtro del manual y se excluyeron los clientes no domiciliados identificados en el anexo." } else { "El registro mensual no conserva el tipo de persona del anexo, así que el filtro de clientes del exterior no está aplicado." } Los importes se toman de las columnas MN archivadas; no se recalcula el tipo de cambio.
]
#v(4pt)
#if summary-rows.len() == 0 {
  align(center)[No hay ventas incluidas en los archivos mensuales seleccionados.]
} else {
  table(
    columns: (2fr, 0.7fr, 1fr, 0.5fr, 0.6fr, 1fr, 1fr, 0.8fr, 1fr),
    align: (left, left, left, left, right, right, right, right, right),
    stroke: none,
    table.header(repeat: true,
      [*Cliente*], [*Anexo*], [*RUC/DNI*], [*Moneda*], [*Operaciones*],
      [*Base afecta*], [*Base inafecta*], [*IGV*], [*Total*],
    ),
    ..summary-rows.map(row => (
      customer-label(row), row.at(8), row.at(10), row.at(6), row.at(13),
      row.at(19), row.at(20), row.at(21), row.at(22),
    )).flatten(),
  )
}
#if criteria.at(3) == "D" and detail-rows.len() > 0 {
  v(8pt)
  text(weight: "bold")[Detalle de operaciones incluidas]
  v(3pt)
  table(
    columns: (0.7fr, 0.8fr, 1.8fr, 0.5fr, 0.5fr, 0.7fr, 1fr, 0.8fr, 0.8fr, 0.8fr, 0.9fr),
    align: (left, left, left, left, left, left, right, right, right, right, right),
    stroke: none,
    table.header(repeat: true,
      [*Mes*], [*Fecha*], [*Cliente*], [*Moneda doc.*], [*Tipo*], [*Serie*],
      [*Documento*], [*Base afecta*], [*Base inafecta*], [*IGV*], [*Total*],
    ),
    ..detail-rows.map(row => (
      row.at(14), row.at(18), customer-label(row), row.at(23), row.at(15),
      row.at(16), row.at(17), row.at(19), row.at(20), row.at(21), row.at(22),
    )).flatten(),
  )
}
