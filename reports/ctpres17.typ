#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/ctpres17.csv") }
#let rows = csv(source)
#if rows.len() < 2 { panic("CTPRES17 CSV needs a header and criteria row") }
#let headings = rows.first()
#let expected = (
  "record_type", "parity", "currency", "budget_currency", "month_limit", "rate_date",
  "account_digits", "break_by_center", "budget_basis", "cost_center_start",
  "cost_center_end", "cost_center", "cost_center_name", "account", "account_name",
  "month_budget", "month_executed", "month_variance", "month_percent_variance",
  "accumulated_budget", "accumulated_executed", "accumulated_variance",
  "accumulated_percent_variance", "spacing",
)
#if headings.len() != expected.len() or headings.zip(expected).any(((actual, wanted)) => actual != wanted) {
  panic("CSV columns do not match the CTPRES17 workpaper")
}
#let data-rows = rows.slice(1)
#let criteria-rows = data-rows.filter(row => row.at(0) == "criteria")
#if criteria-rows.len() != 1 { panic("CTPRES17 needs one criteria row") }
#let criteria = criteria-rows.first()
#if criteria.len() != headings.len() or criteria.at(1) != "partial" {
  panic("CTPRES17 criteria row is malformed or missing its partial marker")
}
#if criteria.at(2) not in ("MN", "US") or criteria.at(3) not in ("MN", "US") {
  panic("CTPRES17 currency is invalid")
}
#if criteria.at(6) not in ("2", "3", "8") or criteria.at(7) not in ("S", "N") or criteria.at(23) not in ("1", "2") {
  panic("CTPRES17 account depth, center break, or spacing is invalid")
}
#let amount-pattern = regex("^-?[0-9]+[.][0-9]{2}$")
#let percent-pattern = regex("^-?[0-9]+[.][0-9]{2}$")
#let report-rows = data-rows.filter(row => row.at(0) != "criteria")
#let valid-types = ("detail", "center_total", "grand_total")
#for row in report-rows {
  if row.len() != headings.len() or row.at(1) != "partial" or row.at(0) not in valid-types {
    panic("CTPRES17 row is malformed or missing its partial marker")
  }
  for index in (15, 16, 17, 19, 20, 21) {
    if row.at(index).match(amount-pattern) == none {
      panic("Invalid CTPRES17 amount " + row.at(index))
    }
  }
  for index in (18, 22) {
    if row.at(index) != "" and row.at(index).match(percent-pattern) == none {
      panic("Invalid CTPRES17 percentage " + row.at(index))
    }
  }
}
#let label(row) = {
  if row.at(0) == "detail" { "Detalle" }
  else if row.at(0) == "center_total" { "Total centro" }
  else { "Total general" }
}
#let account-name(row) = {
  if row.at(0) == "detail" { row.at(14) }
  else if row.at(0) == "center_total" { row.at(12) }
  else { "" }
}
#set document(title: "Ejecución presupuestal con cambio de signo · CTPRES17")
#set page(paper: "a3", flipped: true, numbering: "1", margin: (x: 0.8cm, y: 0.8cm))
#set text(size: 7pt)
#align(center)[#text(size: 15pt, weight: "bold")[Ejecución Presupuestal con cambio de signo · CTPRES17]]
#align(center)[Límite: #criteria.at(4) · Moneda: #criteria.at(2) · Cuenta a: #criteria.at(6) dígitos · Base: #criteria.at(8)]
#if criteria.at(7) == "S" {
  align(center)[Centro: #criteria.at(9)–#criteria.at(10) · Día T. Cambio: #criteria.at(5)]
} else {
  align(center)[Día T. Cambio: #criteria.at(5)]
}
#v(5pt)
#block(fill: rgb("#fff1c2"), inset: 6pt)[
  *Reporte parcial.* Calcula la variación como ejecución menos presupuesto y su porcentaje sobre el presupuesto, de modo que el saldo pendiente aparece negativo. La fórmula porcentual, los signos por cuenta, la fecha de ejecución, la selección de comprobantes consolidados y la presentación legacy requieren comparación.
]
#v(5pt)
#if report-rows.len() == 0 {
  align(center)[No hay movimientos para los filtros indicados.]
} else {
  table(
    columns: (0.8fr, 1.1fr, 0.8fr, 1.6fr, 0.8fr, 0.8fr, 0.8fr, 0.7fr, 0.9fr, 0.9fr, 0.9fr, 0.7fr),
    align: (left, left, left, left, right, right, right, right, right, right, right, right),
    stroke: none,
    inset: (x: 2pt, y: if criteria.at(23) == "1" { 2pt } else { 5pt }),
    table.header(repeat: true,
      [*Tipo*], [*Centro*], [*Cuenta*], [*Descripción*],
      [*Ppto. mes*], [*Ejec. mes*], [*Saldo por ejecutar*], [*% variación*],
      [*Ppto. acum.*], [*Ejec. acum.*], [*Saldo por ejecutar*], [*% variación*],
    ),
    ..report-rows.map(row => (
      label(row), row.at(12), row.at(13), account-name(row),
      row.at(15), row.at(16), row.at(17), row.at(18),
      row.at(19), row.at(20), row.at(21), row.at(22),
    )).flatten(),
  )
}
