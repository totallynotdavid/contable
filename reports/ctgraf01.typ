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
#text(size: 7pt, fill: red)[
  Paridad parcial: los importes usan débitos positivos y créditos negativos.
  Balance General muestra saldo acumulado; Ganancias y Pérdidas muestra
  movimientos del periodo. La barra 2D dibuja valores positivos y negativos
  desde cero, con colores separados y una tabla por periodo. El gráfico
  circular distribuye cada periodo por valor absoluto y conserva el signo en
  la leyenda. La línea superpone las series seleccionadas en una cuadrícula
  común, con etiquetas para hasta doce periodos y cinco niveles de importe.
  La combinación 2D agrupa barras y superpone líneas por serie. XY 2D muestra
  puntos por período e importe con su tabla. Las barras 3D usan prismas y las
  líneas, áreas, escalones y combinaciones 3D usan una proyección oblicua
  estática. La simulación interactiva no está implementada. La fórmula, el
  tratamiento de apertura, los signos y la presentación deben compararse con
  CONCAR.
]
#v(6pt)
#let pie-colors = (
  rgb("#005f73"), rgb("#0a9396"), rgb("#94d2bd"),
  rgb("#ee9b00"), rgb("#ca6702"), rgb("#ae2012"),
)
#let pie-types = ("pie", "pie-2d")
#let bar-types = ("bar", "bar-2d")
#let line-types = ("line", "line-2d", "line-3d")
#let combination-types = ("combination-2d", "combination-3d")
#let three-d-types = ("line-3d", "area-3d", "step-3d", "combination-3d")
#let oblique-bars(rows) = {
  let values = rows.map(row => float(row.at(17)))
  let maximum = calc.max(..values.map(value => calc.abs(value)))
  if maximum == 0.0 {
    text[Sin valores en este periodo.]
  } else {
    let pitch = 90% / rows.len()
    let bar-width = pitch * 0.6
    let depth-x = calc.min(0.9%, pitch * 0.18)
    let depth-y = 1.4%
    box(width: 100%, height: 6cm)[
      #line(start: (4%, 50%), end: (97%, 50%), stroke: 0.6pt + gray)
      #for (index, row) in rows.enumerate() {
        let amount = float(row.at(17))
        if amount != 0.0 {
          let left = 5% + index * pitch
          let right = left + bar-width
          let height = calc.abs(amount) / maximum * 40%
          let top = if amount > 0.0 { 50% - height } else { 50% }
          let bottom = if amount > 0.0 { 50% } else { 50% + height }
          let front = if amount > 0.0 { rgb("#b93838") } else { rgb("#24617a") }
          let side = if amount > 0.0 { rgb("#812c2c") } else { rgb("#18465a") }
          let cap = if amount > 0.0 { rgb("#ef7979") } else { rgb("#83bed6") }
          polygon(
            fill: side,
            stroke: white,
            (right, top),
            (right + depth-x, top - depth-y),
            (right + depth-x, bottom - depth-y),
            (right, bottom),
          )
          polygon(
            fill: cap,
            stroke: white,
            (left, top),
            (left + depth-x, top - depth-y),
            (right + depth-x, top - depth-y),
            (right, top),
          )
          polygon(
            fill: front,
            stroke: white,
            (left, top),
            (right, top),
            (right, bottom),
            (left, bottom),
          )
        }
      }
    ]
  }
}
#let bar-chart(rows) = {
  if rows.len() == 0 {
    text[Sin valores en este periodo.]
  } else {
    let values = rows.map(row => float(row.at(17)))
    let maximum = calc.max(..values.map(value => calc.abs(value)))
    if maximum == 0.0 {
      text[Sin valores en este periodo.]
    } else {
      let pitch = 90% / rows.len()
      let bar-width = calc.min(10%, pitch * 0.66)
      align(center)[
        #text(size: 6pt)[
          #text(fill: rgb("#b93838"))[■] Positivo
          #h(8pt)
          #text(fill: rgb("#24617a"))[■] Negativo
        ]
      ]
      v(2pt)
      box(width: 100%, height: 6cm)[
        #line(start: (4%, 50%), end: (97%, 50%), stroke: 0.8pt + gray)
        #for (index, row) in rows.enumerate() {
          let amount = float(row.at(17))
          if amount != 0.0 {
            let center = 5% + index * pitch + pitch / 2
            let left = center - bar-width / 2
            let right = center + bar-width / 2
            let height = calc.abs(amount) / maximum * 40%
            let top = if amount > 0.0 { 50% - height } else { 50% }
            let bottom = if amount > 0.0 { 50% } else { 50% + height }
            polygon(
              fill: if amount > 0.0 { rgb("#b93838") } else { rgb("#24617a") },
              stroke: white,
              (left, top),
              (right, top),
              (right, bottom),
              (left, bottom),
            )
          }
        }
      ]
    }
  }
}
#let chart-points(rows, maximum) = {
  let first-x = if rows.len() == 1 { 50% } else { 5% }
  let x-step = if rows.len() == 1 { 0% } else { 90% / (rows.len() - 1) }
  rows.enumerate().map(((index, row)) => {
    let amount = float(row.at(17))
    (first-x + index * x-step, 50% - amount / maximum * 40%)
  })
}
#let line-points(rows, lower, upper, chart-left, chart-right, chart-top, chart-bottom) = {
  let first-x = if rows.len() == 1 { 50% } else { chart-left }
  let x-step = if rows.len() == 1 { 0% } else { (chart-right - chart-left) / (rows.len() - 1) }
  rows.enumerate().map(((index, row)) => {
    let amount = float(row.at(17))
    (
      first-x + index * x-step,
      chart-bottom - (amount - lower) / (upper - lower) * (chart-bottom - chart-top),
    )
  })
}
#let area-chart(rows) = {
  let values = rows.map(row => float(row.at(17)))
  let maximum = calc.max(..values.map(value => calc.abs(value)))
  if maximum == 0.0 {
    text[Sin valores en este periodo.]
  } else {
    let points = chart-points(rows, maximum)
    let first-x = if rows.len() == 1 { 49% } else { 5% }
    let last-x = if rows.len() == 1 { 51% } else { 95% }
    box(width: 100%, height: 6cm)[
      #polygon(
        fill: rgb("#94d2bd"),
        stroke: rgb("#0a9396"),
        (first-x, 50%),
        ..points,
        (last-x, 50%),
      )
      #line(start: (4%, 50%), end: (97%, 50%), stroke: 0.6pt + gray)
    ]
  }
}
#let step-chart(rows) = {
  let values = rows.map(row => float(row.at(17)))
  let maximum = calc.max(..values.map(value => calc.abs(value)))
  if maximum == 0.0 {
    text[Sin valores en este periodo.]
  } else {
    let points = chart-points(rows, maximum)
    box(width: 100%, height: 6cm)[
      #line(start: (4%, 50%), end: (97%, 50%), stroke: 0.6pt + gray)
      #if points.len() == 1 {
        line(start: (points.first().at(0), 50%), end: points.first(), stroke: 1.2pt + rgb("#005f73"))
      } else {
        for index in range(points.len() - 1) {
          let current = points.at(index)
          let next = points.at(index + 1)
          let corner = (next.at(0), current.at(1))
          line(start: current, end: corner, stroke: 1.2pt + rgb("#005f73"))
          line(start: corner, end: next, stroke: 1.2pt + rgb("#005f73"))
        }
      }
    ]
  }
}
#let xy-chart(rows) = {
  let values = rows.map(row => float(row.at(17)))
  let maximum = calc.max(..values.map(value => calc.abs(value)))
  if maximum == 0.0 {
    text[Sin valores en este periodo.]
  } else {
    let points = chart-points(rows, maximum)
    box(width: 100%, height: 6cm)[
      #line(start: (4%, 50%), end: (97%, 50%), stroke: 0.6pt + gray)
      #for (x, y) in points {
        polygon(
          fill: rgb("#ca6702"),
          stroke: white,
          (x - 0.6%, y - 1.2%),
          (x + 0.6%, y - 1.2%),
          (x + 0.6%, y + 1.2%),
          (x - 0.6%, y + 1.2%),
        )
      }
    ]
  }
}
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
#let line-chart(series, records) = {
  let amounts = records.map(row => float(row.at(17)))
  let lower = calc.min(0.0, ..amounts)
  let upper = calc.max(0.0, ..amounts)
  let periods = records.map(row => row.at(13)).dedup()
  let chart-left = 14%
  let chart-right = 86%
  let chart-top = 8%
  let chart-bottom = 70%
  if lower == upper {
    text[Sin valores en este periodo.]
  } else {
    box(width: 100%, height: 7cm)[
      #for tick-index in range(5) {
        let fraction = tick-index / 4
        let amount = upper - (upper - lower) * fraction
        let y = chart-top + (chart-bottom - chart-top) * fraction
        line(
          start: (chart-left, y),
          end: (chart-right, y),
          stroke: 0.4pt + rgb("#d8d8d8"),
        )
        place(top + left, dx: 0%, dy: y - 3pt)[
          #text(size: 5.5pt)[#str(calc.round(amount, digits: 2))]
        ]
      }
      #let label-step = calc.max(1, calc.ceil((periods.len() - 1) / 11))
      #for period-index in range(periods.len() - 1).filter(index => calc.rem(index, label-step) == 0) {
        let period = periods.at(period-index)
        let x = if periods.len() == 1 {
          50%
        } else {
          chart-left + period-index * (chart-right - chart-left) / (periods.len() - 1)
        }
        line(
          start: (x, chart-top),
          end: (x, chart-bottom),
          stroke: 0.35pt + rgb("#e4e4e4"),
        )
        place(top + center, dx: x, dy: chart-bottom + 3%)[
          #text(size: 5pt)[#period]
        ]
      }
      #let last-index = periods.len() - 1
      #let last-x = if periods.len() == 1 {
        50%
      } else {
        chart-left + last-index * (chart-right - chart-left) / (periods.len() - 1)
      }
      #line(
        start: (last-x, chart-top),
        end: (last-x, chart-bottom),
        stroke: 0.35pt + rgb("#e4e4e4"),
      )
      #place(top + center, dx: last-x, dy: chart-bottom + 3%)[
        #text(size: 5pt)[#periods.at(last-index)]
      ]
      #let zero-y = chart-bottom - (0.0 - lower) / (upper - lower) * (chart-bottom - chart-top)
      #line(start: (chart-left, zero-y), end: (chart-right, zero-y), stroke: 0.8pt + gray)
      #for (series-index, item) in series.enumerate() {
        let selected = records.filter(row => row.at(14) == item.at(14))
        let points = line-points(
          selected,
          lower,
          upper,
          chart-left,
          chart-right,
          chart-top,
          chart-bottom,
        )
        let color = pie-colors.at(series-index)
        if points.len() == 1 {
          let (x, y) = points.first()
          polygon(
            fill: color,
            stroke: white,
            (x - 0.6%, y - 1.2%),
            (x + 0.6%, y - 1.2%),
            (x + 0.6%, y + 1.2%),
            (x - 0.6%, y + 1.2%),
          )
        } else {
          for index in range(points.len() - 1) {
            line(
              start: points.at(index),
              end: points.at(index + 1),
              stroke: 1.5pt + color,
            )
          }
        }
      }
    ]
    align(center)[text(size: 6pt)[#criteria.at(11)]]
  }
}
#let combination-chart(series, records) = {
  let amounts = records.map(row => float(row.at(17)))
  let lower = calc.min(0.0, ..amounts)
  let upper = calc.max(0.0, ..amounts)
  let periods = records.map(row => row.at(13)).dedup()
  let chart-left = 14%
  let chart-right = 86%
  let chart-top = 8%
  let chart-bottom = 70%
  let plot-height = chart-bottom - chart-top
  let x-step = if periods.len() == 1 {
    0%
  } else {
    (chart-right - chart-left) / (periods.len() - 1)
  }
  let bar-width = calc.min(
    5%,
    (chart-right - chart-left) / calc.max(1, periods.len()) / series.len() * 0.65,
  )
  if lower == upper {
    text[Sin valores en este periodo.]
  } else {
    let zero-y = chart-bottom - (0.0 - lower) / (upper - lower) * plot-height
    box(width: 100%, height: 7cm)[
      #for tick-index in range(5) {
        let fraction = tick-index / 4
        let amount = upper - (upper - lower) * fraction
        let y = chart-top + plot-height * fraction
        line(
          start: (chart-left, y),
          end: (chart-right, y),
          stroke: 0.4pt + rgb("#d8d8d8"),
        )
        place(top + left, dx: 0%, dy: y - 3pt)[
          #text(size: 5.5pt)[#str(calc.round(amount, digits: 2))]
        ]
      }
      #let label-step = calc.max(1, calc.ceil((periods.len() - 1) / 11))
      #for period-index in range(periods.len() - 1).filter(index => calc.rem(index, label-step) == 0) {
        let x = if periods.len() == 1 {
          50%
        } else {
          chart-left + period-index * x-step
        }
        line(
          start: (x, chart-top),
          end: (x, chart-bottom),
          stroke: 0.35pt + rgb("#e4e4e4"),
        )
        place(top + center, dx: x, dy: chart-bottom + 3%)[
          #text(size: 5pt)[#periods.at(period-index)]
        ]
      }
      #let last-index = periods.len() - 1
      #let last-x = if periods.len() == 1 {
        50%
      } else {
        chart-left + last-index * x-step
      }
      #line(
        start: (last-x, chart-top),
        end: (last-x, chart-bottom),
        stroke: 0.35pt + rgb("#e4e4e4"),
      )
      #place(top + center, dx: last-x, dy: chart-bottom + 3%)[
        #text(size: 5pt)[#periods.at(last-index)]
      ]
      #line(start: (chart-left, zero-y), end: (chart-right, zero-y), stroke: 0.8pt + gray)
      #for (period-index, period) in periods.enumerate() {
        let center = if periods.len() == 1 {
          50%
        } else {
          chart-left + period-index * x-step
        }
        for (series-index, item) in series.enumerate() {
          let row = records.filter(row => row.at(13) == period and row.at(14) == item.at(14)).first()
          if row != none {
            let amount = float(row.at(17))
            let y = chart-bottom - (amount - lower) / (upper - lower) * plot-height
            let offset = (series-index - (series.len() - 1) / 2) * bar-width * 1.1
            let left = center + offset - bar-width / 2
            let right = center + offset + bar-width / 2
            polygon(
              fill: pie-colors.at(series-index),
              stroke: white,
              (left, zero-y),
              (right, zero-y),
              (right, y),
              (left, y),
            )
          }
        }
      }
      #for (series-index, item) in series.enumerate() {
        let selected = records.filter(row => row.at(14) == item.at(14))
        let points = line-points(
          selected,
          lower,
          upper,
          chart-left,
          chart-right,
          chart-top,
          chart-bottom,
        )
        let color = pie-colors.at(series-index)
        if points.len() == 1 {
          let (x, y) = points.first()
          line(start: (x, zero-y), end: (x, y), stroke: 1.2pt + color)
        } else {
          for index in range(points.len() - 1) {
            line(start: points.at(index), end: points.at(index + 1), stroke: 1.2pt + color)
          }
        }
        for (x, y) in points {
          polygon(
            fill: color,
            stroke: white,
            (x - 0.6%, y - 1.2%),
            (x + 0.6%, y - 1.2%),
            (x + 0.6%, y + 1.2%),
            (x - 0.6%, y + 1.2%),
          )
        }
      }
    ]
    align(center)[text(size: 6pt)[#criteria.at(11)]]
  }
}
#let three-d-chart(series, records, chart-type) = {
  let amounts = records.map(row => float(row.at(17)))
  let lower = calc.min(0.0, ..amounts)
  let upper = calc.max(0.0, ..amounts)
  let periods = records.map(row => row.at(13)).dedup()
  let chart-left = 7%
  let chart-right = 75%
  let chart-top = 12%
  let chart-bottom = 72%
  let depth-x = 14%
  let depth-y = 8%
  let plot-height = chart-bottom - chart-top
  let zero-y = if lower == upper {
    chart-bottom
  } else {
    chart-bottom - (0.0 - lower) / (upper - lower) * plot-height
  }
  let x-step = if periods.len() == 1 {
    0%
  } else {
    (chart-right - chart-left) / (periods.len() - 1)
  }
  let bar-width = calc.min(
    3%,
    (chart-right - chart-left) / calc.max(1, periods.len()) * 0.55,
  )
  if lower == upper {
    text[Sin valores en este periodo.]
  } else {
    box(width: 100%, height: 7cm)[
      #line(
        start: (chart-left, chart-top),
        end: (chart-left, chart-bottom),
        stroke: 0.6pt + gray,
      )
      #line(
        start: (chart-left, chart-bottom),
        end: (chart-right, chart-bottom),
        stroke: 0.6pt + gray,
      )
      #line(
        start: (chart-left, chart-top),
        end: (chart-left + depth-x, chart-top - depth-y),
        stroke: 0.6pt + gray,
      )
      #line(
        start: (chart-left + depth-x, chart-top - depth-y),
        end: (chart-right + depth-x, chart-top - depth-y),
        stroke: 0.6pt + gray,
      )
      #line(
        start: (chart-right, chart-bottom),
        end: (chart-right + depth-x, chart-bottom - depth-y),
        stroke: 0.6pt + gray,
      )
      #for tick-index in range(5) {
        let fraction = tick-index / 4
        let amount = upper - (upper - lower) * fraction
        let y = chart-top + plot-height * fraction
        line(
          start: (chart-left, y),
          end: (chart-right, y),
          stroke: 0.35pt + rgb("#d8d8d8"),
        )
        line(
          start: (chart-left + depth-x, y - depth-y),
          end: (chart-right + depth-x, y - depth-y),
          stroke: 0.35pt + rgb("#e4e4e4"),
        )
        line(
          start: (chart-right, y),
          end: (chart-right + depth-x, y - depth-y),
          stroke: 0.35pt + rgb("#e4e4e4"),
        )
        place(top + left, dx: 0%, dy: y - 3pt)[
          #text(size: 5.5pt)[#str(calc.round(amount, digits: 2))]
        ]
      }
      #let label-step = calc.max(1, calc.ceil((periods.len() - 1) / 11))
      #for period-index in range(periods.len() - 1).filter(index => calc.rem(index, label-step) == 0) {
        let x = if periods.len() == 1 {
          (chart-left + chart-right) / 2
        } else {
          chart-left + period-index * x-step
        }
        line(
          start: (x, chart-top),
          end: (x + depth-x, chart-top - depth-y),
          stroke: 0.35pt + rgb("#e4e4e4"),
        )
        place(top + center, dx: x, dy: chart-bottom + 3%)[
          #text(size: 5pt)[#periods.at(period-index)]
        ]
      }
      #let last-index = periods.len() - 1
      #let last-x = if periods.len() == 1 {
        (chart-left + chart-right) / 2
      } else {
        chart-left + last-index * x-step
      }
      #line(
        start: (last-x, chart-top),
        end: (last-x + depth-x, chart-top - depth-y),
        stroke: 0.35pt + rgb("#e4e4e4"),
      )
      #place(top + center, dx: last-x, dy: chart-bottom + 3%)[
        #text(size: 5pt)[#periods.at(last-index)]
      ]
      #line(start: (chart-left, zero-y), end: (chart-right, zero-y), stroke: 0.8pt + gray)
      #for reverse-index in range(series.len()) {
        let series-index = series.len() - reverse-index - 1
        let item = series.at(series-index)
        let depth = if series.len() == 1 { 0.0 } else { series-index / (series.len() - 1) }
        let offset-x = depth-x * depth
        let offset-y = depth-y * depth
        let selected = records.filter(row => row.at(14) == item.at(14))
        let points = selected.enumerate().map(((index, row)) => {
          let amount = float(row.at(17))
          let x = if periods.len() == 1 {
            (chart-left + chart-right) / 2
          } else {
            chart-left + index * x-step
          }
          let y = chart-bottom - (amount - lower) / (upper - lower) * plot-height
          (x + offset-x, y - offset-y)
        })
        let color = pie-colors.at(series-index)
        let baseline = zero-y - offset-y
        if chart-type == "area-3d" {
          let first = points.first()
          let last = points.last()
          polygon(fill: color, stroke: color, (first.at(0), baseline), ..points, (last.at(0), baseline))
        }
        if chart-type == "combination-3d" {
          for (index, row) in selected.enumerate() {
            let amount = float(row.at(17))
            let center-x = if periods.len() == 1 {
              (chart-left + chart-right) / 2
            } else {
              chart-left + index * x-step
            }
            let x = center-x + offset-x
            let y = chart-bottom - (amount - lower) / (upper - lower) * plot-height - offset-y
            let left = x - bar-width / 2
            let right = x + bar-width / 2
            let top = if amount > 0.0 { y } else { baseline }
            let bottom = if amount > 0.0 { baseline } else { y }
            let face = if amount > 0.0 { rgb("#b93838") } else { rgb("#24617a") }
            polygon(
              fill: face,
              stroke: white,
              (left, top),
              (right, top),
              (right, bottom),
              (left, bottom),
            )
            polygon(
              fill: if amount > 0.0 { rgb("#812c2c") } else { rgb("#18465a") },
              stroke: white,
              (right, top),
              (right + 0.7%, top - 0.7%),
              (right + 0.7%, bottom - 0.7%),
              (right, bottom),
            )
            polygon(
              fill: if amount > 0.0 { rgb("#ef7979") } else { rgb("#83bed6") },
              stroke: white,
              (left, top),
              (left + 0.7%, top - 0.7%),
              (right + 0.7%, top - 0.7%),
              (right, top),
            )
          }
        }
        if chart-type == "step-3d" {
          if points.len() == 1 {
            line(start: (points.first().at(0), baseline), end: points.first(), stroke: 1.2pt + color)
          } else {
            for index in range(points.len() - 1) {
              let current = points.at(index)
              let next = points.at(index + 1)
              let corner = (next.at(0), current.at(1))
              line(start: current, end: corner, stroke: 1.2pt + color)
              line(start: corner, end: next, stroke: 1.2pt + color)
            }
          }
        } else {
          if chart-type == "area-3d" {
            for index in range(points.len() - 1) {
              line(start: points.at(index), end: points.at(index + 1), stroke: 1.0pt + color)
            }
          } else if points.len() == 1 {
            let point = points.first()
            polygon(
              fill: color,
              stroke: white,
              (point.at(0) - 0.6%, point.at(1) - 1.2%),
              (point.at(0) + 0.6%, point.at(1) - 1.2%),
              (point.at(0) + 0.6%, point.at(1) + 1.2%),
              (point.at(0) - 0.6%, point.at(1) + 1.2%),
            )
          } else {
            for index in range(points.len() - 1) {
              line(start: points.at(index), end: points.at(index + 1), stroke: 1.5pt + color)
            }
          }
        }
      }
    ]
  }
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
} else if three-d-types.contains(criteria.at(8)) {
  three-d-chart(series-rows, point-rows, criteria.at(8))
  table(
    columns: (0.35fr, 1.65fr),
    align: (center, left),
    stroke: none,
    inset: (x: 3pt, y: 2.5pt),
    ..series-rows.enumerate().map(((index, row)) => (
      text(fill: pie-colors.at(index))[■],
      row.at(15),
    )).flatten(),
  )
  for item in series-rows {
    text(size: 10pt, weight: "bold")[#item.at(14) · #item.at(15)]
    let selected = point-rows.filter(row => row.at(14) == item.at(14))
    table(
      columns: (1.1fr, 0.9fr),
      align: (left, right),
      stroke: none,
      inset: (x: 3pt, y: 2.5pt),
      table.header([#criteria.at(11)], [#criteria.at(12)]),
      ..selected.map(row => (row.at(13), row.at(17))).flatten(),
    )
    v(6pt)
  }
} else if criteria.at(8) == "combination-2d" {
  combination-chart(series-rows, point-rows)
  table(
    columns: (0.35fr, 1.65fr),
    align: (center, left),
    stroke: none,
    inset: (x: 3pt, y: 2.5pt),
    ..series-rows.enumerate().map(((index, row)) => (
      text(fill: pie-colors.at(index))[■],
      row.at(15),
    )).flatten(),
  )
  for item in series-rows {
    text(size: 10pt, weight: "bold")[#item.at(14) · #item.at(15)]
    text(size: 17pt, weight: "bold")[#item.at(19)]
    let selected = point-rows.filter(row => row.at(14) == item.at(14))
    table(
      columns: (1.1fr, 0.9fr, 4fr),
      align: (left, right, left),
      stroke: none,
      inset: (x: 3pt, y: 2.5pt),
      table.header([#criteria.at(11)], [#criteria.at(12)], [*Importe relativo*]),
      ..selected.map(row => (row.at(13), row.at(17), text(fill: if row.at(17).starts-with("-") { blue } else { red })[#row.at(18)])).flatten(),
    )
    v(6pt)
  }
} else if line-types.contains(criteria.at(8)) {
  line-chart(series-rows, point-rows)
  table(
    columns: (0.35fr, 1.65fr),
    align: (center, left),
    stroke: none,
    inset: (x: 3pt, y: 2.5pt),
    ..series-rows.enumerate().map(((index, row)) => (
      text(fill: pie-colors.at(index))[■],
      row.at(15),
    )).flatten(),
  )
  for item in series-rows {
    text(size: 10pt, weight: "bold")[#item.at(14) · #item.at(15)]
    let selected = point-rows.filter(row => row.at(14) == item.at(14))
    table(
      columns: (1.1fr, 0.9fr),
      align: (left, right),
      stroke: none,
      inset: (x: 3pt, y: 2.5pt),
      table.header([#criteria.at(11)], [#criteria.at(12)]),
      ..selected.map(row => (row.at(13), row.at(17))).flatten(),
    )
    v(6pt)
  }
} else {
  for item in series-rows {
    text(size: 11pt, weight: "bold")[#item.at(14) · #item.at(15)]
    if line-types.contains(criteria.at(8)) or combination-types.contains(criteria.at(8)) {
      text(size: 17pt, weight: "bold")[#item.at(19)]
    }
    let selected = point-rows.filter(row => row.at(14) == item.at(14))
    if criteria.at(8) == "bar-3d" {
      oblique-bars(selected)
      table(
        columns: (1.1fr, 0.9fr),
        align: (left, right),
        stroke: none,
        inset: (x: 3pt, y: 2.5pt),
        table.header([#criteria.at(11)], [#criteria.at(12)]),
        ..selected.map(row => (row.at(13), row.at(17))).flatten(),
      )
    } else if criteria.at(8) == "bar-2d" or criteria.at(8) == "bar" {
      bar-chart(selected)
      table(
        columns: (1.1fr, 0.9fr),
        align: (left, right),
        stroke: none,
        inset: (x: 3pt, y: 2.5pt),
        table.header([#criteria.at(11)], [#criteria.at(12)]),
        ..selected.map(row => (row.at(13), row.at(17))).flatten(),
      )
    } else if criteria.at(8) == "area-2d" or criteria.at(8) == "step-2d" {
      if criteria.at(8) == "area-2d" {
        area-chart(selected)
      } else {
        step-chart(selected)
      }
      table(
        columns: (1.1fr, 0.9fr),
        align: (left, right),
        stroke: none,
        inset: (x: 3pt, y: 2.5pt),
        table.header([#criteria.at(11)], [#criteria.at(12)]),
        ..selected.map(row => (row.at(13), row.at(17))).flatten(),
      )
    } else if criteria.at(8) == "xy-2d" {
      xy-chart(selected)
      table(
        columns: (1.1fr, 0.9fr),
        align: (left, right),
        stroke: none,
        inset: (x: 3pt, y: 2.5pt),
        table.header([#criteria.at(11)], [#criteria.at(12)]),
        ..selected.map(row => (row.at(13), row.at(17))).flatten(),
      )
    } else if bar-types.contains(criteria.at(8)) or combination-types.contains(criteria.at(8)) {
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
