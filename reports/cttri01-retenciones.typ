#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=...") }
#let rows = csv(source)
#if rows.len() < 2 { panic("The CSV must contain retention criteria") }
#let headings = rows.first()
#let index(name) = {
  let positions = headings.enumerate().filter(((i, item)) => item == name)
  if positions.len() != 1 { panic("Expected one CSV column named " + name) }
  positions.first().first()
}
#let type-index = index("record_type")
#let period-index = index("period")
#let parity-index = index("parity")
#let ruc-index = index("ruc")
#let source-type-index = index("source_document_type")
#let source-series-index = index("source_series")
#let source-number-index = index("source_number")
#let retention-amount-index = index("retention_amount")
#let retention-type-index = index("retention_document_type")
#let retention-series-index = index("retention_series")
#let retention-number-index = index("retention_number")
#let retention-date-index = index("retention_document_date")
#let voucher-amount-index = index("voucher_amount")
#let annex-type-index = index("annex_type")
#let annex-index = index("annex")
#let source-date-index = index("source_document_date")
#let criteria = rows.at(1)
#if criteria.len() != headings.len() or criteria.at(type-index) != "criteria" or criteria.at(parity-index) != "partial" {
  panic("Expected a partial CTTRI01 retention result")
}
#let details = rows.slice(2)
#for row in details {
  if row.len() != headings.len() or row.at(type-index) != "detail" or row.at(period-index) != criteria.at(period-index) {
    panic("Invalid CTTRI01 retention detail row")
  }
}
#set document(title: "Detalle de retenciones · CTTRI01")
#set page(paper: "a3", flipped: true, numbering: "1", margin: (x: 0.8cm, y: 0.8cm))
#set text(size: 7pt)
#align(center)[#text(size: 14pt, weight: "bold")[Detalle de retenciones · CTTRI01]]
#align(center)[Periodo: #criteria.at(period-index)]
#v(4pt)
#text(size: 7pt, weight: "bold")[Paridad parcial: el reporte reconstruye la consulta desde CSV; el año de ejercicio, los TXT SUNAT y la comparación con datos SQL poblados siguen pendientes.]
#v(6pt)
#if details.len() == 0 {
  align(center)[No hay retenciones para el periodo seleccionado.]
} else {
  table(
    columns: (0.75in, 0.55in, 0.5in, 0.65in, 0.75in, 0.55in, 0.55in, 0.65in, 0.65in, 0.8in, 0.45in, 0.75in, 0.7in),
    align: (left, center, left, left, right, center, left, left, center, right, center, left, center),
    stroke: none,
    inset: (x: 2pt, y: 3pt),
    table.header(repeat: true,
      [*RUC*], [*Tipo origen*], [*Serie origen*], [*Nro. origen*], [*Importe retención*], [*Tipo retención*], [*Serie retención*], [*Nro. retención*], [*Fecha retención*], [*Valor comprobante*], [*Tipo anexo*], [*Anexo*], [*Fecha origen*],
    ),
    ..details.map(row => (
      row.at(ruc-index),
      row.at(source-type-index),
      row.at(source-series-index),
      row.at(source-number-index),
      row.at(retention-amount-index),
      row.at(retention-type-index),
      row.at(retention-series-index),
      row.at(retention-number-index),
      row.at(retention-date-index),
      row.at(voucher-amount-index),
      row.at(annex-type-index),
      row.at(annex-index),
      row.at(source-date-index),
    )).flatten(),
  )
}
#v(6pt)
#align(right)[Filas: #details.len()]
