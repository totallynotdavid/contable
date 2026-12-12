#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/ctregv20.csv") }
#let rows = csv(source)
#if rows.len() < 2 { panic("CTREGV20 CSV needs a header and criteria row") }
#let headings = rows.first()
#let expected = (
  "record_type", "parity", "month", "currency", "order", "total_by_date",
  "company", "summary_label", "document_date", "voucher_date", "subjournal",
  "document_type", "series", "document_number", "customer_name", "exports", "total",
)
#if headings.len() != expected.len() or headings.zip(expected).any(((actual, wanted)) => actual != wanted) {
  panic("CSV columns do not match the CTREGV20 workpaper")
}
#let data-rows = rows.slice(1)
#let criteria-rows = data-rows.filter(row => row.at(0) == "criteria")
#if criteria-rows.len() != 1 { panic("CTREGV20 needs one criteria row") }
#let criteria = criteria-rows.first()
#if criteria.len() != headings.len() or criteria.at(1) != "partial" {
  panic("CTREGV20 criteria row is malformed or missing its partial marker")
}
#let show-subjournal = criteria.at(4) == "5"
#let report-rows = data-rows.filter(row => row.at(0) != "criteria")
#let detail-rows = report-rows.filter(row => row.at(0) == "detail")
#let amount-pattern = regex("^-?[0-9]+[.][0-9]{2}$")
#for row in report-rows {
  if row.len() != headings.len() or row.at(1) != "partial" or row.at(0) not in ("detail", "date_total", "grand_total") {
    panic("CTREGV20 row is malformed or missing its partial marker")
  }
  for index in range(15, 17) {
    if row.at(index).match(amount-pattern) == none {
      panic("Invalid CTREGV20 amount " + row.at(index))
    }
  }
}
#let first-cell(row) = if row.at(0) == "date_total" {
  row.at(7) + " " + row.at(8)
} else if row.at(0) == "grand_total" {
  row.at(7)
} else {
  row.at(8)
}
#let document-number(row) = {
  let parts = (row.at(11), row.at(12), row.at(13)).filter(value => value != "")
  parts.join("-")
}
#let subjournal-heading = if show-subjournal { ([*Subd.*],) } else { () }
#let display-row(row) = if row.at(0) == "detail" {
  (
    row.at(8), row.at(9),
    ..(if show-subjournal { (row.at(10),) } else { () }),
    document-number(row), row.at(14),
    row.at(15), row.at(16),
  )
} else {
  (
    first-cell(row), "",
    ..(if show-subjournal { ("",) } else { () }),
    "", "", row.at(15), row.at(16),
  )
}
#set document(title: "Registro de Ventas Exportación Formato Chico · CTREGV20")
#set page(paper: "a4", flipped: true, numbering: "1", margin: (x: 1cm, y: 1cm))
#set text(size: 8pt)
#align(center)[#text(size: 14pt, weight: "bold")[Registro de Ventas Exportación · Formato Chico · CTREGV20]]
#align(center)[#criteria.at(6) · #criteria.at(2) · Moneda #criteria.at(3) · Orden #criteria.at(4)]
#v(4pt)
#block(fill: rgb("#fff1c2"), inset: 6pt)[
  *Reporte parcial de uso interno.* Se conserva el importe almacenado de exportaciones y se usa el archivo mensual de ventas. El manual no define qué comprobantes incluye este formato ni sus columnas exactas; por eso el reporte mantiene las filas de la fuente y no pretende reproducir la salida de CONCAR.
]
#v(4pt)
#if detail-rows.len() == 0 {
  align(center)[No hay comprobantes en el archivo mensual seleccionado.]
}
table(
  columns: if show-subjournal {
    (0.8fr, 0.8fr, 0.5fr, 1fr, 2fr, 0.8fr, 0.8fr)
  } else {
    (0.8fr, 0.8fr, 1fr, 2fr, 0.8fr, 0.8fr)
  },
  align: if show-subjournal {
    (left, left, left, left, left, right, right)
  } else {
    (left, left, left, left, right, right)
  },
  stroke: none,
  table.header(repeat: true,
    [*Fecha doc.*], [*Fecha compr.*], ..subjournal-heading,
    [*Documento*], [*Cliente*],
    [*Exportaciones*], [*Total*],
  ),
  ..report-rows.map(display-row).flatten(),
)
