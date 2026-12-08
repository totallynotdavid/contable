#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/ctregv15.csv") }
#let rows = csv(source)
#if rows.len() < 2 { panic("CTREGV15 CSV needs a header and criteria row") }
#let headings = rows.first()
#let expected = (
  "record_type", "parity", "month", "currency", "order", "print_voucher_number",
  "print_datetime", "subjournal_summary", "company", "summary_label", "document_date",
  "voucher_date", "subjournal", "voucher", "document_type", "series", "document_number",
  "customer_ruc", "customer_name", "transaction_currency", "taxable_base", "igv", "total",
)
#if headings.len() != expected.len() or headings.zip(expected).any(((actual, wanted)) => actual != wanted) {
  panic("CSV columns do not match the CTREGV15 workpaper")
}
#let data-rows = rows.slice(1)
#let criteria-rows = data-rows.filter(row => row.at(0) == "criteria")
#if criteria-rows.len() != 1 { panic("CTREGV15 needs one criteria row") }
#let criteria = criteria-rows.first()
#if criteria.len() != headings.len() or criteria.at(1) != "partial" {
  panic("CTREGV15 criteria row is malformed or missing its partial marker")
}
#let report-rows = data-rows.filter(row => row.at(0) != "criteria")
#let detail-rows = report-rows.filter(row => row.at(0) == "detail")
#let amount-pattern = regex("^-?[0-9]+[.][0-9]{2}$")
#for row in report-rows {
  if row.len() != headings.len() or row.at(1) != "partial" or row.at(0) not in ("detail", "subjournal_total", "grand_total") {
    panic("CTREGV15 row is malformed or missing its partial marker")
  }
  for index in range(20, 23) {
    if row.at(index).match(amount-pattern) == none {
      panic("Invalid CTREGV15 amount " + row.at(index))
    }
  }
}
#let show-voucher = criteria.at(5) == "S"
#let printed-at = criteria.at(6)
#let document-number(row) = {
  let parts = (row.at(14), row.at(15), row.at(16)).filter(value => value != "")
  parts.join("-")
}
#let display-row(row) = if row.at(0) == "detail" {
  if show-voucher {
    (row.at(10), document-number(row), row.at(18), row.at(20), row.at(21), row.at(22), row.at(12) + "/" + row.at(13))
  } else {
    (row.at(10), document-number(row), row.at(18), row.at(20), row.at(21), row.at(22))
  }
} else {
  if show-voucher {
    (row.at(9) + if row.at(12) == "" { "" } else { " " + row.at(12) }, "", "", row.at(20), row.at(21), row.at(22), "")
  } else {
    (row.at(9) + if row.at(12) == "" { "" } else { " " + row.at(12) }, "", "", row.at(20), row.at(21), row.at(22))
  }
}
#set document(title: "Registro de Ventas Formato Chico · CTREGV15")
#set page(paper: "a4", numbering: "1", margin: (x: 1cm, y: 1cm))
#set text(size: 9pt)
#align(center)[#text(size: 14pt, weight: "bold")[Registro de Ventas · Formato Chico · CTREGV15]]
#align(center)[#criteria.at(8) · #criteria.at(2) · Moneda #criteria.at(3) · Orden #criteria.at(4)]
#if printed-at != "" { align(right)[Fecha y hora de emisión (UTC): #printed-at] }
#v(4pt)
#block(fill: rgb("#fff1c2"), inset: 6pt)[
  *Reporte parcial.* La fuente mensual y las cinco claves de orden se comparten con CTREGV13. Este formato interno presenta un conjunto reducido de campos; las columnas exactas, los totales y la disposición de CONCAR no se han comparado con una salida poblada.
]
#v(4pt)
#if detail-rows.len() == 0 {
  align(center)[No hay comprobantes en el archivo mensual seleccionado.]
}
#let table-headings = if show-voucher {
  ([*Fecha doc.*], [*Documento*], [*Cliente*], [*Base afecta*], [*IGV*], [*Total*], [*Comprobante*])
} else {
  ([*Fecha doc.*], [*Documento*], [*Cliente*], [*Base afecta*], [*IGV*], [*Total*])
}
#let table-columns = if show-voucher {
  (1fr, 1.2fr, 2fr, 0.9fr, 0.7fr, 0.9fr, 1fr)
} else {
  (1fr, 1.2fr, 2fr, 0.9fr, 0.7fr, 0.9fr)
}
table(
  columns: table-columns,
  align: (left, left, left, right, right, right) + if show-voucher { (left,) } else { () },
  stroke: none,
  table.header(repeat: true, ..table-headings),
  ..report-rows.map(display-row).flatten(),
)
