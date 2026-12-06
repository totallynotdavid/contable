#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/workpaper.csv") }
#let month = sys.inputs.at("month", default: none)
#let currency = sys.inputs.at("currency", default: none)
#if month == none { panic("Select a report month") }
#if currency != "MN" and currency != "US" { panic("Currency must be MN or US") }
#let rows = csv(source)
#if rows.len() < 2 { panic("The CSV needs a header and criteria row") }
#let headings = rows.first()
#let expected = (
  "record_type", "period", "currency", "rubric", "name", "calculation_type",
  "movement_debit", "movement_credit", "balance", "formula", "value", "scope",
)
#if headings.len() != expected.len() or headings.zip(expected).any(((actual, expected)) => actual != expected) {
  panic("CSV columns do not match the CTLIBR1013 report")
}
#let criteria = rows.at(1)
#if criteria.len() != headings.len() or criteria.at(0) != "criteria" or criteria.at(1) != month or criteria.at(2) != currency or criteria.at(11) != "partial" {
  panic("The CTLIBR1013 criteria row is missing")
}
#let amount-pattern = regex("^-?[0-9]+[.][0-9]{2}$")
#let entries = rows.slice(2).map(row => {
  if row.len() != headings.len() { panic("CSV row has the wrong number of columns") }
  if row.at(0) != "detail" or row.at(1) != month or row.at(2) != currency or row.at(11) != "partial" {
    panic("Invalid CTLIBR1013 report row")
  }
  if row.at(3) == "" or row.at(4) == "" { panic("Rubric rows need a code and name") }
  if row.at(5) == "FIL" {
    for amount in row.slice(6, 9) {
      if amount.match(amount-pattern) == none { panic("Invalid CTLIBR1013 amount " + amount) }
    }
  } else if row.at(5) == "FOR" {
    if row.at(9) == "" or row.at(10).match(amount-pattern) == none {
      panic("Formula rows need a formula and calculated value")
    }
  } else {
    panic("Invalid CTLIBR1013 calculation type")
  }
  row
})
#set document(title: "Registro de costos · Formato 10.1")
#set page(paper: "a4", flipped: true, numbering: "1", margin: (x: 1cm, y: 1cm))
#set text(size: 9pt)
#align(center)[#text(size: 15pt, weight: "bold")[Registro de costos · Formato 10.1]]
#align(center)[Estado de costo de ventas anual · Periodo: #month · Moneda: #currency]
#v(8pt)
#if entries.len() == 0 {
  align(center)[No hay rubros configurados para este periodo.]
} else {
  table(
    columns: (0.45fr, 1.8fr, 0.55fr, 0.85fr, 0.85fr, 0.85fr, 1.5fr, 0.85fr),
    align: (left, left, center, right, right, right, left, right),
    stroke: none,
    inset: (x: 3pt, y: 2pt),
    table.header(repeat: true,
      [*Rubro*], [*Descripción*], [*Tipo*], [*Mov. debe*], [*Mov. haber*], [*Saldo*], [*Fórmula*], [*Valor*],
    ),
    ..entries.map(row => (
      row.at(3), row.at(4), row.at(5),
      if row.at(5) == "FIL" { row.at(6) } else { "–" },
      if row.at(5) == "FIL" { row.at(7) } else { "–" },
      if row.at(5) == "FIL" { row.at(8) } else { "–" },
      if row.at(9) == "" { "–" } else { row.at(9) },
      if row.at(10) == "" { "–" } else { row.at(10) },
    )).flatten(),
  )
}
#v(8pt)
#text(size: 8pt)[Trabajo parcial: los rubros FIL suman el neto de los movimientos filtrados por mes, subdiario y cuenta. Los rubros FOR evalúan en orden con céntimos de punto fijo; multiplicación y división redondean a céntimos en cada operación. Las reglas originales de periodo, signo, redondeo y presentación no se han verificado.]
