#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/ctpres40.csv") }
#let rows = csv(source)
#if rows.len() < 2 { panic("CTPRES40 CSV needs a header and criteria row") }
#let headings = rows.first()
#let expected = (
  "record_type", "parity", "currency", "budget_currency", "month_limit", "rate_date",
  "cost_center_start", "cost_center_end", "period", "account", "account_name",
  "execution", "budget", "variance_percent", "ytd_execution", "ytd_budget",
  "ytd_variance", "ytd_percent_variance", "center_selection", "selected_centers",
  "account_mode", "rubric_table", "rubric_code", "rubric_name",
)
#if headings.len() != expected.len() or headings.zip(expected).any(((actual, wanted)) => actual != wanted) {
  panic("CSV columns do not match the CTPRES40 workpaper")
}
#let data-rows = rows.slice(1)
#let criteria-rows = data-rows.filter(row => row.at(0) == "criteria")
#if criteria-rows.len() != 1 { panic("CTPRES40 needs one criteria row") }
#let criteria = criteria-rows.first()
#if criteria.len() != headings.len() or criteria.at(1) != "partial" {
  panic("CTPRES40 criteria row is malformed or missing its partial marker")
}
#if criteria.at(2) not in ("MN", "US") or criteria.at(3) not in ("MN", "US") {
  panic("CTPRES40 currency is invalid")
}
#let report-rows = data-rows.filter(row => row.at(0) != "criteria")
#let monthly-types = ("detail_month", "rubric_total_month", "income_total_month", "expense_total_month", "contribution_margin_month")
#let ytd-types = ("detail_ytd", "rubric_total_ytd", "income_total_ytd", "expense_total_ytd", "contribution_margin_ytd")
#let valid-types = ("section", ..monthly-types, ..ytd-types)
#let amount-pattern = regex("^-?[0-9]+[.][0-9]{2}$")
#let percent-pattern = regex("^-?[0-9]+[.][0-9]{2}$")
#for row in report-rows {
  if row.len() != headings.len() or row.at(1) != "partial" or row.at(0) not in valid-types {
    panic("CTPRES40 row is malformed or missing its partial marker")
  }
  if row.at(0) in monthly-types {
    for index in (11, 12) {
      if row.at(index).match(amount-pattern) == none { panic("Invalid CTPRES40 amount " + row.at(index)) }
    }
    if row.at(13).match(percent-pattern) == none { panic("Invalid CTPRES40 percentage " + row.at(13)) }
  }
  if row.at(0) in ytd-types {
    for index in (14, 15, 16) {
      if row.at(index).match(amount-pattern) == none { panic("Invalid CTPRES40 amount " + row.at(index)) }
    }
    if row.at(17).match(percent-pattern) == none { panic("Invalid CTPRES40 percentage " + row.at(17)) }
  }
}
#let monthly-rows = report-rows.filter(row => row.at(0) in monthly-types or (row.at(0) == "section" and row.at(8) != ""))
#let ytd-rows = report-rows.filter(row => row.at(0) in ytd-types)
#let label(row) = if row.at(0) == "detail_month" or row.at(0) == "detail_ytd" {
  row.at(9) + " · " + row.at(10)
} else if row.at(0) == "rubric_total_month" or row.at(0) == "rubric_total_ytd" {
  strong(row.at(10))
} else {
  row.at(10)
}
#let account-label = if criteria.at(20) == "all-cost-center-accounts" {
  "todas las cuentas con centro de costo, clasificadas por prefijo"
} else {
  "cuentas clasificadas por PINGEGR"
}
#let rubric-label = if criteria.at(21) == "" { "sin subtotales" } else { "Tabla " + criteria.at(21) }
#set document(title: "Ejecución presupuestal mensual · CTPRES40")
#set page(paper: "a3", flipped: true, numbering: "1", margin: (x: 1cm, y: 1cm))
#set text(size: 8pt)
#align(center)[#text(size: 15pt, weight: "bold")[Ejecución presupuestal mensual · CTPRES40]]
#let center-label = if criteria.at(18) == "selected" { criteria.at(19) } else { criteria.at(6) + "–" + criteria.at(7) }
#align(center)[Límite: #criteria.at(4) · Moneda: #criteria.at(2) · Centros: #center-label · Día T. Cambio: #criteria.at(5)]
#v(5pt)
#block(fill: rgb("#fff1c2"), inset: 6pt)[
  *Reporte parcial.* Incluye comprobantes finalizados y centros por rango o selección explícita. Usa #account-label y #rubric-label. El libro normalizado selecciona líneas por moneda y no representa los importes simultáneos MN/US del detalle original. La conversión, el filtro anual y la presentación legacy requieren comparación con datos poblados.
]
#v(5pt)
#heading(level: 2)[Ejecución y presupuesto por mes]
#table(
  columns: (0.8fr, 1.8fr, 1fr, 1fr, 0.8fr),
  align: (left, left, right, right, right),
  stroke: none,
  inset: (x: 3pt, y: 3pt),
  table.header(repeat: true, [*Mes*], [*Cuenta / sección*], [*Ejecución*], [*Presupuesto*], [*Variación %*]),
  ..monthly-rows.map(row => (
    row.at(8), label(row),
    if row.at(0) == "section" { "" } else { row.at(11) },
    if row.at(0) == "section" { "" } else { row.at(12) },
    if row.at(0) == "section" { "" } else { row.at(13) },
  )).flatten(),
)
#pagebreak()
#heading(level: 2)[Acumulado de enero a #criteria.at(4)]
#table(
  columns: (1fr, 2fr, 1fr, 1fr, 1fr, 1fr),
  align: (left, left, right, right, right, right),
  stroke: none,
  inset: (x: 3pt, y: 3pt),
  table.header(repeat: true, [*Cuenta*], [*Descripción*], [*Ejecución*], [*Presupuesto*], [*Variación*], [*Variación %*]),
  ..ytd-rows.map(row => (
    row.at(9), label(row), row.at(14), row.at(15), row.at(16), row.at(17),
  )).flatten(),
)
