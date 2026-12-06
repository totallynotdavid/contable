#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/ctlist12.csv") }
#let initial-month = sys.inputs.at("initial-month", default: none)
#let final-month = sys.inputs.at("final-month", default: none)
#let month-pattern = regex("^[0-9]{4}-(0[1-9]|1[0-2])$")
#if initial-month == none or initial-month.match(month-pattern) == none {
  panic("Invalid initial month; expected YYYY-MM")
}
#if final-month == none or final-month.match(month-pattern) == none {
  panic("Invalid final month; expected YYYY-MM")
}
#let first-month = int(initial-month.slice(5))
#let last-month = int(final-month.slice(5))
#if initial-month.slice(0, 4) != final-month.slice(0, 4) or first-month > last-month {
  panic("Initial and final months must be an ordered range in the same year")
}
#let currency = sys.inputs.at("currency", default: none)
#if currency != "MN" and currency != "US" { panic("Currency must be MN or US") }
#let rows = csv(source)
#if rows.len() == 0 { panic("The CSV is empty") }
#let headings = rows.first()
#let expected = ("parity", "format_table", "format_code", "format_name", "month", "currency", "debit", "credit")
#if headings != expected { panic("CSV columns do not match the CTLIST12 workpaper") }
#let amount-pattern = regex("^[0-9]+[.][0-9]{2}$")
#let entries = rows.slice(1).map(row => {
  if row.len() != headings.len() { panic("CSV row has the wrong number of columns") }
  if row.at(0) != "partial" or row.at(1) != "72" { panic("CSV must identify partial Table 72 output") }
  if row.at(2) == "" or row.at(3) == "" { panic("Rubric code and name are required") }
  let month = row.at(4)
  if month.match(month-pattern) == none { panic("CSV contains an invalid month") }
  let month-number = int(month.slice(5))
  if month.slice(0, 4) != initial-month.slice(0, 4)
    or month-number < first-month or month-number > last-month {
    panic("CSV contains a month outside the selected range")
  }
  if row.at(5) != currency { panic("CSV contains a different currency") }
  if row.at(6).match(amount-pattern) == none or row.at(7).match(amount-pattern) == none {
    panic("Invalid debit or credit amount")
  }
  row
})
#let cells = entries.map(row => (row.at(2), row.at(3), row.at(4), row.at(6), row.at(7)))
#set document(title: "Comparativo Anual de Ingresos y Gastos")
#set page(paper: "a4", numbering: "1", margin: (x: 1.1cm, y: 1.2cm))
#set text(size: 9pt)
#align(center)[#text(size: 15pt, weight: "bold")[Comparativo Anual de Ingresos y Gastos]]
#align(center)[CTLIST12 · Desde: #initial-month · Hasta: #final-month · Moneda: #currency · Tabla 72]
#v(6pt)
#text(size: 8pt)[Trabajo parcial: no se han verificado con CONCAR la selección, el cálculo neto ni la presentación comparativa.]
#v(8pt)
#if entries.len() == 0 {
  align(center)[No hay rubros configurados en la Tabla 72.]
} else {
  table(
    columns: (0.75in, 1.8fr, 0.75in, 1fr, 1fr),
    align: (left, left, left, right, right),
    stroke: none,
    inset: (x: 3pt, y: 3pt),
    table.header(repeat: true, [*Rubro*], [*Descripción*], [*Mes*], [*Debe*], [*Haber*]),
    ..cells.map(row => row).flatten(),
  )
}
