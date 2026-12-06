#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/workpaper.csv") }
#let month = sys.inputs.at("month", default: none)
#if month == none or month.match(regex("^[0-9]{4}-(0[1-9]|1[0-2])$")) == none {
  panic("Invalid month; expected YYYY-MM")
}
#let currency = sys.inputs.at("currency", default: none)
#if currency != "MN" and currency != "US" { panic("Currency must be MN or US") }
#let rows = csv(source)
#if rows.len() == 0 { panic("The CSV is empty") }
#let headings = rows.first()
#let expected = ("month", "currency", "rubric", "rubric_name", "debit", "credit")
#if headings.len() != expected.len() or headings.zip(expected).any(((actual, expected)) => actual != expected) {
  panic("CSV columns do not match the CTCOST33 report")
}
#let amount-pattern = regex("^[0-9]+[.][0-9]{2}$")
#let rubric-pattern = regex("^[A-Za-z0-9]{1,6}$")
#let entries = rows.slice(1).map(row => {
  if row.len() != headings.len() { panic("CSV row has the wrong number of columns") }
  if row.at(0) != month or row.at(1) != currency {
    panic("CSV contains a different month or currency than selected")
  }
  if row.at(2).match(rubric-pattern) == none { panic("Invalid rubric code") }
  for amount in row.slice(4) {
    if amount.match(amount-pattern) == none { panic("Invalid cost amount " + amount) }
  }
  row
})
#let display(value) = if value == "" { "–" } else { value }
#set document(title: "Consolidado por rubro")
#set page(paper: "a4", flipped: true, numbering: "1", margin: (x: 1cm, y: 1.2cm))
#set text(size: 9pt)
#align(center)[#text(size: 16pt, weight: "bold")[Consolidado por rubro]]
#align(center)[CTCOST33 · Acumulado #month.slice(0, 4)-01 a #month · Moneda: #currency · Hoja de trabajo nativa]
#v(8pt)
#if entries.len() == 0 {
  align(center)[No hay movimientos asignados a rubros de costo hasta el mes seleccionado.]
} else {
  table(
    columns: (0.8in, 2fr, 1in, 1in),
    align: (left, left, right, right),
    stroke: none,
    inset: (x: 4pt, y: 3pt),
    table.header(
      repeat: true,
      [*Rubro*], [*Descripción del rubro*], [*Debe*], [*Haber*],
    ),
    ..entries.map(row => (
      row.at(2),
      display(row.at(3)),
      row.at(4),
      row.at(5),
    )).flatten(),
  )
}
#v(6pt)
#text(size: 7pt)[Trabajo parcial: la paridad de cálculos y presentación con CONCAR no está verificada.]
