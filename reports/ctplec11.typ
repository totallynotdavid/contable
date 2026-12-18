#let source = sys.inputs.at("data", default: none)
#let report-month = sys.inputs.at("month", default: none)
#let company-ruc = sys.inputs.at("ruc", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/ctplec11-review.csv") }
#if report-month == none or company-ruc == none { panic("Provide --input month=YYYY-MM and --input ruc=RUC") }
#let rows = csv(source)
#if rows.len() < 1 { panic("CTPLEC11 CSV needs a header") }
#let headings = rows.first()
#let expected = (
  "period", "cuo", "entry_number", "document_date", "due_date",
  "document_type", "series", "document_number", "document_number_end",
  "customer_identity_type", "customer_identity_number", "customer_name",
  "export_value", "taxable_base", "base_discount", "igv", "igv_discount",
  "exempt", "unaffected", "isc", "rice_base", "rice_igv",
  "other_concepts_taxes_charges", "total", "currency", "exchange_rate",
  "reference_date", "reference_type", "reference_series", "reference_number",
  "contract", "exchange_rate_error", "payment_method_indicator", "state",
)
#if headings.len() != expected.len() or headings.zip(expected).any(((actual, wanted)) => actual != wanted) {
  panic("CSV columns do not match the CTPLEC11 PLE 4.0 schema")
}
#let detail-rows = rows.slice(1)
#for row in detail-rows {
  if row.len() != headings.len() or row.at(0).len() != 8 or row.at(33).len() != 1 {
    panic("CTPLEC11 row is malformed")
  }
}
#set document(title: "Registro de Ventas PLE 4.0 · revisión")
#set page(paper: "a3", flipped: true, margin: (x: 0.8cm, y: 0.8cm))
#set text(size: 8pt)
#align(center)[
  #text(size: 15pt, weight: "bold")[Registro de Ventas e Ingresos · PLE 4.0]
  \
  #company-ruc · #report-month
]
#v(5pt)
#block(fill: rgb("#fff1c2"), inset: 7pt)[
  *Revisión parcial.* El archivo usa los 34 campos del Anexo 1, numeral 14.1,
  de la Resolución SUNAT N.° 361-2015. El campo 23 suma ICBPER y otros
  conceptos tributarios del archivo de trabajo; la selección y presentación
  completas de CONCAR no están verificadas.
]
#v(5pt)
#if detail-rows.len() == 0 {
  align(center)[No hay comprobantes en el periodo seleccionado.]
} else {
  table(
    columns: (0.9fr, 0.35fr, 0.55fr, 0.7fr, 0.9fr, 1.5fr, 0.55fr, 0.75fr, 0.45fr),
    align: (left, left, left, left, left, left, left, right, left),
    stroke: none,
    table.header(repeat: true,
      [*Emisión*], [*Tipo*], [*Serie*], [*Número*], [*RUC/DNI*], [*Cliente*],
      [*Moneda*], [*Total*], [*Estado*],
    ),
    ..detail-rows.map(row => (
      row.at(3), row.at(5), row.at(6), row.at(7), row.at(10), row.at(11),
      row.at(24), row.at(23), row.at(33),
    )).flatten(),
  )
}
