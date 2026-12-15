#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=ctpdb01-soles.csv") }
#let rows = csv(source)
#if rows.len() < 2 { panic("CTPDB01 soles CSV needs a header and criteria row") }
#let headings = rows.first()
#let expected = (
  "record_type", "parity", "period", "company_ruc", "pdb_filename", "provider",
  "provider_name", "ruc", "currency", "pdb_destination", "external_purchase",
  "sunat_document_type", "document_number", "document_date", "voucher_date",
  "subjournal", "voucher", "rate_date", "rate_selection", "rate",
  "source_taxable_base", "source_unaffected_base", "source_igv_amount",
  "source_isc_amount", "source_perception_amount", "source_other_taxes_amount",
  "source_total_amount", "soles_taxable_base", "soles_unaffected_base",
  "soles_igv_amount", "soles_isc_amount", "soles_perception_amount",
  "soles_other_taxes_amount", "soles_total_amount", "document_count", "PJSR",
  "PNSN", "PNSDOC", "identity_status", "review_status",
)
#if headings.len() != expected.len() or headings.zip(expected).any(((actual, wanted)) => actual != wanted) {
  panic("CSV columns do not match the CTPDB01 soles review")
}
#let data-rows = rows.slice(1)
#let criteria-rows = data-rows.filter(row => row.at(0) == "criteria")
#if criteria-rows.len() != 1 { panic("CTPDB01 soles needs one criteria row") }
#let criteria = criteria-rows.first()
#if criteria.len() != headings.len() or criteria.at(1) != "partial" or criteria.at(18) != "document_date/sell" {
  panic("CTPDB01 soles criteria is malformed or its conversion basis is unknown")
}
#let summaries = data-rows.filter(row => row.at(0) == "supplier_summary")
#let details = data-rows.filter(row => row.at(0) in (
  "detail", "excluded_detail", "unclassified_detail",
))
#let amount-pattern = regex("^-?[0-9]+[.][0-9]{2}$")
#for row in data-rows {
  if row.len() != headings.len() or row.at(1) != "partial" or row.at(0) not in (
    "criteria", "supplier_summary", "detail", "excluded_detail", "unclassified_detail",
  ) {
    panic("CTPDB01 soles row is malformed or missing its partial marker")
  }
  if row.at(0) == "supplier_summary" or row.at(0) in ("detail", "excluded_detail", "unclassified_detail") {
    for index in (27, 28, 29, 30, 31, 32, 33) {
      if row.at(index).match(amount-pattern) == none {
        panic("Invalid CTPDB01 soles amount " + row.at(index))
      }
    }
  }
  if row.at(0) in ("detail", "excluded_detail", "unclassified_detail") {
    if row.at(19).match(regex("^[0-9]+([.][0-9]+)?$")) == none {
      panic("Invalid CTPDB01 exchange rate " + row.at(19))
    }
  }
}
#set document(title: "PDB Compras en soles · CTPDB01")
#set page(paper: "a4", flipped: true, margin: (x: 1cm, y: 1cm))
#set text(size: 8pt)
#align(center)[
  #text(size: 14pt, weight: "bold")[PDB Compras en soles · CTPDB01]
  #linebreak()
  Periodo #criteria.at(2) · RUC #criteria.at(3) · Archivo previsto #criteria.at(4)
]
#v(5pt)
#block(fill: rgb("#fff1c2"), inset: 7pt)[
  *Reporte parcial de revisión.* Los importes en US se convierten con la tasa
  de venta de `RATES.csv` de la fecha del documento. MN pasa sin conversión.
  La fecha, tasa y cálculos del reporte legado no están verificados. Este
  reporte no genera el archivo de envío PDB.
]
#v(6pt)
#align(left)[*Totales por proveedor, destino y tipo de compra en soles*]
#if summaries.len() == 0 {
  align(center)[No hay documentos incluidos para el período seleccionado.]
} else {
  table(
    columns: (1.6fr, 0.9fr, 0.55fr, 0.65fr, 0.55fr, 0.55fr, 0.8fr, 0.8fr, 0.65fr, 0.65fr, 0.8fr, 0.8fr, 0.8fr),
    align: (left, left, center, center, center, right, right, right, right, right, right, right, right),
    stroke: none,
    table.header(repeat: true,
      [*Proveedor*], [*RUC*], [*Destino*], [*Externa*], [*Docs.*],
      [*Base gravada*], [*Inafecta*], [*IGV*], [*ISC*], [*Percepción*],
      [*Otros imp.*], [*Total soles*], [*Revisión*],
    ),
    ..summaries.map(row => (
      row.at(6), row.at(7), row.at(9), row.at(10), row.at(34), row.at(27),
      row.at(28), row.at(29), row.at(30), row.at(31), row.at(32), row.at(33),
      row.at(39),
    )).flatten(),
  )
}
#v(6pt)
#align(left)[*Detalle y tipo de cambio aplicado*]
#if details.len() == 0 {
  align(center)[No hay documentos para mostrar.]
} else {
  table(
    columns: (0.65fr, 1.25fr, 0.7fr, 0.9fr, 0.8fr, 0.65fr, 0.7fr, 0.8fr, 0.8fr, 0.9fr),
    align: (left, left, center, left, center, center, right, right, right, right),
    stroke: none,
    table.header(repeat: true,
      [*Estado*], [*Proveedor*], [*Tipo*], [*Nro. doc.*], [*Fecha doc./tasa*],
      [*Moneda*], [*Tasa aplicada*], [*Total origen*], [*Total soles*], [*Revisión*],
    ),
    ..details.map(row => (
      row.at(0), row.at(6), row.at(11), row.at(12), row.at(13), row.at(8),
      if row.at(18) == "identity" { "sin conversión" } else { row.at(19) },
      row.at(26), row.at(33), row.at(39),
    )).flatten(),
  )
}
