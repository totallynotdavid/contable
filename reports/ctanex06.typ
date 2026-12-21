#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/ctanex06.csv") }

#let rows = csv(source)
#if rows.len() < 2 { panic("CTANEX06 CSV needs a header and criteria row") }
#let headings = rows.first()
#let expected = (
  "record_type", "parity", "selected_type", "sort_order", "spacing",
  "page_by_type", "type", "type_name", "code", "name", "reference", "ruc",
  "currency", "status",
)
#if headings.len() != expected.len() or headings.zip(expected).any(((actual, wanted)) => actual != wanted) {
  panic("CSV columns do not match the CTANEX06 report")
}
#let data-rows = rows.slice(1)
#if data-rows.any(row => row.len() != expected.len() or row.at(0) not in ("criteria", "detail")) {
  panic("Invalid CTANEX06 record type")
}
#let criteria-rows = data-rows.filter(row => row.at(0) == "criteria")
#if criteria-rows.len() != 1 { panic("CTANEX06 needs exactly one criteria row") }
#let criteria = criteria-rows.first()
#if criteria.len() != expected.len() or criteria.at(1) != "partial" {
  panic("CTANEX06 criteria row is malformed")
}
#let selected-type = criteria.at(2)
#if selected-type != "-" and selected-type.match(regex("^[A-Za-z0-9]$")) == none {
  panic("Invalid selected annex type")
}
#let sort-order = criteria.at(3)
#if sort-order not in ("codigo", "nombre") { panic("Invalid annex sort order") }
#let spacing = criteria.at(4)
#if spacing not in ("1", "2") { panic("Invalid annex spacing") }
#let page-by-type = criteria.at(5)
#if page-by-type not in ("S", "N") { panic("Invalid annex pagination option") }
#let detail-rows = data-rows.filter(row => row.at(0) == "detail")
#for row in detail-rows {
  if (
    row.len() != expected.len() or row.at(1) != "partial"
    or row.at(2) != selected-type or row.at(3) != sort-order
    or row.at(4) != spacing or row.at(5) != page-by-type
  ) {
    panic("CTANEX06 detail row does not match its criteria")
  }
  if (
    row.at(6).match(regex("^[A-Za-z0-9]$")) == none
    or row.at(7) == "" or row.at(8) == "" or row.at(9) == ""
  ) {
    panic("CTANEX06 row has an empty or invalid annex identity")
  }
  if selected-type != "-" and row.at(6) != selected-type {
    panic("CTANEX06 row is outside the selected annex type")
  }
}
#let row-inset = if spacing == "1" { 2pt } else { 5pt }
#let columns = (0.42in, 1.05in, 1.05in, 2fr, 2fr, 1.25fr, 0.55in, 0.55in)
#let alignments = (center, left, left, left, left, left, center, center)
#let display = value => if value == "" { "–" } else { value }
#let render-table(entries) = table(
  columns: columns,
  align: alignments,
  stroke: none,
  inset: (x: 4pt, y: row-inset),
  table.header(
    repeat: true,
    [*Tipo*], [*Descripción del tipo*], [*Código*], [*Nombre*], [*Referencia*],
    [*RUC*], [*Moneda*], [*Estado*],
  ),
  ..entries.map(row => (
    row.at(6), row.at(7), row.at(8), row.at(9), row.at(10), row.at(11),
    display(row.at(12)), row.at(13),
  )).flatten(),
)
#let type-codes = detail-rows.map(row => row.at(6)).dedup()

#set document(title: "Relación de anexos · CTANEX06")
#set page(paper: "a4", numbering: "1", flipped: true, margin: (x: 1.2cm, y: 1.5cm))
#set text(size: 8pt)
#align(center)[#text(size: 15pt, weight: "bold")[Relación de anexos · CTANEX06]]
#align(center)[
  Tipo: #if selected-type == "-" { "todos (SIN ANEXO)" } else { selected-type }
  · Orden: #sort-order · Espaciado: #spacing · Paginado por tipo: #page-by-type
]
#v(5pt)
#block(fill: rgb("#fff1c2"), inset: 7pt)[
  *Trabajo parcial.* El filtro, el orden, el espaciado y el paginado siguen las
  opciones documentadas. La presentación no se ha comparado con una salida de
  CONCAR.
]
#v(5pt)
#if detail-rows.len() == 0 {
  align(center)[No hay anexos para los filtros seleccionados.]
} else if page-by-type == "S" {
  for (group-index, type-code) in type-codes.enumerate() {
    if group-index > 0 { pagebreak() }
    let group = detail-rows.filter(row => row.at(6) == type-code)
    align(left)[#text(size: 10pt, weight: "bold")[Tipo #type-code · #group.first().at(7)]]
    render-table(group)
  }
} else {
  render-table(detail-rows)
}
