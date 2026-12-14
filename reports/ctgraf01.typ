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
#let chart-types = (
  "line", "bar", "pie", "bar-3d", "bar-2d", "line-3d", "line-2d",
  "area-3d", "area-2d", "step-3d", "step-2d", "combination-3d",
  "combination-2d", "pie-2d", "xy-2d",
)
#if not chart-types.contains(criteria.at(8)) { panic("Invalid chart type") }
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
#text(size: 7pt, fill: red)[Paridad parcial: los importes usan débitos positivos y créditos negativos. Balance General muestra saldo acumulado; Ganancias y Pérdidas muestra movimientos del periodo. El gráfico circular distribuye cada periodo por valor absoluto y conserva el signo en la leyenda. Barra, línea y circular tienen vistas estáticas; combinación muestra ambas vistas. Área, paso y XY conservan la selección y muestran sus datos en tabla. Las variantes 3D no tienen perspectiva y la simulación interactiva no está implementada. La fórmula, el tratamiento de apertura, los signos y la presentación deben compararse con CONCAR.]
#v(6pt)
#let pie-colors = (
  rgb("#005f73"), rgb("#0a9396"), rgb("#94d2bd"),
  rgb("#ee9b00"), rgb("#ca6702"), rgb("#ae2012"),
)
#let pie-types = ("pie", "pie-2d")
#let bar-types = ("bar", "bar-2d", "bar-3d")
#let line-types = ("line", "line-2d", "line-3d")
#let combination-types = ("combination-2d", "combination-3d")
#let pie-slice(values, index, total) = {
  let start = values.slice(0, index).map(calc.abs).sum(default: 0.0) / total * 360deg
  let end = start + calc.abs(values.at(index)) / total * 360deg
  let steps = calc.max(2, calc.ceil((end - start) / 6deg))
  let arc = range(steps + 1).map(step => {
    let angle = start + (end - start) * step / steps
    (50% + calc.cos(angle) * 45%, 50% + calc.sin(angle) * 45%)
  })
  polygon(fill: pie-colors.at(index), stroke: white, (50%, 50%), ..arc)
}
#if pie-types.contains(criteria.at(8)) {
  let periods = point-rows.map(row => row.at(13)).dedup()
  for period in periods {
    let selected = point-rows.filter(row => row.at(13) == period)
    let values = selected.map(row => calc.abs(float(row.at(17))))
    let total = values.sum(default: 0.0)
    text(size: 11pt, weight: "bold")[#period]
    if total == 0 {
      text[Sin valores en este periodo.]
    } else {
      grid(
        columns: (7cm, 1fr),
        gutter: 8pt,
        box(width: 7cm, height: 7cm)[
          #for (index, value) in values.enumerate() {
            if value > 0 { pie-slice(values, index, total) }
          }
        ],
        table(
          columns: (0.35fr, 1.8fr, 1fr, 0.7fr),
          align: (center, left, right, right),
          stroke: none,
          inset: (x: 3pt, y: 2.5pt),
          table.header([* *], [*Serie*], [*Importe*], [*% absoluto*]),
          ..selected.enumerate().map(((index, row)) => (
            text(fill: pie-colors.at(index))[■],
            row.at(15),
            row.at(17),
            str(calc.round(calc.abs(float(row.at(17))) / total * 100, digits: 1)) + "%",
          )).flatten(),
        ),
      )
    }
    v(8pt)
  }
} else {
  for item in series-rows {
    text(size: 11pt, weight: "bold")[#item.at(14) · #item.at(15)]
    if line-types.contains(criteria.at(8)) or combination-types.contains(criteria.at(8)) {
      text(size: 17pt, weight: "bold")[#item.at(19)]
    }
    let selected = point-rows.filter(row => row.at(14) == item.at(14))
    if bar-types.contains(criteria.at(8)) or combination-types.contains(criteria.at(8)) {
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
}
