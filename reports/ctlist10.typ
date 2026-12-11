#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/ctlist10.csv") }
#let month = sys.inputs.at("month", default: none)
#if month == none or month.match(regex("^[0-9]{4}-(0[1-9]|1[0-2])$")) == none {
  panic("Invalid month; expected YYYY-MM")
}
#let currency = sys.inputs.at("currency", default: none)
#if currency != "MN" and currency != "US" { panic("Currency must be MN or US") }
#let rows = csv(source)
#if rows.len() == 0 { panic("The CSV is empty") }
#let headings = rows.first()
#let expected = ("parity", "format_table", "format_code", "format_name", "month", "currency", "month_debit", "month_credit", "year_to_date_debit", "year_to_date_credit")
#if headings != expected { panic("CSV columns do not match the CTLIST10 workpaper") }
#let amount-pattern = regex("^[0-9]+[.][0-9]{2}$")
#let entries = rows.slice(1).map(row => {
  if row.len() != headings.len() { panic("CSV row has the wrong number of columns") }
  if row.at(0) != "partial" or row.at(1) != "71" { panic("CSV must identify partial Table 71 output") }
  if row.at(2) == "" or row.at(3) == "" { panic("Rubric code and name are required") }
  if row.at(4) != month or row.at(5) != currency { panic("CSV does not match selected month and currency") }
  for amount in (row.at(6), row.at(7), row.at(8), row.at(9)) {
    if amount.match(amount-pattern) == none { panic("Invalid income and expense amount") }
  }
  row
})
#let cells = entries.map(row => (row.at(2), row.at(3), row.at(6), row.at(7), row.at(8), row.at(9)))
#set document(title: "Resumen de Ingresos y Gastos")
#set page(paper: "a4", numbering: "1", margin: (x: 1.2cm, y: 1.3cm))
#set text(size: 9pt)
#align(center)[#text(size: 15pt, weight: "bold")[Resumen de Ingresos y Gastos]]
#align(center)[CTLIST10 · Mes: #month · Moneda: #currency · Tabla 71]
#v(6pt)
#text(size: 8pt)[Trabajo parcial: la paridad de cálculos y presentación con CONCAR no está verificada.]
#v(8pt)
#if entries.len() == 0 {
  align(center)[No hay movimientos asignados a la Tabla 71 para el mes seleccionado.]
} else {
  table(
    columns: (0.65in, 1.25fr, 0.9fr, 0.9fr, 0.9fr, 0.9fr),
    align: (left, left, right, right, right, right),
    stroke: none,
    inset: (x: 3pt, y: 3pt),
    table.header(repeat: true, [*Rubro*], [*Descripción*], [*Mes Debe*], [*Mes Haber*], [*Acum. Debe*], [*Acum. Haber*]),
    ..cells.map(row => row).flatten(),
  )
}
