#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/ctbalc16.csv") }
#let rows = csv(source)
#let expected = (
  "record_type", "parity", "subjournal", "voucher", "voucher_date", "status",
  "currency", "conversion_flag", "description", "origin", "user", "conversion_type",
  "exchange_rate", "rate_selection", "changed_time", "changed_date", "sequence", "account",
  "annex", "cost_center", "side", "mn_debit", "mn_credit", "us_debit", "us_credit",
  "document_type", "document_number", "document_date", "line_description",
  "attachment_controls", "xml_attachments", "pdf_attachments",
)
#if rows.len() < 3 { panic("CTBALC16 CSV needs a header, voucher header, and total row") }
#if rows.first().len() != expected.len() or rows.first().zip(expected).any(((actual, expected)) => actual != expected) {
  panic("CSV columns do not match the CTBALC16 contract")
}
#let header = rows.at(1)
#if header.len() != expected.len() or header.at(0) != "header" or header.at(1) != "partial" {
  panic("CTBALC16 voucher header is malformed or lacks its partial marker")
}
#let records = rows.slice(2)
#if records.last().len() != expected.len() or records.last().at(0) != "total" or records.last().at(1) != "partial" {
  panic("CTBALC16 CSV needs a final total row with a partial marker")
}
#let total = records.last()
#if total.at(2) != header.at(2) or total.at(3) != header.at(3) or total.at(16) != "TOTAL" {
  panic("CTBALC16 total does not match the selected voucher")
}
#let details = records.slice(0, records.len() - 1)
#let amount-pattern = regex("^-?[0-9]+[.][0-9]{2}$")
#for row in details {
  if row.len() != expected.len() or row.at(0) != "detail" or row.at(1) != "partial" {
    panic("CTBALC16 detail row is malformed or lacks its partial marker")
  }
  if row.at(2) != header.at(2) or row.at(3) != header.at(3) {
    panic("CTBALC16 detail row belongs to a different voucher")
  }
  for amount in row.slice(21, 25) {
    if amount.match(amount-pattern) == none { panic("Invalid CTBALC16 amount " + amount) }
  }
}
#for amount in total.slice(21, 25) {
  if amount.match(amount-pattern) == none { panic("Invalid CTBALC16 total " + amount) }
}
#let company = sys.inputs.at("company", default: "")
#let voucher-key = header.at(2) + "-" + header.at(3)
#let cells(row) = (
  [#row.at(16)], [#row.at(17)], [#row.at(18)], [#row.at(19)], [#row.at(20)],
  [#row.at(21)], [#row.at(22)], [#row.at(23)], [#row.at(24)], [#row.at(25)],
  [#row.at(26)], [#row.at(27)], [#row.at(28)],
)
#set document(title: "Consulta de Comprobante · CTBALC16")
#set page(width: 29.7cm, height: 21cm, numbering: "1", margin: (x: 1cm, y: 0.9cm))
#set text(size: 8pt)
#if company != "" { align(center)[#text(size: 11pt, weight: "bold")[#company]] }
#align(center)[#text(size: 14pt, weight: "bold")[Consulta de Comprobante · CTBALC16]]
#align(center)[Comprobante: #voucher-key · Fecha: #header.at(4) · Estado: #header.at(5)]
#align(center)[Moneda: #header.at(6) · Conversión: #header.at(7) · Origen: #header.at(9)]
#v(4pt)
#text(fill: red)[Paridad parcial: formato y orden visual no comparados con resultados poblados. CTBALC17, el detalle de línea, permanece abierto.]
#v(5pt)
#grid(
  columns: (1fr, 1fr),
  [*Glosa:* #header.at(8)], [*Usuario:* #header.at(10)],
  [*Tipo conversión:* #header.at(11)], [*Tipo de cambio:* #header.at(12)],
  [*Selección de cambio:* #header.at(13)], [*Hora de actualización:* #header.at(14)],
  [*Fecha de actualización:* #header.at(15)], [*Adjuntos:* #header.at(29)],
)
#v(5pt)
#if details.len() == 0 {
  align(center)[No hay líneas para el comprobante seleccionado.]
} else {
  table(
    columns: (0.65fr, 1.05fr, 0.65fr, 0.8fr, 0.35fr, 0.8fr, 0.8fr, 0.8fr, 0.8fr, 0.55fr, 1.15fr, 0.9fr, 1.8fr),
    align: (left, left, left, left, center, right, right, right, right, left, left, left, left),
    stroke: none,
    inset: (x: 2pt, y: 2.5pt),
    table.header(repeat: true,
      [*Secuencia*], [*Cuenta*], [*Anexo*], [*Centro*], [*D/H*],
      [*Debe MN*], [*Haber MN*], [*Debe US*], [*Haber US*], [*TD*],
      [*Nro. doc.*], [*Fecha doc.*], [*Glosa*],
    ),
    ..details.map(row => cells(row)).flatten(),
  )
}
#align(right)[*Totales · MN* Debe: #total.at(21) · Haber: #total.at(22) · *US* Debe: #total.at(23) · Haber: #total.at(24)]
#v(6pt)
*XML:* #if header.at(30) == "" { "sin registros o sin exportar" } else { header.at(30) } \
*PDF:* #if header.at(31) == "" { "sin registros o sin exportar" } else { header.at(31) }
