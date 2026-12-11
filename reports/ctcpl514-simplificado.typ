#let source = sys.inputs.at("data", default: none)
#let report-month = sys.inputs.at("month", default: none)
#let company-ruc = sys.inputs.at("ruc", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/ctcpl514-simplificado-review.csv") }
#if report-month == none or company-ruc == none { panic("Provide --input month=YYYY-MM and --input ruc=RUC") }
#let rows = csv(source)
#if rows.len() < 1 { panic("CTCPL514 simplified CSV needs a header") }
#let headings = rows.first()
#let expected = (
  "period", "cuo", "entry_number", "document_date", "due_date",
  "document_type", "series", "document_number", "document_number_end",
  "customer_identity_type", "customer_identity_number", "customer_name",
  "taxable_base", "igv", "icbper", "other_taxes", "total", "currency",
  "exchange_rate", "reference_date", "reference_type", "reference_series",
  "reference_number", "exchange_rate_error", "payment_method_indicator", "state",
)
#if headings.len() != expected.len() or headings.zip(expected).any(((actual, wanted)) => actual != wanted) {
  panic("CSV columns do not match the CTCPL514 PLE 14.2 schema")
}
#let detail-rows = rows.slice(1)
#let report-period = report-month.replace("-", "") + "00"
#let amount-pattern = regex("^-?[0-9]+[.][0-9]{2}$")
#for row in detail-rows {
  if row.len() != headings.len() { panic("Malformed CTCPL514 simplified row") }
  let status = row.at(25)
  let prior-period = status in ("8", "9")
  let current-period = status == "1" and row.at(0) == report-period
  if row.at(0).match(regex("^[0-9]{6}00$")) == none
    or not (current-period or prior-period)
    or (prior-period and row.at(0) >= report-period) {
    panic("CTCPL514 simplified row has an invalid period or state")
  }
  if not (row.at(17) in ("PEN", "USD")) { panic("Invalid CTCPL514 simplified currency " + row.at(17)) }
  if row.at(18).match(regex("^[0-9][.][0-9]{3}$")) == none or row.at(18) == "0.000" {
    panic("Invalid CTCPL514 simplified exchange rate " + row.at(18))
  }
  for index in range(12, 17) {
    if row.at(index).match(amount-pattern) == none {
      panic("Invalid CTCPL514 simplified amount " + row.at(index))
    }
  }
}
#set document(title: "Registro de Ventas Simplificado PLE 14.2 · revisión")
#set page(paper: "a3", flipped: true, margin: (x: 0.8cm, y: 0.8cm))
#set text(size: 8pt)
#align(center)[
  #text(size: 15pt, weight: "bold")[Registro de Ventas e Ingresos Simplificado · PLE 14.2]
  \
  #company-ruc · #report-month
]
#v(5pt)
#block(fill: rgb("#fff1c2"), inset: 7pt)[
  *Revisión parcial.* Incluye facturas 01 y recibos 03, además de notas de
  crédito 07 del mismo periodo que ajustan base gravada e IGV y tienen una
  referencia 01 o 03. Rechaza notas de crédito de periodos anteriores porque
  PLE 14.2 no tiene campos de descuento. También rechaza exportaciones,
  operaciones exoneradas o inafectas, descuentos, ISC y bases de arroz. Las
  filas del archivo mensual salen con estado 1; el origen no tiene un indicador
  de anulación verificado, así que compruebe que no haya comprobantes anulados
  antes de usar el TXT. No incluye la opción de régimen RER. El indicador de
  pago con medios de pago queda vacío porque el archivo fuente no aporta ese
  dato. La paridad de cálculo o presentación con CONCAR no está verificada.
]
#v(5pt)
#if detail-rows.len() == 0 {
  align(center)[No hay comprobantes compatibles para el periodo seleccionado.]
} else {
  table(
    columns: (
      0.7fr, 0.8fr, 0.35fr, 0.55fr, 0.75fr, 1.2fr, 0.45fr, 0.55fr,
      0.35fr, 1.2fr, 0.8fr, 0.7fr, 0.7fr, 0.8fr, 0.35fr,
    ),
    align: (
      left, left, center, left, left, left, center, right, left, left,
      right, right, right, right, center,
    ),
    stroke: none,
    table.header(repeat: true,
      [*Periodo*], [*Emisión*], [*Tipo*], [*Serie*], [*Número*],
      [*Documento ref.*], [*Moneda*], [*T/C*], [*Tipo ID*], [*Cliente*],
      [*Base gravada*], [*IGV*], [*ICBPER*],
      [*Otros tributos*], [*Estado*],
    ),
    ..detail-rows.map(row => (
      row.at(0), row.at(3), row.at(5), row.at(6), row.at(7),
      if row.at(19) == "" {
        ""
      } else {
        row.at(19) + " " + row.at(20) + " " + row.at(21) + "-" + row.at(22)
      },
      row.at(17), row.at(18), row.at(9) + " " + row.at(10), row.at(11),
      row.at(12), row.at(13), row.at(14),
      row.at(15), row.at(25),
    )).flatten(),
  )
}
