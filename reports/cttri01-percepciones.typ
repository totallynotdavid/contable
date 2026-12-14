#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=...") }
#let rows = csv(source)
#if rows.len() < 2 { panic("The CSV must contain perception criteria") }
#let headings = rows.first()
#let index(name) = {
  let positions = headings.enumerate().filter(((i, item)) => item == name)
  if positions.len() != 1 { panic("Expected one CSV column named " + name) }
  positions.first().first()
}
#let type-index = index("record_type")
#let period-index = index("period")
#let parity-index = index("parity")
#let subjournal-index = index("subjournal")
#let ruc-index = index("ruc")
#let perception-type-index = index("perception_document_type")
#let perception-series-index = index("perception_series")
#let perception-number-index = index("perception_number")
#let perception-date-index = index("perception_date")
#let perception-amount-index = index("perception_amount")
#let source-type-index = index("source_document_type")
#let source-series-index = index("source_series")
#let source-number-index = index("source_number")
#let source-date-index = index("source_date")
#let total-index = index("total_voucher")
#let criteria = rows.at(1)
#if criteria.len() != headings.len() or criteria.at(type-index) != "criteria" or criteria.at(parity-index) != "partial" {
  panic("Expected a partial CTTRI01 perception result")
}
#let details = rows.slice(2)
#for row in details {
  if row.len() != headings.len() or row.at(type-index) != "detail" or row.at(period-index) != criteria.at(period-index) {
    panic("Invalid CTTRI01 perception detail row")
  }
}
#set document(title: "Detalle de percepciones · CTTRI01")
#set page(paper: "a3", flipped: true, numbering: "1", margin: (x: 0.8cm, y: 0.8cm))
#set text(size: 7pt)
#align(center)[#text(size: 14pt, weight: "bold")[Detalle de percepciones · CTTRI01]]
#align(center)[Periodo: #criteria.at(period-index)]
#v(4pt)
#text(size: 7pt, weight: "bold")[Paridad parcial: la consulta SQL se reconstruye desde CSV; el año de ejercicio, los TXT SUNAT y la comparación con datos SQL poblados siguen pendientes.]
#v(6pt)
#if details.len() == 0 {
  align(center)[No hay percepciones para el periodo seleccionado.]
} else {
  table(
    columns: (0.55in, 0.85in, 0.5in, 0.55in, 0.65in, 0.7in, 0.75in, 0.5in, 0.55in, 0.65in, 0.7in, 0.75in),
    align: (left, left, center, left, left, center, right, center, left, left, center, right),
    stroke: none,
    inset: (x: 2pt, y: 3pt),
    table.header(repeat: true,
      [*SD*], [*RUC*], [*Tipo perc.*], [*Serie perc.*], [*Nro. perc.*], [*Fecha perc.*], [*Importe perc.*], [*Tipo doc.*], [*Serie doc.*], [*Nro. doc.*], [*Fecha doc.*], [*Total comprobante*],
    ),
    ..details.map(row => (
      row.at(subjournal-index),
      row.at(ruc-index),
      row.at(perception-type-index),
      row.at(perception-series-index),
      row.at(perception-number-index),
      row.at(perception-date-index),
      row.at(perception-amount-index),
      row.at(source-type-index),
      row.at(source-series-index),
      row.at(source-number-index),
      row.at(source-date-index),
      row.at(total-index),
    )).flatten(),
  )
}
#v(6pt)
#align(right)[Filas: #details.len()]
