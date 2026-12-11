#let source = sys.inputs.at("data", default: none)
#let report-month = sys.inputs.at("month", default: none)
#let company-ruc = sys.inputs.at("ruc", default: none)
#let format = sys.inputs.at("format", default: "8.3")
#let regime = sys.inputs.at("regime", default: "GENERAL")
#if source == none or source == "" { panic("Provide --input data=/path/to/ctcpl534-review.csv") }
#if report-month == none or company-ruc == none { panic("Provide --input month=YYYY-MM and --input ruc=RUC") }
#if not (format == "8.1" or format == "8.3") { panic("format must be 8.1 or 8.3") }
#let rows = csv(source)
#if rows.len() < 1 { panic("CTCPL534 CSV needs a header") }
#let expected-81 = (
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
#let expected-83 = (
  "period", "cuo", "entry_number", "document_date", "due_date",
  "document_type", "series", "document_number", "document_number_end",
  "identity_type", "identity_number", "supplier_name", "taxable_base", "igv",
  "icbper", "other_taxes", "total_amount", "currency", "exchange_rate",
  "reference_date", "reference_type", "reference_series", "reference_number",
  "detraction_date", "detraction_number", "retention_indicator",
  "goods_service_type", "exchange_rate_error", "unlocated_supplier_error",
  "igv_exemption_renunciation_error", "payment_method_indicator", "state",
)
#let expected = if format == "8.3" { expected-83 } else { expected-81 }
#let headings = rows.first()
#if headings.len() != expected.len() or headings.zip(expected).any(((actual, wanted)) => actual != wanted) {
  panic("CSV columns do not match the selected CTCPL534 PLE schema")
}
#let detail-rows = rows.slice(1)
#let columns = if format == "8.3" {
  (3, 5, 6, 7, 10, 11, 12, 13, 14, 15, 16, 17, 31)
} else {
  (3, 5, 6, 8, 11, 12, 13, 14, 21, 22, 23, 24, 41)
}
#for row in detail-rows {
  if row.len() != expected.len() or row.at(0).len() != 8 {
    panic("CTCPL534 row is malformed")
  }
}
#set document(title: "Registro de Compras PLE #format · revisión")
#set page(paper: "a3", flipped: true, margin: (x: 0.8cm, y: 0.8cm))
#set text(size: 8pt)
#align(center)[
  #text(size: 15pt, weight: "bold")[Registro de Compras · PLE #format]
  \
  #company-ruc · #report-month · #regime
]
#v(5pt)
#block(fill: rgb("#fff1c2"), inset: 7pt)[
  *Paridad parcial.* Este reporte resume los registros PLE emitidos. La selección,
  las reglas RER y los casos rechazados todavía no se han comparado en su
  totalidad con CONCAR.
]
#v(5pt)
#if detail-rows.len() == 0 {
  align(center)[No hay comprobantes en el periodo y moneda seleccionados.]
} else {
  table(
    columns: (0.8fr, 0.35fr, 0.5fr, 0.65fr, 0.8fr, 1.3fr, 0.55fr, 0.5fr, 0.5fr, 0.55fr, 0.65fr, 0.4fr, 0.35fr),
    align: (left, left, left, left, left, left, right, right, right, right, right, left, left),
    stroke: none,
    table.header(repeat: true,
      [*Emisión*], [*Tipo*], [*Serie*], [*Número*], [*RUC*], [*Proveedor*],
      [*Base*], [*IGV*], [*ICBPER*], [*Otros*], [*Total*], [*Moneda*], [*Estado*],
    ),
    ..detail-rows.map(row => (
      row.at(columns.at(0)), row.at(columns.at(1)), row.at(columns.at(2)),
      row.at(columns.at(3)), row.at(columns.at(4)), row.at(columns.at(5)),
      row.at(columns.at(6)), row.at(columns.at(7)), row.at(columns.at(8)),
      row.at(columns.at(9)), row.at(columns.at(10)), row.at(columns.at(11)),
      row.at(columns.at(12)),
    )).flatten(),
  )
}
