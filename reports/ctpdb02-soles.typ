#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=ctpdb02-soles.csv") }
#let rows = csv(source)
#if rows.len() < 2 { panic("CTPDB02 soles CSV needs a header and criteria row") }
#let headings = rows.first()
#let expected = (
  "record_type", "parity", "period", "company_ruc", "pdb_filename", "customer",
  "customer_name", "ruc", "currency_basis", "pdb_destination", "external_sale",
  "document_type", "sunat_document_type", "series", "document_number", "document_date",
  "voucher_date", "subjournal", "voucher", "taxable_base", "unaffected_base",
  "exports", "igv", "isc", "other_taxes", "discount", "icbper", "total",
  "document_count", "PJSR", "PNSN", "PNSDOC", "identity_status", "review_status",
)
#if headings.len() != expected.len() or headings.zip(expected).any(((actual, wanted)) => actual != wanted) {
  panic("CSV columns do not match the CTPDB02 soles review")
}
#let data-rows = rows.slice(1)
#let criteria-rows = data-rows.filter(row => row.at(0) == "criteria")
#if criteria-rows.len() != 1 { panic("CTPDB02 soles needs one criteria row") }
#let criteria = criteria-rows.first()
#if criteria.len() != headings.len() or criteria.at(1) != "partial" or criteria.at(8) != "MN" {
  panic("CTPDB02 soles criteria is malformed or missing its MN basis")
}
#let summaries = data-rows.filter(row => row.at(0) == "customer_summary")
#let details = data-rows.filter(row => row.at(0) in (
  "detail", "excluded_zero_total", "unclassified_detail",
))
#let consistency = data-rows.filter(row => row.at(0) == "consistency" or (
  row.at(0) == "customer_summary" and (
    row.at(29) == "S" or row.at(30) == "S" or row.at(31) == "S" or
    row.at(32) != "available" or row.at(33) == "review"
  )
))
#let amount-pattern = regex("^-?[0-9]+[.][0-9]{2}$")
#for row in data-rows {
  if row.len() != headings.len() or row.at(1) != "partial" or row.at(0) not in (
    "criteria", "customer_summary", "detail", "excluded_zero_total", "unclassified_detail",
    "consistency",
  ) {
    panic("CTPDB02 soles row is malformed or missing its partial marker")
  }
  if row.at(0) == "customer_summary" or row.at(0) in (
    "detail", "excluded_zero_total", "unclassified_detail",
  ) {
    for index in range(19, 28) {
      if row.at(index).match(amount-pattern) == none {
        panic("Invalid CTPDB02 soles amount " + row.at(index))
      }
    }
  }
}
#set document(title: "PDB Ventas en soles · CTPDB02")
#set page(paper: "a4", flipped: true, margin: (x: 1cm, y: 1cm))
#set text(size: 7.5pt)
#align(center)[
  #text(size: 14pt, weight: "bold")[PDB Ventas en soles · CTPDB02]
  #linebreak()
  Periodo #criteria.at(2) · RUC #criteria.at(3) · Archivo previsto #criteria.at(4)
]
#v(5pt)
#block(fill: rgb("#fff1c2"), inset: 7pt)[
  *Reporte parcial de revisión.* Usa los importes MN almacenados en CTREGV12
  como base en soles. No convierte los importes US. El mapeo y los cálculos del
  reporte legado no están verificados. Este reporte no genera el archivo de
  envío PDB.
]
#v(6pt)
#align(left)[*Totales por cliente, destino y tipo de venta en soles*]
#if summaries.len() == 0 {
  align(center)[No hay operaciones incluidas para el período seleccionado.]
} else {
  table(
    columns: (1.8fr, 0.85fr, 0.55fr, 0.6fr, 0.45fr, 0.7fr, 0.7fr, 0.7fr, 0.6fr, 0.6fr, 0.7fr, 0.65fr, 0.65fr, 0.75fr),
    align: (left, left, left, center, right, right, right, right, right, right, right, right, right, right),
    stroke: none,
    table.header(repeat: true,
      [*Cliente*], [*RUC*], [*Destino*], [*Externa*], [*Docs.*], [*Base gravada*],
      [*Inafecta*], [*Exportación*], [*IGV*], [*ISC*], [*Otros imp.*], [*Descuento*],
      [*ICBPER*], [*Total soles*],
    ),
    ..summaries.map(row => (
      row.at(6), row.at(7), row.at(9), row.at(10), row.at(28), row.at(19),
      row.at(20), row.at(21), row.at(22), row.at(23), row.at(24), row.at(25),
      row.at(26), row.at(27),
    )).flatten(),
  )
}
#v(6pt)
#align(left)[*Consistencia y revisión*]
#if consistency.len() == 0 {
  align(center)[No se detectaron faltantes en los datos disponibles.]
} else {
  table(
    columns: (2fr, 1fr, 1fr, 1fr, 1fr, 1.2fr, 1.2fr),
    align: (left, left, center, center, center, left, left),
    stroke: none,
    table.header(repeat: true,
      [*Cliente*], [*RUC*], [*PJSR*], [*PNSN*], [*PNSDOC*], [*Datos CAO*], [*Revisión*],
    ),
    ..consistency.map(row => (
      row.at(6), row.at(7), row.at(29), row.at(30), row.at(31), row.at(32), row.at(33),
    )).flatten(),
  )
}
#v(6pt)
#align(left)[*Detalle documental en soles*]
#if details.len() == 0 {
  align(center)[No hay documentos para mostrar.]
} else {
  table(
    columns: (0.8fr, 1.6fr, 0.65fr, 0.7fr, 0.9fr, 0.65fr, 0.75fr, 0.85fr, 1.1fr),
    align: (left, left, center, left, left, center, right, right, left),
    stroke: none,
    table.header(repeat: true,
      [*Estado*], [*Cliente*], [*Tipo*], [*Documento*], [*Fecha*], [*Moneda base*],
      [*Total soles*], [*Destino*], [*Revisión*],
    ),
    ..details.map(row => (
      row.at(0), row.at(6), row.at(12), row.at(13) + "-" + row.at(14), row.at(15),
      row.at(8), row.at(27), row.at(9), row.at(33),
    )).flatten(),
  )
}
