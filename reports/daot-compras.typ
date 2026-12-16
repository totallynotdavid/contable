#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/daot-compras.csv") }
#let rows = csv(source)
#if rows.len() < 2 { panic("DAOT Compras CSV needs a header and criteria row") }
#let headings = rows.first()
#let expected = (
  "record_type", "parity", "year", "mode", "archive_months",
  "foreign_provider_filter", "currency", "provider", "ruc", "provider_name",
  "identity_conflict", "purchase_count", "month", "document_type",
  "document_number", "document_date", "taxable_base", "unaffected_base",
  "igv", "total_amount",
)
#if headings.len() != expected.len() or headings.zip(expected).any(((actual, wanted)) => actual != wanted) {
  panic("CSV columns do not match the DAOT Compras workpaper")
}
#let data-rows = rows.slice(1)
#let criteria-rows = data-rows.filter(row => row.at(0) == "criteria")
#if criteria-rows.len() != 1 { panic("DAOT Compras needs one criteria row") }
#let criteria = criteria-rows.first()
#if criteria.len() != headings.len() or criteria.at(1) != "partial" {
  panic("DAOT Compras criteria row is malformed or missing its partial marker")
}
#if criteria.at(3) not in ("R", "D") or criteria.at(4) != "12" {
  panic("DAOT Compras criteria row has an invalid mode or archive count")
}
#if criteria.at(5) not in ("exclude-non-domiciled", "unavailable-in-monthly-archive") {
  panic("DAOT Compras criteria row has an invalid foreign-provider filter")
}
#let report-rows = data-rows.filter(row => row.at(0) != "criteria")
#let summary-rows = report-rows.filter(row => row.at(0) == "supplier_total")
#let detail-rows = report-rows.filter(row => row.at(0) == "detail")
#let amount-pattern = regex("^-?[0-9]+[.][0-9]{2}$")
#for row in report-rows {
  if row.len() != headings.len() or row.at(1) != "partial" or row.at(0) not in ("supplier_total", "detail") {
    panic("DAOT Compras row is malformed or missing its partial marker")
  }
  for index in range(16, 20) {
    if row.at(index) != "" and row.at(index).match(amount-pattern) == none {
      panic("Invalid DAOT Compras amount " + row.at(index))
    }
  }
}
#let provider-label(row) = row.at(9) + " (" + row.at(7) + ")" + if row.at(10) == "S" { " · revisar identidad" } else { "" }
#set document(title: "DAOT Compras · resumen parcial")
#set page(paper: "a4", flipped: true, numbering: "1", margin: (x: 1cm, y: 1cm))
#set text(size: 8pt)
#align(center)[#text(size: 14pt, weight: "bold")[DAOT Compras · resumen parcial]]
#align(center)[Ejercicio #criteria.at(2) · archivos mensuales: #criteria.at(4) · #if criteria.at(3) == "D" { "Detalle" } else { "Resumen" }]
#v(4pt)
#block(fill: rgb("#fff1c2"), inset: 6pt)[
  *Workpaper interno; no genera un archivo PDT 3500.* Se excluyen los tipos RL y RH descritos en el manual. #if criteria.at(5) == "exclude-non-domiciled" { "Se aplicó el filtro del manual y se excluyeron los proveedores no domiciliados identificados en el anexo." } else { "El archivo mensual no incluye el tipo de persona del proveedor, así que no se puede excluir a proveedores del exterior." } MN y US se muestran por separado, sin conversión; tampoco se generan PDTCOMP o COSTOS.TXT.
]
#v(4pt)
#if summary-rows.len() == 0 {
  align(center)[No hay compras incluidas en los archivos mensuales seleccionados.]
} else {
  table(
    columns: (2fr, 1fr, 0.5fr, 0.6fr, 1fr, 1fr, 0.8fr, 1fr),
    align: (left, left, left, right, right, right, right, right),
    stroke: none,
    table.header(repeat: true,
      [*Proveedor*], [*RUC*], [*Moneda*], [*Operaciones*], [*Base afecta*],
      [*Base inafecta*], [*IGV*], [*Total*],
    ),
    ..summary-rows.map(row => (
      provider-label(row), row.at(8), row.at(6), row.at(11), row.at(16),
      row.at(17), row.at(18), row.at(19),
    )).flatten(),
  )
}
#if criteria.at(3) == "D" and detail-rows.len() > 0 {
  v(8pt)
  text(weight: "bold")[Detalle de operaciones incluidas]
  v(3pt)
  table(
    columns: (0.7fr, 0.8fr, 1.6fr, 0.5fr, 0.6fr, 1fr, 0.8fr, 0.8fr, 0.8fr, 0.9fr),
    align: (left, left, left, left, left, left, right, right, right, right),
    stroke: none,
    table.header(repeat: true,
      [*Mes*], [*Fecha*], [*Proveedor*], [*Moneda*], [*Tipo*],
      [*Documento*], [*Base afecta*], [*Base inafecta*], [*IGV*], [*Total*],
    ),
    ..detail-rows.map(row => (
      row.at(12), row.at(15), provider-label(row), row.at(6), row.at(13),
      row.at(14), row.at(16), row.at(17), row.at(18), row.at(19),
    )).flatten(),
  )
}
