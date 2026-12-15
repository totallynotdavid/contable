#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/ctbalc17.csv") }
#let rows = csv(source)
#let expected = (
  "record_type", "parity", "subjournal", "voucher", "sequence", "account",
  "account_name", "annex_type", "annex", "annex_name", "cost_center",
  "cost_center_label", "payment_method", "payment_method_label", "side",
  "us_amount", "mn_amount", "document_type", "document_number", "document_date",
  "due_date", "glosa", "area", "area_label", "reference_annex_type",
  "reference_annex", "reference_annex_name", "reference_document_type",
  "reference_document_number", "reference_document_date", "exchange_rate_type",
  "exchange_rate_type_name", "rate_amount", "base_us_amount", "base_mn_amount",
)
#if rows.len() != 2 { panic("CTBALC17 CSV needs exactly one selected detail row") }
#if rows.first().len() != expected.len() or rows.first().zip(expected).any(((actual, expected)) => actual != expected) {
  panic("CSV columns do not match the CTBALC17 contract")
}
#let line = rows.at(1)
#if line.len() != expected.len() or line.at(0) != "detail" or line.at(1) != "partial" {
  panic("CTBALC17 detail row is malformed or lacks its partial marker")
}
#if line.at(2) == "" or line.at(3) == "" or line.at(4) == "" {
  panic("CTBALC17 detail row has an incomplete voucher key")
}
#let amount-pattern = regex("^-?[0-9]+[.][0-9]{2}$")
#for amount in (line.at(15), line.at(16), line.at(32), line.at(33), line.at(34)) {
  if amount.match(amount-pattern) == none { panic("Invalid CTBALC17 amount " + amount) }
}
#let company = sys.inputs.at("company", default: "")
#set document(title: "Detalle de línea · CTBALC17")
#set page(width: 21cm, height: 29.7cm, numbering: "1", margin: (x: 1.6cm, y: 1.4cm))
#set text(size: 9pt)
#if company != "" { align(center)[#text(size: 11pt, weight: "bold")[#company]] }
#align(center)[#text(size: 14pt, weight: "bold")[Detalle de Comprobante · CTBALC17]]
#align(center)[Comprobante: #line.at(2)-#line.at(3) · Secuencia: #line.at(4)]
#v(7pt)
#text(fill: red)[Paridad parcial: selección y campos recuperados; formato y valores no comparados con resultados SQL poblados.]
#v(8pt)
#table(
  columns: (1fr, 1.5fr, 1fr, 1.5fr),
  inset: (x: 4pt, y: 4pt),
  stroke: (bottom: 0.4pt + gray),
  [*Cuenta*], [#line.at(5) · #line.at(6)], [*Anexo*], [#line.at(7)-#line.at(8) · #line.at(9)],
  [*Centro de costo*], [#line.at(11) · #line.at(10)], [*Medio de pago*], [#line.at(13) · #line.at(12)],
  [*Debe/Haber*], [#line.at(14)], [*Importe US*], [#line.at(15)],
  [*Importe MN*], [#line.at(16)], [*Tipo de documento*], [#line.at(17)],
  [*Número de documento*], [#line.at(18)], [*Fecha del documento*], [#line.at(19)],
  [*Fecha de vencimiento*], [#line.at(20)], [*Área*], [#line.at(22) · #line.at(23)],
  [*Anexo de referencia*], [#line.at(24)-#line.at(25) · #line.at(26)],
  [*Documento de referencia*], [#line.at(27)-#line.at(28) · #line.at(29)],
  [*Tipo de cambio*], [#line.at(30) · #line.at(31)], [*Importe tasa*], [#line.at(32)],
  [*Base US*], [#line.at(33)], [*Base MN*], [#line.at(34)],
)
#v(9pt)
[*Glosa*]
#block(width: 100%, inset: 6pt, fill: luma(246), radius: 2pt)[#line.at(21)]
