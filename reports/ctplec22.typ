#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/ctplec22.csv") }
#let rows = csv(source)
#if rows.len() < 2 { panic("CTPLEC22 CSV needs a header and criteria row") }
#let headings = rows.first()
#let expected = (
  "record_type", "parity", "month", "currency", "order", "total_by_date",
  "subjournal_summary", "company", "company_extended", "use_extended_company",
  "source", "summary_label", "state", "document_date", "voucher_date",
  "subjournal", "voucher", "sequence_type", "sequence", "register_column",
  "document_type", "series", "document_number", "document_number_end",
  "identity_type", "identity_number", "customer_name", "transaction_currency",
  "taxable_base", "recalculated_base", "exports", "exempt", "unaffected",
  "igv", "recalculated_igv", "isc", "other_taxes", "discount", "icbper",
  "total", "rectified_period", "reference_date", "reference_type",
  "reference_series", "reference_number",
)
#if headings.len() != expected.len() or headings.zip(expected).any(((actual, wanted)) => actual != wanted) {
  panic("CSV columns do not match the CTPLEC22 workpaper")
}
#let data-rows = rows.slice(1)
#let criteria-rows = data-rows.filter(row => row.at(0) == "criteria")
#if criteria-rows.len() != 1 { panic("CTPLEC22 needs one criteria row") }
#let criteria = criteria-rows.first()
#if criteria.len() != headings.len() or criteria.at(1) != "partial" {
  panic("CTPLEC22 criteria row is malformed or missing its partial marker")
}
#let report-rows = data-rows.filter(row => row.at(0) != "criteria")
#let detail-rows = report-rows.filter(row => row.at(0) == "detail")
#let amount-pattern = regex("^-?[0-9]+[.][0-9]{2}$")
#for row in report-rows {
  if row.len() != headings.len() or row.at(1) != "partial" or row.at(0) not in ("detail", "date_total", "subjournal_total", "grand_total") {
    panic("CTPLEC22 row is malformed or missing its partial marker")
  }
  for index in range(28, 40) {
    if row.at(index) != "" and row.at(index).match(amount-pattern) == none {
      panic("Invalid CTPLEC22 amount " + row.at(index))
    }
  }
}
#let company-name = if criteria.at(9) == "S" { criteria.at(8) } else { criteria.at(7) }
#let label(row) = if row.at(0) == "detail" {
  row.at(13)
} else if row.at(0) == "date_total" {
  row.at(11) + " " + row.at(13)
} else if row.at(0) == "subjournal_total" {
  row.at(11) + " " + row.at(15)
} else {
  row.at(11)
}
#let document-label(row) = if row.at(0) == "detail" {
  let range = if row.at(23) == "" { "" } else { "-" + row.at(23) }
  row.at(20) + " " + row.at(21) + " " + row.at(22) + range
} else { "" }
#let voucher(row) = if row.at(0) == "detail" {
  row.at(15) + "-" + row.at(16)
} else { row.at(15) }
#let source-label(row) = if row.at(10) == "monthly_archive" {
  "Archivo mensual"
} else if row.at(10) == "addition" {
  "Adicional"
} else if row.at(10) == "combined" {
  "Ambos"
} else { row.at(10) }
#let display-row(row) = (
  label(row), source-label(row), row.at(12), voucher(row), document-label(row),
  row.at(26), row.at(28), row.at(30), row.at(31), row.at(32), row.at(33),
  row.at(35), row.at(36), row.at(39),
)
#set document(title: "Registro de Ventas con Adicionales · CTPLEC22")
#set page(paper: "a3", flipped: true, numbering: "1", margin: (x: 0.8cm, y: 0.8cm))
#set text(size: 8pt)
#align(center)[
  #text(size: 15pt, weight: "bold")[Registro de Ventas con Adicionales · CTPLEC22]
  \
  #company-name · #criteria.at(2) · Moneda #criteria.at(3) · Orden #criteria.at(4)
]
#v(5pt)
#block(fill: rgb("#fff1c2"), inset: 7pt)[
  *Revisión parcial.* El CSV reúne el archivo mensual y las adiciones CTCPL510.
  Los totales combinan los campos de importe disponibles en ambas fuentes; un
  campo ausente en alguna fuente queda en blanco. El número de identidad no está
  disponible en el CSV de adiciones. Las reglas de fecha, los importes y la
  presentación de CONCAR aún requieren comparación con una salida poblada.
]
#v(5pt)
#if detail-rows.len() == 0 {
  align(center)[No hay comprobantes para el periodo y la moneda seleccionados.]
}
table(
  columns: (1.2fr, 0.8fr, 0.35fr, 0.8fr, 1fr, 1.5fr, 0.8fr, 0.8fr, 0.8fr, 0.8fr, 0.8fr, 0.7fr, 0.8fr, 0.9fr),
  align: (left, left, left, left, left, left, right, right, right, right, right, right, right, right),
  stroke: none,
  table.header(repeat: true,
    [*Fecha / total*], [*Origen*], [*Estado*], [*Comprobante*], [*Documento*],
    [*Cliente*], [*Base afecta*], [*Export.*], [*Exonerado*], [*Inafecto*],
    [*IGV*], [*ISC*], [*Otros*], [*Total*],
  ),
  ..report-rows.map(display-row).flatten(),
)
