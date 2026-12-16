#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/ctbalc13-results.csv") }
#let rows = csv(source)
#let expected = (
  "record_type", "parity", "route", "scope", "month", "currency", "account",
  "account_name", "annex_type", "annex", "annex_name", "cost_center_filter",
  "subjournal", "voucher", "date", "cost_center", "cost_center_name", "debit",
  "credit", "document_type", "document_number", "document_date", "due_date",
  "area", "area_name", "glosa", "reference_annex_type", "reference_annex",
)
#if rows.len() < 3 { panic("CTBALC13 results CSV needs criteria, movement rows, and a total") }
#if rows.first().len() != expected.len() or rows.first().zip(expected).any(((actual, expected)) => actual != expected) {
  panic("CSV columns do not match the CTBALC13 results contract")
}
#let criteria = rows.at(1)
#if criteria.len() != expected.len() or criteria.at(0) != "criteria" or criteria.at(1) != "partial" {
  panic("CTBALC13 results criteria is malformed or lacks its partial marker")
}
#if criteria.at(2) not in ("02", "03") or criteria.at(3) not in ("acumulado", "mensual") or criteria.at(4).match(regex("^[0-9]{4}-(0[1-9]|1[0-2])$")) == none or criteria.at(5) not in ("MN", "US") or criteria.at(6) == "" or (criteria.at(8) == "" and criteria.at(9) != "") {
  panic("CTBALC13 results selection is invalid")
}
#if (criteria.at(2) == "03" and criteria.at(11) == "") or (criteria.at(2) == "02" and criteria.at(11) != "") {
  panic("CTBALC13 results cost-center filter does not match the selected route")
}
#let total = rows.last()
#if total.len() != expected.len() or total.at(0) != "total" or total.at(1) != "partial" or total.at(2) != criteria.at(2) or total.at(3) != criteria.at(3) or total.at(4) != criteria.at(4) or total.at(5) != criteria.at(5) or total.at(6) != criteria.at(6) or total.at(8) != criteria.at(8) or total.at(9) != criteria.at(9) or total.at(11) != criteria.at(11) or total.at(15) != "TOTAL" {
  panic("CTBALC13 results total does not match its criteria")
}
#let amount-pattern = regex("^-?[0-9]+[.][0-9]{2}$")
#let date-pattern = regex("^[0-9]{4}-[0-9]{2}-[0-9]{2}$")
#for amount in total.slice(17, 19) {
  if amount.match(amount-pattern) == none { panic("Invalid CTBALC13 results total " + amount) }
}
#let movements = rows.slice(2, rows.len() - 1)
#for row in movements {
  if row.len() != expected.len() or row.at(0) != "movement" or row.at(1) != "partial" or row.at(2) != criteria.at(2) or row.at(3) != criteria.at(3) or row.at(4) != criteria.at(4) or row.at(5) != criteria.at(5) or row.at(6) != criteria.at(6) or row.at(8) != criteria.at(8) or row.at(9) != criteria.at(9) or row.at(11) != criteria.at(11) {
    panic("CTBALC13 results movement does not match its criteria")
  }
  if row.at(14).match(date-pattern) == none { panic("Invalid CTBALC13 results date " + row.at(14)) }
  if criteria.at(3) == "mensual" and row.at(14).slice(0, 7) != criteria.at(4) {
    panic("CTBALC13 monthly result contains another period")
  }
  if criteria.at(3) == "acumulado" and (row.at(14).slice(0, 4) != criteria.at(4).slice(0, 4) or int(row.at(14).slice(5, 7)) > int(criteria.at(4).slice(5, 7))) {
    panic("CTBALC13 accumulated result contains a date outside its cutoff")
  }
  if criteria.at(2) == "03" and row.at(15) != criteria.at(11) {
    panic("CTBALC13 route 03 contains another cost center")
  }
  for amount in row.slice(17, 19) {
    if amount.match(amount-pattern) == none { panic("Invalid CTBALC13 results amount " + amount) }
  }
}
#let company = sys.inputs.at("company", default: "")
#let route-title = if criteria.at(2) == "02" { "Estado de Ganancias y Pérdidas" } else { "Ganancias y Pérdidas por Centro de Costo" }
#let annex-label = if criteria.at(7) == "" { criteria.at(10) } else if criteria.at(10) == "" { criteria.at(8) + "-" + criteria.at(9) } else { criteria.at(8) + "-" + criteria.at(9) + ": " + criteria.at(10) }
#let label(code, name) = if name == "\\N" { "" } else { code + ":" + name }
#let document(row) = if row.at(19) == "" and row.at(20) == "" { "" } else if row.at(19) == "" { row.at(20) } else if row.at(20) == "" { row.at(19) } else { row.at(19) + "-" + row.at(20) }
#let reference-annex(row) = row.at(26) + "-" + row.at(27)
#let cells(row) = (
  [#row.at(12)], [#row.at(13)], [#row.at(14)], [#label(row.at(15), row.at(16))],
  [#row.at(17)], [#row.at(18)], [#document(row)], [#row.at(21)], [#row.at(22)],
  [#label(row.at(23), row.at(24))], [#row.at(25)], [#reference-annex(row)],
)
#set document(title: "Detalle de ganancias y pérdidas · CTBALC13")
#set page(width: 29.7cm, height: 21cm, numbering: "1", margin: (x: 1cm, y: 0.9cm))
#set text(size: 8pt)
#if company != "" { align(center)[#text(size: 11pt, weight: "bold")[#company]] }
#align(center)[#text(size: 14pt, weight: "bold")[#route-title · CTBALC13]]
#align(center)[Periodo: #criteria.at(4) · #criteria.at(3) · Moneda: #criteria.at(5) · Cuenta: #criteria.at(6) · #criteria.at(7)]
#align(center)[Anexo: #annex-label]
#if criteria.at(2) == "03" { align(center)[Centro de costo: #criteria.at(11)] }
#v(4pt)
#text(fill: red)[Paridad parcial: se usa dfeccom2 cuando está disponible; si falta, se usa date y su equivalencia con DFECCOM2 no está verificada. El orden SQL y la presentación heredada no se han comparado con resultados poblados.]
#v(5pt)
#if movements.len() == 0 {
  align(center)[No hay movimientos para los criterios seleccionados.]
} else {
  table(
    columns: (0.7fr, 1fr, 1fr, 1.5fr, 1fr, 1fr, 1.3fr, 1fr, 1fr, 1.4fr, 2fr, 1fr),
    align: (left, left, left, left, right, right, left, left, left, left, left, left),
    stroke: none,
    inset: (x: 2pt, y: 2.5pt),
    table.header(repeat: true,
      [*Subdiario*], [*Comprobante*], [*Fecha comp.*], [*Centro costo*],
      [*Debe*], [*Haber*], [*Documento*], [*Fecha doc.*], [*Vencimiento*],
      [*Área*], [*Glosa*], [*Anexo ref.*],
    ),
    ..movements.map(row => cells(row)).flatten(),
  )
}
#align(right)[*Total* · Debe: #total.at(17) · Haber: #total.at(18)]
