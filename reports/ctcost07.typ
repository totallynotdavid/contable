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
#let rows = csv(source)
#if rows.len() == 0 { panic("The CSV is empty") }
#let headings = rows.first()
#let expected = ("month", "currency", "cost_center", "cost_center_name", "rubric", "rubric_name", "debit", "credit")
#if headings.len() != expected.len() or headings.zip(expected).any(((actual, expected)) => actual != expected) {
  panic("CSV columns do not match the CTCOST07 report")
}
#let amount-pattern = regex("^[0-9]+[.][0-9]{2}$")
#let entries = rows.slice(1).map(row => {
  if row.len() != headings.len() { panic("CSV row has the wrong number of columns") }
  if row.at(0) != month or row.at(1) != currency {
    panic("CSV contains a different month or currency than selected")
  }
  if row.at(2).match(center-pattern) == none { panic("Invalid cost center") }
  if row.at(3) == "" { panic("Cost center name is required") }
  if row.at(4) == "" { panic("Rubric code is required") }
  for amount in row.slice(6) {
    if amount.match(amount-pattern) == none { panic("Invalid cost amount " + amount) }
  }
  row
})
#let display(value) = if value == "" { "–" } else { value }
#set document(title: "Resumen de centro de costo por rubro")
#set page(paper: "a4", flipped: true, numbering: "1", margin: (x: 1cm, y: 1.2cm))
#set text(size: 9pt)
#align(center)[#text(size: 16pt, weight: "bold")[Resumen de centro de costo por rubro]]
#align(center)[CTCOST07 · Mes: #month · Moneda: #currency · Centros: #center-start–#center-end]
#v(8pt)
#if entries.len() == 0 {
  align(center)[No hay movimientos asignados a rubros de costo en el rango seleccionado.]
} else {
  table(
    columns: (0.55in, 1.2fr, 0.55in, 1.4fr, 0.85in, 0.85in),
    align: (left, left, left, left, right, right),
    stroke: none,
    inset: (x: 4pt, y: 3pt),
    table.header(
      repeat: true,
      [*C.Costo*], [*Descripción del centro*], [*Rubro*], [*Descripción del rubro*], [*Debe*], [*Haber*],
    ),
    ..entries.map(row => (
      row.at(2),
      row.at(3),
      row.at(4),
      display(row.at(5)),
      row.at(6),
      row.at(7),
    )).flatten(),
  )
}
#v(6pt)
#text(size: 7pt)[Trabajo parcial: el filtro de gastos, los signos, los subtotales y el orden de líneas según CONCAR no están verificados.]
