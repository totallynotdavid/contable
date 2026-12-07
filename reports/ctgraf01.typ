#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/ctgraf01.csv") }
#let rows = csv(source)
#let expected = (
  "record_type", "parity", "currency", "month_start", "month_end",
  "statement", "selection_mode", "period_mode", "chart_type", "scale",
  "title", "x_title", "y_title", "period", "series_code", "series_name",
  "invert", "value", "bar", "trend",
)
#if rows.len() < 2 { panic("CTGRAF01 CSV needs criteria") }
#let headings = rows.first()
#if headings.len() != expected.len() or headings.zip(expected).any(((actual, expected)) => actual != expected) {
  panic("CSV columns do not match CTGRAF01")
}
#let records = rows.slice(1)
#let criteria-rows = records.filter(row => row.at(0) == "criteria")
#if criteria-rows.len() != 1 { panic("CTGRAF01 needs one criteria row") }
#let criteria = criteria-rows.first()
#if criteria.len() != expected.len() or criteria.at(1) != "partial" { panic("CTGRAF01 criteria row is invalid") }
#if criteria.at(2) != "MN" and criteria.at(2) != "US" { panic("Currency must be MN or US") }
#let month-pattern = regex("^[0-9]{4}-(0[1-9]|1[0-2])$")
#if criteria.at(3).match(month-pattern) == none or criteria.at(4).match(month-pattern) == none or criteria.at(3) > criteria.at(4) { panic("Invalid month range") }
#if not ("balance", "function", "nature").contains(criteria.at(5)) { panic("Invalid statement") }
#if not ("account", "rubric").contains(criteria.at(6)) { panic("Invalid selection mode") }
#if not ("annual", "monthly", "daily").contains(criteria.at(7)) { panic("Invalid period mode") }
#if not ("line", "bar").contains(criteria.at(8)) { panic("Invalid chart type") }
#if not ("none", "thousands").contains(criteria.at(9)) { panic("Invalid scale") }
#let series-rows = records.filter(row => row.at(0) == "series")
#let point-rows = records.filter(row => row.at(0) == "point")
#if series-rows.len() < 1 or series-rows.len() > 6 { panic("CTGRAF01 needs one to six series") }
#if point-rows.len() == 0 { panic("CTGRAF01 needs period values") }
#let amount-pattern = regex("^-?[0-9]+[.][0-9]{2}([0-9]{3})?$")
#for row in records {
  if row.len() != expected.len() or row.at(1) != "partial" {
    panic("CTGRAF01 row is malformed or missing its partial marker")
  }
  if row.at(2) != criteria.at(2) or row.at(3) != criteria.at(3) or row.at(4) != criteria.at(4) or row.at(5) != criteria.at(5) or row.at(6) != criteria.at(6) or row.at(7) != criteria.at(7) or row.at(8) != criteria.at(8) or row.at(9) != criteria.at(9) {
    panic("CTGRAF01 row selection does not match criteria")
  }
  if row.at(0) == "point" and (row.at(13) == "" or row.at(14) == "" or row.at(15) == "" or row.at(17).match(amount-pattern) == none) {
    panic("CTGRAF01 point is incomplete")
  }
  if row.at(0) != "criteria" and row.at(0) != "series" and row.at(0) != "point" {
    panic("Invalid CTGRAF01 record type")
  }
}
#set document(title: if criteria.at(10) == "" { "Análisis gráfico financiero · CTGRAF01" } else { criteria.at(10) })
#set page(paper: "a4", flipped: true, numbering: "1", margin: (x: 1cm, y: 1cm))
#set text(size: 9pt)
#align(center)[#text(size: 15pt, weight: "bold")[#if criteria.at(10) == "" { "Análisis gráfico financiero · CTGRAF01" } else { criteria.at(10) }]]
#align(center)[#criteria.at(2) · #criteria.at(3) a #criteria.at(4) · #criteria.at(5) · #criteria.at(6) · #criteria.at(7) · #criteria.at(8)]
#align(center)[#criteria.at(11) · #criteria.at(12)]
#v(6pt)
#text(size: 7pt, fill: red)[Paridad parcial: los importes usan débitos positivos y créditos negativos. Balance General muestra saldo acumulado; Ganancias y Pérdidas muestra movimientos del periodo. La fórmula, el tratamiento de apertura y los formatos de gráfico deben compararse con CONCAR. No se implementan gráficos circulares, 3D ni simulación interactiva.]
#v(6pt)
#for item in series-rows {
  text(size: 11pt, weight: "bold")[#item.at(14) · #item.at(15)]
  if criteria.at(8) == "line" { text(size: 17pt, weight: "bold")[#item.at(19)] }
  let selected = point-rows.filter(row => row.at(14) == item.at(14))
  if criteria.at(8) == "bar" {
    table(
      columns: (1.1fr, 0.9fr, 4fr),
      align: (left, right, left),
      stroke: none,
      inset: (x: 3pt, y: 2.5pt),
      table.header([#criteria.at(11)], [#criteria.at(12)], [*Importe relativo*]),
      ..selected.map(row => (row.at(13), row.at(17), text(fill: if row.at(17).starts-with("-") { blue } else { red })[#row.at(18)])).flatten(),
    )
  } else {
    table(
      columns: (1.1fr, 0.9fr),
      align: (left, right),
      stroke: none,
      inset: (x: 3pt, y: 2.5pt),
      table.header([#criteria.at(11)], [#criteria.at(12)]),
      ..selected.map(row => (row.at(13), row.at(17))).flatten(),
    )
  }
  v(8pt)
}
