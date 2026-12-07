#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/ctpres16.csv") }
#let rows = csv(source)
#if rows.len() < 2 { panic("CTPRES16 CSV needs a header and criteria row") }
#let headings = rows.first()
#let expected = (
  "record_type", "parity", "currency", "budget_currency", "month_limit", "rate_date",
  "budget_basis", "report_mode", "summary_digits", "detail_digits", "break_digits",
  "positive_balances", "account_start", "account_end", "title1", "title2", "account",
  "account_name", "budget_to_date", "execution_prior", "execution_month",
  "execution_to_date", "budget_balance", "execution_percent_budget",
)
#if headings.len() != expected.len() or headings.zip(expected).any(((actual, wanted)) => actual != wanted) {
  panic("CSV columns do not match the CTPRES16 workpaper")
}
#let data-rows = rows.slice(1)
#let criteria-rows = data-rows.filter(row => row.at(0) == "criteria")
#if criteria-rows.len() != 1 { panic("CTPRES16 needs one criteria row") }
#let criteria = criteria-rows.first()
#if criteria.len() != headings.len() or criteria.at(1) != "partial" {
  panic("CTPRES16 criteria row is malformed or missing its partial marker")
}
#if criteria.at(2) not in ("MN", "US") or criteria.at(3) not in ("MN", "US") {
  panic("CTPRES16 currency is invalid")
}
#if criteria.at(6) not in ("income", "cost-center") or criteria.at(7) not in ("summary", "summary-detail", "detail") or criteria.at(11) not in ("S", "N") {
  panic("CTPRES16 budget basis, report mode, or positive-balance selection is invalid")
}
#let amount-pattern = regex("^-?[0-9]+[.][0-9]{2}$")
#let report-rows = data-rows.filter(row => row.at(0) != "criteria")
#let valid-types = ("summary", "detail", "account_detail", "break_total", "grand_total")
#for row in report-rows {
  if row.len() != headings.len() or row.at(1) != "partial" or row.at(0) not in valid-types {
    panic("CTPRES16 row is malformed or missing its partial marker")
  }
  for index in (18, 19, 20, 21, 22) {
    if row.at(index).match(amount-pattern) == none {
      panic("Invalid CTPRES16 amount " + row.at(index))
    }
  }
  if row.at(23) != "" and row.at(23).match(amount-pattern) == none {
    panic("Invalid CTPRES16 execution percentage " + row.at(23))
  }
}
#let label(row) = {
  if row.at(0) == "summary" { "Resumen" }
  else if row.at(0) == "detail" { "Detalle" }
  else if row.at(0) == "account_detail" { "Cuenta" }
  else if row.at(0) == "break_total" { "Total quiebre" }
  else { "Total general" }
}
#let title = if criteria.at(14) != "" { criteria.at(14) } else { "Ejecución Presupuestal Analítica" }
#set document(title: title + " · CTPRES16")
#set page(paper: "a3", flipped: true, numbering: "1", margin: (x: 0.8cm, y: 0.8cm))
#set text(size: 8pt)
#align(center)[#text(size: 15pt, weight: "bold")[#title · CTPRES16]]
#if criteria.at(15) != "" { align(center)[#criteria.at(15)] }
#align(center)[Límite: #criteria.at(4) · Moneda: #criteria.at(2) · Base: #criteria.at(6) · Vista: #criteria.at(7)]
#align(center)[Cuenta: #criteria.at(12)–#criteria.at(13) · T. Cambio: #criteria.at(5)]
#v(5pt)
#block(fill: rgb("#fff1c2"), inset: 6pt)[
  *Reporte parcial.* Presenta presupuesto acumulado, ejecución anterior, ejecución del mes y ejecución acumulada. El saldo se calcula como presupuesto menos ejecución; el porcentaje como ejecución sobre presupuesto. La selección de comprobantes, los signos por cuenta, el tratamiento de saldos positivos, la conversión y la presentación exacta requieren comparación con CONCAR.
]
#v(5pt)
#if report-rows.len() == 0 {
  align(center)[No hay movimientos para los filtros indicados.]
} else {
  table(
    columns: (0.9fr, 0.8fr, 2fr, 1fr, 1fr, 1fr, 1fr, 1.1fr, 0.8fr),
    align: (left, left, left, right, right, right, right, right, right),
    stroke: none,
    table.header(repeat: true,
      [*Tipo*], [*Código*], [*Cuenta*], [*Presupuestado*], [*Anterior*],
      [*Actual*], [*Total*], [*Saldo a la fecha*], [*% ppto.*],
    ),
    ..report-rows.map(row => (
      label(row), row.at(16), row.at(17), row.at(18), row.at(19), row.at(20),
      row.at(21), row.at(22), row.at(23),
    )).flatten(),
  )
}
