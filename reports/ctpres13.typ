#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/ctpres13.csv") }
#let rows = csv(source)
#if rows.len() < 2 { panic("CTPRES13 CSV needs a header and criteria row") }
#let headings = rows.first()
#let expected = (
  "record_type", "parity", "currency", "budget_currency", "month_start", "month_end",
  "rate_date", "break_by_center", "spacing", "cost_center", "cost_center_name",
  "account", "account_name",
)
#if headings.len() < 15 or headings.slice(0, 13).zip(expected).any(((actual, wanted)) => actual != wanted) {
  panic("CSV columns do not match the CTPRES13 workpaper")
}
#let month-headings = headings.slice(13, headings.len() - 1)
#let period-pattern = regex("^[0-9]{4}-(0[1-9]|1[0-2])$")
#if month-headings.len() > 12 or month-headings.any(month => month.match(period-pattern) == none) {
  panic("CTPRES13 needs one to twelve YYYY-MM month columns")
}
#let rows-data = rows.slice(1)
#let criteria-rows = rows-data.filter(row => row.at(0) == "criteria")
#if criteria-rows.len() != 1 { panic("CTPRES13 needs one criteria row") }
#let criteria = criteria-rows.first()
#if criteria.len() != headings.len() or criteria.at(1) != "partial" {
  panic("CTPRES13 criteria row is malformed or missing its partial marker")
}
#if criteria.at(2) not in ("MN", "US") or criteria.at(3) not in ("MN", "US") {
  panic("CTPRES13 currency is invalid")
}
#if criteria.at(7) not in ("S", "N") or criteria.at(8) not in ("1", "2") {
  panic("CTPRES13 break or spacing choice is invalid")
}
#let amount-pattern = regex("^[0-9]+[.][0-9]{2}$")
#let report-rows = rows-data.filter(row => row.at(0) != "criteria")
#let valid-types = ("detail", "center_total", "grand_total")
#for row in report-rows {
  if row.len() != headings.len() or row.at(1) != "partial" or row.at(0) not in valid-types {
    panic("CTPRES13 row is malformed or missing its partial marker")
  }
  for amount in row.slice(13) {
    if amount.match(amount-pattern) == none { panic("Invalid CTPRES13 amount " + amount) }
  }
}
#let month-columns = month-headings.map(_ => 0.62fr)
#let columns = (0.9fr, 0.7fr, 0.8fr, 1.6fr, ..month-columns, 0.8fr)
#let alignments = (left, left, left, left, ..month-headings.map(_ => right), right)
#let headers = (
  [*Tipo*], [*Centro*], [*Cuenta*], [*Descripción*],
  ..month-headings.map(month => [*#month*]), [*Total*],
)
#let cells(row) = {
  let label = if row.at(0) == "detail" { "Presupuesto" }
    else if row.at(0) == "center_total" { "Total centro" }
    else { "Total general" }
  let description = if row.at(0) == "center_total" {
    row.at(10)
  } else if row.at(0) == "detail" and criteria.at(7) == "S" and row.at(10) != "" and row.at(10) != "SIN CENTRO" {
    row.at(12) + " · " + row.at(10)
  } else {
    row.at(12)
  }
  (
    label,
    row.at(9),
    row.at(11),
    description,
    ..row.slice(13, row.len() - 1).map(value => [#value]),
    [#row.last()],
  )
}
#set document(title: "Reporte de presupuesto · CTPRES13")
#set page(paper: "a3", flipped: true, numbering: "1", margin: (x: 0.8cm, y: 0.8cm))
#set text(size: 7pt)
#align(center)[#text(size: 15pt, weight: "bold")[Reporte de Presupuesto · CTPRES13]]
#align(center)[#criteria.at(4)–#criteria.at(5) · Moneda: #criteria.at(2) · Quiebre por centro: #criteria.at(7) · Día T. Cambio: #criteria.at(6)]
#v(5pt)
#block(fill: rgb("#fff1c2"), inset: 6pt)[
  *Reporte parcial.* La conversión usa el tipo de cambio de venta del día indicado y redondea cada importe a centavos. La codificación legacy de `PR_MES2`, la aritmética original y la presentación exacta no están verificadas.
]
#v(5pt)
#if report-rows.filter(row => row.at(0) == "detail").len() == 0 {
  align(center)[No hay presupuestos para los filtros indicados.]
} else {
  table(
    columns: columns,
    align: alignments,
    stroke: none,
    inset: (x: 2pt, y: if criteria.at(8) == "1" { 2pt } else { 5pt }),
    table.header(repeat: true, ..headers),
    ..report-rows.map(row => cells(row)).flatten(),
  )
}
