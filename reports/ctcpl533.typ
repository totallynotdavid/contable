#let source = sys.inputs.at("data", default: none)
#let report-month = sys.inputs.at("month", default: none)
#let company-ruc = sys.inputs.at("ruc", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/ctcpl533-review.csv") }
#if report-month == none or company-ruc == none { panic("Provide --input month=YYYY-MM and --input ruc=RUC") }
#let rows = csv(source)
#if rows.len() < 1 { panic("CTCPL533 CSV needs a header") }
#let headings = rows.first()
#let expected = (
  "period", "cuo", "entry_number", "document_date", "due_date",
  "document_type", "series", "dua_year", "document_number",
  "document_number_end", "identity_type", "identity_number", "supplier_name",
  "taxable_base_1", "igv_1", "taxable_base_2", "igv_2", "taxable_base_3",
  "igv_3", "unaffected_amount", "isc", "icbper", "other_taxes",
  "total_amount", "currency", "exchange_rate", "reference_date",
  "reference_type", "reference_series", "reference_customs_office",
  "reference_number", "detraction_date", "detraction_number",
  "retention_indicator", "goods_service_type", "contract_project",
  "exchange_rate_error", "unlocated_supplier_error",
  "igv_exemption_renunciation_error", "dni_ruc_error",
  "payment_method_indicator", "state",
)
#if headings.len() != expected.len() or headings.zip(expected).any(((actual, wanted)) => actual != wanted) {
  panic("CSV columns do not match the CTCPL533 PLE 8.1 schema")
}
#let detail-rows = rows.slice(1)
#for row in detail-rows {
  if row.len() != headings.len() or row.at(0).len() != 8 or row.at(2).len() < 2 or row.at(41).len() != 1 {
    panic("CTCPL533 row is malformed")
  }
}
#set document(title: "Registro de Compras PLE 8.1 · revisión")
#set page(paper: "a3", flipped: true, margin: (x: 0.8cm, y: 0.8cm))
#set text(size: 8pt)
#align(center)[
  #text(size: 15pt, weight: "bold")[Registro de Compras · PLE 8.1]
  \
  #company-ruc · #report-month
]
#v(5pt)
#block(fill: rgb("#fff1c2"), inset: 7pt)[
  *Revisión parcial.* El CSV de revisión conserva los 42 campos PLE emitidos.
  Esta vista resume comprobantes y no confirma paridad de selección, cálculos ni
  presentación con CONCAR.
]
#v(5pt)
#if detail-rows.len() == 0 {
  align(center)[No hay comprobantes en el periodo y moneda seleccionados.]
} else {
  table(
    columns: (0.9fr, 0.35fr, 0.55fr, 0.7fr, 0.9fr, 1.5fr, 0.55fr, 0.75fr, 0.45fr),
    align: (left, left, left, left, left, left, left, right, left),
    stroke: none,
    table.header(repeat: true,
      [*Emisión*], [*Tipo*], [*Serie*], [*Número*], [*RUC*], [*Proveedor*],
      [*Moneda*], [*Total*], [*Estado*],
    ),
    ..detail-rows.map(row => (
      row.at(3), row.at(5), row.at(6), row.at(8), row.at(11), row.at(12),
      row.at(24), row.at(23), row.at(41),
    )).flatten(),
  )
}
