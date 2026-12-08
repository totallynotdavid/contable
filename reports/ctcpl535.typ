#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=path/to/ctcpl535.csv") }
#let rows = csv(source)
#if rows.len() < 2 { panic("CTCPL535 CSV must contain a summary row") }
#let headings = rows.first()
#let index(name) = {
  let positions = headings.enumerate().filter(((i, item)) => item == name)
  if positions.len() != 1 { panic("Expected one CTCPL535 column named " + name) }
  positions.first().first()
}
#let records = rows.slice(1).map(row => {
  if row.len() != headings.len() { panic("CTCPL535 row has the wrong number of columns") }
  row
})
#let summary-rows = records.filter(row => row.at(index("record_type")) == "summary")
#if summary-rows.len() != 1 { panic("Expected one CTCPL535 summary row") }
#let summary = summary-rows.first()
#if summary.at(index("parity")) != "partial" { panic("Expected partial report metadata") }
#let month = summary.at(index("month"))
#let currency = summary.at(index("selected_currency"))
#let order = summary.at(index("sort_order"))
#let order-name = summary.at(index("sort_name"))
#let detail-rows = records.filter(row => {
  let kind = row.at(index("record_type"))
  kind == "purchase" or kind == "additional"
})

#set document(title: "Registro de Compras · comprobación PLE")
#set page(paper: "a3", flipped: true, margin: (x: 0.8cm, y: 0.8cm))
#set text(size: 8pt)
#align(center)[
  #text(size: 15pt, weight: "bold")[Registro de Compras · comprobación PLE]
  \
  #month · #currency · orden #order (#order-name)
]
#v(5pt)
#block(fill: rgb("#fff1c2"), inset: 7pt)[
  *Paridad parcial.* El archivo CSV conserva los campos disponibles del registro
  y de los documentos adicionales. El orden 4 aproxima proveedor/identidad y no
  confirma la clave de anexo recuperada. En documentos adicionales sin fecha de
  comprobante enlazada, el orden por esa fecha usa la fecha del documento.
]
#v(5pt)
#grid(
  columns: (1fr, 1fr, 1fr, 1fr),
  [*Compras archivadas:* #summary.at(index("archive_count"))],
  [*Documentos adicionales:* #summary.at(index("additional_count"))],
  [*Total archivado:* #currency #summary.at(index("archive_total"))],
  [*Total combinado:* #currency #summary.at(index("combined_total"))],
)
#v(5pt)
#if detail-rows.len() == 0 {
  align(center)[No hay compras ni documentos adicionales para el periodo.]
} else {
  table(
    columns: (0.62fr, 0.78fr, 0.6fr, 0.65fr, 1.5fr, 0.48fr, 0.9fr, 0.72fr, 0.35fr, 0.8fr, 0.7fr, 0.85fr, 0.35fr),
    align: (left, left, left, left, left, left, left, left, center, right, right, right, center),
    stroke: none,
    table.header(repeat: true,
      [*Tipo*], [*F. comprobante*], [*Subdiario*], [*Comprobante*],
      [*Proveedor*], [*Doc.*], [*Número*], [*F. documento*], [*Col.*],
      [*Base 1*], [*IGV 1*], [*Total*], [*Estado*],
    ),
    ..detail-rows.map(row => (
      if row.at(index("record_type")) == "additional" { "Adicional PLE" } else { "Compra" },
      if order == "3" and row.at(index("voucher_date_basis")) == "document-date-fallback" {
        row.at(index("sort_date")) + " *"
      } else {
        row.at(index("voucher_date"))
      },
      row.at(index("subjournal")),
      row.at(index("voucher")),
      if row.at(index("record_type")) == "additional" { row.at(index("identity_number")) + " " + row.at(index("provider_name")) } else { row.at(index("provider")) + " " + row.at(index("provider_name")) },
      row.at(index("document_type")),
      if row.at(index("series")).len() == 0 {
        row.at(index("document_number"))
      } else {
        row.at(index("series")) + "-" + row.at(index("document_number"))
      },
      row.at(index("document_date")),
      row.at(index("purchase_column")),
      row.at(index("taxable_base_1")),
      row.at(index("igv_1")),
      row.at(index("total_amount")),
      row.at(index("state")),
    )).flatten(),
  )
  #v(4pt)
  #text(size: 7pt)[* Nota:* La fecha marcada con `*` es la fecha de documento usada como sustituto de la fecha de comprobante ausente.]
}
