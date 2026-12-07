#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/cpproa01.csv") }
#let rows = csv(source)
#if rows.len() < 2 { panic("CPPROA01 CSV needs a header and criteria row") }
#let headings = rows.first()
#let expected = (
  "record_type", "parity", "view", "project_start", "project_end", "project_type",
  "project", "project_name", "year", "month", "partida_type", "partida",
  "partida_name", "amount_mn", "amount_us",
)
#if headings.len() != expected.len() or headings.zip(expected).any(((actual, wanted)) => actual != wanted) {
  panic("CSV columns do not match the CPPROA01 workpaper")
}
#let data-rows = rows.slice(1)
#let criteria-rows = data-rows.filter(row => row.at(0) == "criteria")
#if criteria-rows.len() != 1 { panic("CPPROA01 needs one criteria row") }
#let criteria = criteria-rows.first()
#if criteria.len() != headings.len() or criteria.at(1) != "partial" or criteria.at(2) != "project-budget" {
  panic("CPPROA01 criteria row is malformed or missing its partial marker")
}
#let amount-pattern = regex("^[0-9]+[.][0-9]{2}$")
#let report-rows = data-rows.filter(row => row.at(0) != "criteria")
#for row in report-rows {
  if row.len() != headings.len() or row.at(1) != "partial" or row.at(0) not in ("project_total", "monthly_budget") {
    panic("CPPROA01 row is malformed or missing its partial marker")
  }
  for index in (13, 14) {
    if row.at(index).match(amount-pattern) == none {
      panic("Invalid CPPROA01 amount " + row.at(index))
    }
  }
}
#let label(row) = if row.at(0) == "project_total" { "Total proyecto" } else { "Mes" }
#set document(title: "Presupuesto por Proyecto · CPPROA01")
#set page(paper: "a3", flipped: true, numbering: "1", margin: (x: 0.8cm, y: 0.8cm))
#set text(size: 8pt)
#align(center)[#text(size: 15pt, weight: "bold")[Presupuesto por Proyecto · CPPROA01]]
#align(center)[Proyecto: #criteria.at(3)–#criteria.at(4)]
#v(5pt)
#block(fill: rgb("#fff1c2"), inset: 6pt)[
  *Reporte parcial.* Presenta los presupuestos total y mensual por proyecto y partida en MN y US. La distribución visual, orden de impresión y equivalencia con la hoja de cálculo de CONCAR aún no se han comparado con una salida poblada.
]
#v(5pt)
#if report-rows.len() == 0 {
  align(center)[No hay presupuestos para los proyectos seleccionados.]
} else {
  table(
    columns: (0.8fr, 0.6fr, 1.4fr, 0.6fr, 0.8fr, 1.4fr, 1fr, 1fr),
    align: (left, left, left, center, left, left, right, right),
    stroke: none,
    table.header(repeat: true,
      [*Tipo*], [*Proyecto*], [*Descripción*], [*Periodo*],
      [*Partida*], [*Descripción*], [*Presupuesto MN*], [*Presupuesto US*],
    ),
    ..report-rows.map(row => (
      label(row), row.at(6), row.at(7), row.at(8) + "/" + row.at(9),
      row.at(11), row.at(12), row.at(13), row.at(14),
    )).flatten(),
  )
}
