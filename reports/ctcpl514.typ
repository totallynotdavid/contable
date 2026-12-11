#let source = sys.inputs.at("data", default: none)
#let report-month = sys.inputs.at("month", default: none)
#let company-ruc = sys.inputs.at("ruc", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/ctcpl514-review.csv") }
#if report-month == none or company-ruc == none { panic("Provide --input month=YYYY-MM and --input ruc=RUC") }
#let rows = csv(source)
#if rows.len() < 1 { panic("CTCPL514 CSV needs a header") }
#let headings = rows.first()
#let expected = (
  "period", "cuo", "entry_number", "document_date", "due_date",
  "document_type", "series", "document_number", "document_number_end",
  "customer_identity_type", "customer_identity_number", "customer_name",
  "export_value", "taxable_base", "base_discount", "igv", "igv_discount",
  "exempt", "unaffected", "isc", "rice_base", "rice_igv", "icbper",
  "other_taxes", "total", "currency", "exchange_rate", "reference_date",
  "reference_type", "reference_series", "reference_number", "contract",
  "exchange_rate_error", "payment_method_indicator", "state",
)
#if headings.len() != expected.len() or headings.zip(expected).any(((actual, wanted)) => actual != wanted) {
  panic("CSV columns do not match the CTCPL514 PLE 14.1 schema")
}
#let detail-rows = rows.slice(1)
#let report-period = report-month.replace("-", "") + "00"
#let amount-pattern = regex("^-?[0-9]+[.][0-9]{2}$")
#for row in detail-rows {
  if row.len() != headings.len() { panic("Malformed CTCPL514 row") }
  let status = row.at(34)
  let prior-period = status in ("8", "9")
  let current-period = status == "1" and row.at(0) == report-period
  if row.at(0).match(regex("^[0-9]{6}00$")) == none
    or not (current-period or prior-period)
    or (prior-period and row.at(0) >= report-period) {
    panic("CTCPL514 row has an invalid period or state")
  }
  if not (row.at(25) in ("PEN", "USD")) { panic("Invalid CTCPL514 currency " + row.at(25)) }
  if row.at(26).match(regex("^[0-9][.][0-9]{3}$")) == none or row.at(26) == "0.000" {
    panic("Invalid CTCPL514 exchange rate " + row.at(26))
  }
  for index in range(12, 25) {
    if row.at(index).match(amount-pattern) == none {
      panic("Invalid CTCPL514 amount " + row.at(index))
    }
  }
}
#set document(title: "Registro de Ventas PLE 14.1 · revisión")
#set page(paper: "a3", flipped: true, margin: (x: 0.8cm, y: 0.8cm))
#set text(size: 8pt)
#align(center)[
  #text(size: 15pt, weight: "bold")[Registro de Ventas e Ingresos · PLE 14.1]
  \
  #company-ruc · #report-month
]
#v(5pt)
#block(fill: rgb("#fff1c2"), inset: 7pt)[
  *Revisión parcial.* Incluye facturas 01, recibos 03 y notas de crédito 07 de
  CTREGV11. Las notas 07 se limitan a ajustes de base gravada e IGV con
  referencia 01 o 03. También incluye adiciones CTCPL510 con estado 8 o 9 y
  periodo anterior. La identidad del cliente de cada adición se toma de su
  documento y secuencia coincidentes en CTREGV11. Otros comprobantes y la
  paridad con CONCAR siguen sin verificarse.
]
#v(5pt)
#if detail-rows.len() == 0 {
  align(center)[No hay comprobantes compatibles para el periodo seleccionado.]
} else {
  table(
    columns: (
      0.65fr, 0.8fr, 0.35fr, 0.5fr, 0.65fr, 1.2fr, 0.4fr,
      0.55fr, 0.35fr, 1.1fr, 0.55fr, 0.6fr, 0.6fr, 0.6fr,
      0.55fr, 0.55fr, 0.5fr, 0.6fr, 0.6fr, 0.75fr, 0.4fr,
    ),
    align: (
      left, left, left, left, left, left, center, right, left, left,
      right, right, right, right, right, right, right, right, right,
      right, center,
    ),
    stroke: none,
    table.header(repeat: true,
      [*Periodo*], [*Emisión*], [*Tipo*], [*Serie*], [*Número*],
      [*Documento ref.*], [*Moneda*], [*T/C*], [*Tipo ID*], [*Cliente*],
      [*Exportación*], [*Base afecta*], [*Descuento base*],
      [*Inafecta*], [*IGV*], [*Desc. IGV*], [*ISC*], [*ICBPER*], [*Otros impuestos*],
      [*Total*], [*Estado*],
    ),
    ..detail-rows.map(row => (
      row.at(0), row.at(3), row.at(5), row.at(6), row.at(7),
      if row.at(27) == "" {
        ""
      } else {
        row.at(27) + " " + row.at(28) + " " + row.at(29) + "-" + row.at(30)
      },
      row.at(25), row.at(26), row.at(9) + " " + row.at(10), row.at(11),
      row.at(12), row.at(13), row.at(14), row.at(18), row.at(15), row.at(16),
      row.at(19), row.at(22), row.at(23), row.at(24), row.at(34),
    )).flatten(),
  )
}
