#let source = sys.inputs.at("data", default: none)
#if source == none { panic("Provide --input data=/path/to/automatic-accounts.csv") }
#let rows = csv(source)
#if rows.len() == 0 { panic("The CSV is empty") }
#let headings = rows.first()
#let index(name) = {
  let positions = headings.enumerate().filter(((i, value)) => value == name)
  if positions.len() != 1 { panic("Expected one CSV column named " + name) }
  positions.first().first()
}
#let code = index("code")
#let description = index("name")
#let kind = index("type")
#let accounts = rows.slice(1).map(row => {
  if row.len() != headings.len() { panic("CSV row has the wrong number of columns") }
  row
}).sorted(key: row => row.at(code))
#set document(title: "Cuentas de registro automático")
#set page(numbering: "1")
#set text(size: 9pt)
#align(center)[#text(size: 15pt, weight: "bold")[Cuentas de registro automático]]
#v(8pt)
#if accounts.len() == 0 {
  text("No hay cuentas automáticas en el rango seleccionado.")
} else {
  table(
    columns: (1.1in, 1fr, 0.55in),
    align: (left, left, center),
    stroke: none,
    inset: (x: 4pt, y: 3pt),
    table.header(repeat: true, [*Cuenta*], [*Descripción*], [*Tipo*]),
    ..accounts.map(row => (row.at(code), row.at(description), row.at(kind))).flatten(),
  )
}
#v(6pt)
#block(fill: rgb("#fff1c2"), inset: 6pt)[
  *Paridad parcial.* La selección de cuentas y la presentación todavía no se han comparado con CONCAR.
]
