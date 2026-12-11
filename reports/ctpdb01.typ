#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=ctpdb01.csv") }
#let rows = csv(source)
#if rows.len() < 2 { panic("CTPDB01 CSV needs a header and criteria row") }
#let headings = rows.first()
#let expected = (
  "record_type", "parity", "period", "company_ruc", "pdb_filename", "provider",
  "provider_name", "ruc", "person_type", "identity_document_type",
  "identity_document_number", "currency", "pdb_destination", "external_purchase",
  "document_type", "sunat_document_type", "document_number", "document_date",
  "voucher_date", "subjournal", "voucher", "taxable_base", "unaffected_base",
  "igv_amount", "isc_amount", "perception_amount", "total_amount", "document_count",
  "PJSR", "PNSN", "PNSDOC", "identity_status", "review_status", "other_taxes_amount",
)
#if headings.len() != expected.len() or headings.zip(expected).any(((actual, wanted)) => actual != wanted) {
  panic("CSV columns do not match the CTPDB01 workpaper")
}
#let data-rows = rows.slice(1)
#let criteria-rows = data-rows.filter(row => row.at(0) == "criteria")
#if criteria-rows.len() != 1 { panic("CTPDB01 needs one criteria row") }
#let criteria = criteria-rows.first()
#if criteria.len() != headings.len() or criteria.at(1) != "partial" {
  panic("CTPDB01 criteria row is malformed or missing its partial marker")
}
#let summaries = data-rows.filter(row => row.at(0) == "supplier_summary")
#let details = data-rows.filter(row => row.at(0) in (
  "detail", "excluded_detail", "unclassified_detail",
))
#let consistency = data-rows.filter(row => row.at(0) == "consistency" or (
  row.at(0) != "criteria" and (
    row.at(28) == "S" or row.at(29) == "S" or row.at(30) == "S" or
    row.at(31) != "available" or row.at(32) == "review"
  )
))
#let amount-pattern = regex("^-?[0-9]+[.][0-9]{2}$")
#for row in data-rows {
  if row.len() != headings.len() or row.at(1) != "partial" or row.at(0) not in (
    "criteria", "supplier_summary", "detail", "excluded_detail", "unclassified_detail",
    "consistency",
  ) {
    panic("CTPDB01 row is malformed or missing its partial marker")
  }
  if row.at(0) == "supplier_summary" or row.at(0) == "detail" {
    for index in (21, 22, 23, 24, 25, 26, 33) {
      if row.at(index).match(amount-pattern) == none {
        panic("Invalid CTPDB01 amount " + row.at(index))
      }
    }
  }
}
#set document(title: "PDB Compras · CTPDB01")
#set page(paper: "a4", flipped: true, margin: (x: 1cm, y: 1cm))
#set text(size: 8pt)
#align(center)[
  #text(size: 14pt, weight: "bold")[PDB Compras · CTPDB01]
  #linebreak()
  Periodo #criteria.at(2) · RUC #criteria.at(3) · Archivo previsto #criteria.at(4)
]
#v(5pt)
#block(fill: rgb("#fff1c2"), inset: 7pt)[
  #if criteria.at(32) == "annex-consistency-only" {
    *Reporte parcial de consistencia de anexos.* Lista proveedores con datos faltantes en los registros disponibles. La selección y presentación exactas de CONCAR no están verificadas.
  } else {
    *Reporte parcial de revisión.* El archivo de texto PDB no se genera. Los importes se conservan por moneda; no se convierten a soles. La estructura del archivo, el mapeo de campos por destino y la paridad de impresión siguen pendientes.
  }
]
#if criteria.at(32) != "annex-consistency-only" {
  #v(6pt)
  #align(left)[*Totales por proveedor, moneda y destino PDB*]
  #if summaries.len() == 0 {
    align(center)[No hay documentos incluidos para el período seleccionado.]
  } else {
    table(
      columns: (1.7fr, 0.9fr, 0.55fr, 0.7fr, 0.55fr, 0.55fr, 0.8fr, 0.8fr, 0.65fr, 0.65fr, 0.8fr, 0.8fr, 0.8fr),
      align: (left, left, center, center, center, right, right, right, right, right, right, right, right),
      stroke: none,
      table.header(repeat: true,
        [*Proveedor*], [*RUC*], [*Moneda*], [*Destino*], [*Externa*], [*Docs.*],
        [*Base gravada*], [*Inafecta*], [*IGV*], [*ISC*], [*Percepción*], [*Otros imp.*], [*Total*],
      ),
      ..summaries.map(row => (
        row.at(6), row.at(7), row.at(11), row.at(12), row.at(13), row.at(27),
        row.at(21), row.at(22), row.at(23), row.at(24), row.at(25), row.at(33), row.at(26),
      )).flatten(),
    )
  }
}
#v(6pt)
#align(left)[*Consistencia y revisión*]
#if consistency.len() == 0 {
  align(center)[No se detectaron faltantes en los campos disponibles.]
} else {
  table(
    columns: (2fr, 1fr, 1fr, 1fr, 1fr, 1.2fr, 1.2fr),
    align: (left, left, center, center, center, left, left),
    stroke: none,
    table.header(repeat: true,
      [*Proveedor*], [*RUC*], [*PJSR*], [*PNSN*], [*PNSDOC*], [*Datos CAO*], [*Revisión*],
    ),
    ..consistency.map(row => (
      row.at(6), row.at(7), row.at(28), row.at(29), row.at(30), row.at(31), row.at(32),
    )).flatten(),
  )
}
#if criteria.at(32) != "annex-consistency-only" {
  #v(6pt)
  #align(left)[*Detalle documental*]
  #if details.len() == 0 {
    align(center)[No hay documentos para mostrar.]
  } else {
    table(
      columns: (0.65fr, 1.3fr, 0.65fr, 0.65fr, 0.85fr, 0.7fr, 0.75fr, 0.75fr, 0.65fr, 0.65fr, 0.75fr, 0.75fr, 0.75fr),
      align: (left, left, center, left, left, left, right, right, right, right, right, right, right),
      stroke: none,
      table.header(repeat: true,
        [*Estado*], [*Proveedor*], [*Fec. doc.*], [*Tipo SUNAT*], [*Nro. doc.*],
        [*Destino*], [*Base gravada*], [*Inafecta*], [*IGV*], [*ISC*], [*Percepción*], [*Otros imp.*], [*Total*],
      ),
      ..details.map(row => (
        row.at(0), row.at(6), row.at(17), row.at(15), row.at(16), row.at(12),
        row.at(21), row.at(22), row.at(23), row.at(24), row.at(25), row.at(33), row.at(26),
      )).flatten(),
    )
  }
}
