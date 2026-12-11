#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=ctpdb02.csv") }
#let rows = csv(source)
#if rows.len() < 2 { panic("CTPDB02 CSV needs a header and criteria row") }
#let headings = rows.first()
#let expected = (
  "record_type", "parity", "period", "company_ruc", "pdb_filename", "customer",
  "customer_name", "ruc", "person_type", "identity_document_type",
  "identity_document_number", "document_type", "sunat_document_type", "series",
  "document_number", "document_date", "voucher_date", "subjournal", "voucher",
  "currency", "pdb_destination", "external_sale", "taxable_base_mn", "unaffected_base_mn",
  "exports_mn", "igv_mn", "isc_mn", "other_taxes_mn", "discount_mn", "icbper_mn",
  "total_mn", "taxable_base_us", "unaffected_base_us", "exports_us", "igv_us", "isc_us",
  "other_taxes_us", "discount_us", "icbper_us", "total_us", "document_count", "PJSR",
  "PNSN", "PNSDOC", "identity_status", "review_status",
)
#if headings.len() != expected.len() or headings.zip(expected).any(((actual, wanted)) => actual != wanted) {
  panic("CSV columns do not match the CTPDB02 workpaper")
}
#let data-rows = rows.slice(1)
#let criteria-rows = data-rows.filter(row => row.at(0) == "criteria")
#if criteria-rows.len() != 1 { panic("CTPDB02 needs one criteria row") }
#let criteria = criteria-rows.first()
#if criteria.len() != headings.len() or criteria.at(1) != "partial" {
  panic("CTPDB02 criteria row is malformed or missing its partial marker")
}
#let summaries = data-rows.filter(row => row.at(0) == "customer_summary")
#let details = data-rows.filter(row => row.at(0) in (
  "detail", "excluded_zero_total", "unclassified_detail",
))
#let consistency = data-rows.filter(row => row.at(0) == "consistency" or (
  row.at(0) != "criteria" and (
    row.at(41) == "S" or row.at(42) == "S" or row.at(43) == "S" or
    row.at(44) != "available" or row.at(45) == "review"
  )
))
#let amount-pattern = regex("^-?[0-9]+[.][0-9]{2}$")
#for row in data-rows {
  if row.len() != headings.len() or row.at(1) != "partial" or row.at(0) not in (
    "criteria", "customer_summary", "detail", "excluded_zero_total", "unclassified_detail",
    "consistency",
  ) {
    panic("CTPDB02 row is malformed or missing its partial marker")
  }
  if row.at(0) != "criteria" and row.at(0) != "consistency" {
    for index in range(22, 40) {
      if row.at(index).match(amount-pattern) == none {
        panic("Invalid CTPDB02 amount " + row.at(index))
      }
    }
  }
}
#set document(title: "PDB Ventas · CTPDB02")
#set page(paper: "a4", flipped: true, margin: (x: 1cm, y: 1cm))
#set text(size: 8pt)
#align(center)[
  #text(size: 14pt, weight: "bold")[PDB Ventas · CTPDB02]
  #linebreak()
  Periodo #criteria.at(2) · RUC #criteria.at(3) · Archivo previsto #criteria.at(4)
]
#v(5pt)
#block(fill: rgb("#fff1c2"), inset: 7pt)[
  #if criteria.at(45) == "annex-consistency-only" {
    *Reporte parcial de consistencia de anexos.* Lista clientes con datos faltantes en los registros disponibles. La selección y presentación exactas de CONCAR no están verificadas.
  } else {
    *Reporte parcial de revisión.* No se genera el archivo de texto PDB. Los importes conservan los campos MN y US almacenados; no se convierten a soles. La estructura del archivo, el agrupamiento exacto y la paridad de impresión siguen pendientes.
  }
]
#if criteria.at(45) != "annex-consistency-only" {
  #v(6pt)
  #align(left)[*Totales por cliente y configuración PDB*]
  #if summaries.len() == 0 {
    align(center)[No hay operaciones incluidas para el período seleccionado.]
  } else {
    table(
      columns: (2fr, 1fr, 0.8fr, 0.8fr, 0.6fr, 0.8fr, 0.8fr),
      align: (left, left, left, center, center, right, right),
      stroke: none,
      table.header(repeat: true,
        [*Cliente*], [*RUC*], [*Destino*], [*Externa*], [*Docs.*], [*Total MN*], [*Total US*],
      ),
      ..summaries.map(row => (
        row.at(6), row.at(7), row.at(20), row.at(21), row.at(40), row.at(30), row.at(39),
      )).flatten(),
    )
  }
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
      row.at(6), row.at(7), row.at(41), row.at(42), row.at(43), row.at(44), row.at(45),
    )).flatten(),
  )
}
#if criteria.at(45) != "annex-consistency-only" {
  #v(6pt)
  #align(left)[*Detalle documental*]
  #if details.len() == 0 {
    align(center)[No hay documentos para mostrar.]
  } else {
    table(
      columns: (0.9fr, 2fr, 0.8fr, 0.8fr, 1.2fr, 0.8fr, 0.8fr, 0.8fr, 1.1fr),
      align: (left, left, center, left, left, left, right, right, left),
      stroke: none,
      table.header(repeat: true,
        [*Estado*], [*Cliente*], [*Fecha*], [*Tipo SUNAT*], [*Documento*], [*Destino*], [*Total MN*], [*Total US*], [*Revisión*],
      ),
      ..details.map(row => (
        row.at(0), row.at(6), row.at(15), row.at(12), row.at(13) + "-" + row.at(14),
        row.at(20), row.at(30), row.at(39), row.at(45),
      )).flatten(),
    )
  }
}
