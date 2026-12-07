#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/ctproa05.csv") }
#let rows = csv(source)
#if rows.len() < 2 { panic("CTPROA05 CSV needs a header and criteria row") }
#let headings = rows.first()
#let expected = (
  "record_type", "parity", "project_type", "project", "project_name", "year_month",
  "cost_center_start", "cost_center_end", "currency", "partida_type", "partida",
  "partida_name", "annual_budget", "budget_month", "budget_to_date",
  "execution_month", "execution_to_date", "balance_to_date",
)
#if headings.len() != expected.len() or headings.zip(expected).any(((actual, wanted)) => actual != wanted) {
  panic("CSV columns do not match the CTPROA05 workpaper")
}
#let data-rows = rows.slice(1)
#let criteria-rows = data-rows.filter(row => row.at(0) == "criteria")
#if criteria-rows.len() != 1 { panic("CTPROA05 needs one criteria row") }
#let criteria = criteria-rows.first()
#if criteria.len() != headings.len() or criteria.at(1) != "partial" {
  panic("CTPROA05 criteria row is malformed or missing its partial marker")
}
#let report-rows = data-rows.filter(row => row.at(0) != "criteria")
#let amount-pattern = regex("^-?[0-9]+[.][0-9]{2}$")
#for row in report-rows {
  if row.len() != headings.len() or row.at(1) != "partial" or row.at(0) not in ("partida", "project_total") {
    panic("CTPROA05 row is malformed or missing its partial marker")
  }
  for index in (12, 13, 14, 15, 16, 17) {
    if row.at(index).match(amount-pattern) == none {
      panic("Invalid CTPROA05 amount " + row.at(index))
    }
  }
}
#let label(row) = if row.at(0) == "project_total" { "TOTAL PROYECTO" } else { row.at(10) }
#set document(title: "Ejecución Presupuestal por Proyecto · CTPROA05")
#set page(paper: "a3", flipped: true, numbering: "1", margin: (x: 0.8cm, y: 0.8cm))
#set text(size: 8pt)
#align(center)[#text(size: 15pt, weight: "bold")[Ejecución Presupuestal por Proyecto · CTPROA05]]
#align(center)[#criteria.at(4) · Proyecto #criteria.at(3) · #criteria.at(5) · #criteria.at(8)]
#align(center)[Centros de costo: #criteria.at(6)–#criteria.at(7)]
#v(5pt)
#block(fill: rgb("#fff1c2"), inset: 6pt)[
  *Reporte parcial.* La ejecución usa importes finalizados en la moneda seleccionada y saldo con signo Debe menos Haber. La fórmula, los acumulados por centro y la presentación original de CONCAR aún no se han comparado con una salida poblada.
]
#v(5pt)
#if report-rows.len() == 0 {
  align(center)[No hay partidas presupuestadas ni movimientos para los filtros seleccionados.]
} else {
  table(
    columns: (1.2fr, 1.6fr, 1fr, 0.9fr, 1fr, 1fr, 1fr, 1fr),
    align: (left, left, right, right, right, right, right, right),
    stroke: none,
    table.header(repeat: true,
      [*Partida*], [*Descripción*], [*Presupuesto total*], [*Presupuesto mes*],
      [*Presupuesto acum.*], [*Ejecución mes*], [*Ejecución acum.*], [*Saldo acum.*],
    ),
    ..report-rows.map(row => (
      label(row), row.at(11), row.at(12), row.at(13), row.at(14),
      row.at(15), row.at(16), row.at(17),
    )).flatten(),
  )
}
