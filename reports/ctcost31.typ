#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/workpaper.csv") }
#let month = sys.inputs.at("month", default: none)
#if month == none or month.match(regex("^[0-9]{4}-(0[1-9]|1[0-2])$")) == none {
  panic("Invalid month; expected YYYY-MM")
}
#let currency = sys.inputs.at("currency", default: none)
#if currency != "MN" and currency != "US" { panic("Currency must be MN or US") }
#let center-start = sys.inputs.at("center-start", default: none)
#let center-end = sys.inputs.at("center-end", default: none)
#let center-pattern = regex("^[A-Za-z0-9]{1,6}$")
#if center-start == none or center-start.match(center-pattern) == none {
  panic("Invalid starting cost center")
}
#if center-end == none or center-end.match(center-pattern) == none {
  panic("Invalid ending cost center")
}
#if center-start > center-end { panic("Starting cost center exceeds ending cost center") }
#let paginate = sys.inputs.at("paginate", default: none)
#if paginate != "S" and paginate != "N" { panic("paginate must be S or N") }
#let rows = csv(source)
#if rows.len() == 0 { panic("The CSV is empty") }
#let headings = rows.first()
#let fixed-headings = ("year", "currency", "scope", "cost_center", "cost_center_name", "rubric", "rubric_name")
#if headings.len() < 9 or headings.slice(0, 7) != fixed-headings {
  panic("CSV columns do not match the CTCOST31 report")
}
#if calc.rem(headings.len() - 7, 2) != 0 { panic("CSV must contain debit and credit columns per month") }
#let amount-pattern = regex("^[0-9]+[.][0-9]{2}$")
#let period-pattern = regex("^[0-9]{4}-(0[1-9]|1[0-2])_(debit|credit)$")
#let amount-headings = headings.slice(7)
#if amount-headings.any(value => value.match(period-pattern) == none) {
  panic("Invalid monthly amount column")
}
#let selected-month-count = int(month.slice(5, 7))
#let expected-headings = range(1, selected-month-count + 1).map(number => {
  let suffix = if number < 10 { "0" + str(number) } else { str(number) }
  let period = month.slice(0, 4) + "-" + suffix
  (period + "_debit", period + "_credit")
}).flatten()
#if amount-headings != expected-headings {
  panic("Monthly columns must run January through the selected month")
}
#let entries = rows.slice(1).map(row => {
  if row.len() != headings.len() { panic("CSV row has the wrong number of columns") }
  if row.at(0) != month.slice(0, 4) or row.at(1) != currency {
    panic("CSV contains a different year or currency than selected")
  }
  if row.at(2) != "partial" { panic("CTCOST31 scope must be partial") }
  if row.at(3).match(center-pattern) == none { panic("Invalid cost center") }
  if row.at(3) < center-start or row.at(3) > center-end {
    panic("CSV cost center is outside the selected range")
  }
  if row.at(4) == "" { panic("Cost center name is required") }
  if row.at(5) == "" or row.at(6) == "" { panic("Rubric code and name are required") }
  for amount in row.slice(7) {
    if amount.match(amount-pattern) == none { panic("Invalid monthly cost amount " + amount) }
  }
  row
})
#let center-codes = entries.map(row => row.at(3)).dedup()
#let amount-columns = range(amount-headings.len()).map(_ => 0.48in)
#let table-columns = (0.48in, 0.9fr, 0.48in, 0.9fr, 0.42in, 0.85fr, ..amount-columns)
#let table-align = (left, left, left, left, left, left, ..range(amount-headings.len()).map(_ => right))
#let render-center(center) = {
  let center-entries = entries.filter(row => row.at(3) == center)
  let center-name = center-entries.first().at(4)
  align(left)[*Centro de costo #center · #center-name*]
  table(
    columns: table-columns,
    align: table-align,
    stroke: none,
    inset: (x: 2pt, y: 3pt),
    table.header(repeat: true, ..headings.slice(3).map(value => [*#value*])),
    ..center-entries.map(row => row.slice(3)).flatten(),
  )
}
#set document(title: "Comparativo anual de centro de costo por rubro")
#set page(paper: "a3", flipped: true, numbering: "1", margin: (x: 0.8cm, y: 1cm))
#set text(size: 7.5pt)
#align(center)[#text(size: 15pt, weight: "bold")[Comparativo anual de centro de costo por rubro]]
#align(center)[CTCOST31 · Hasta: #month · Moneda: #currency · Centros: #center-start–#center-end]
#v(6pt)
#if entries.len() == 0 {
  align(center)[No hay movimientos asignados a rubros de costo en el rango seleccionado.]
} else {
  for (index, center) in center-codes.enumerate() {
    if paginate == "S" and index > 0 { pagebreak() }
    render-center(center)
    if paginate == "N" and index + 1 < center-codes.len() { v(6pt) }
  }
}
#v(6pt)
#text(size: 7pt)[Trabajo parcial: la paridad de cálculos y presentación con CONCAR no está verificada.]
