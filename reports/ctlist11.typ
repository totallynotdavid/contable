#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/ctlist11.csv") }
#let month = sys.inputs.at("month", default: none)
#if month == none or month.match(regex("^[0-9]{4}-(0[1-9]|1[0-2])$")) == none {
  panic("Invalid month; expected YYYY-MM")
}
#let currency = sys.inputs.at("currency", default: none)
#if currency != "MN" and currency != "US" { panic("Currency must be MN or US") }
#let rows = csv(source)
#if rows.len() == 0 { panic("The CSV is empty") }
#let headings = rows.first()
#let expected = ("parity", "format_code", "format_name", "date", "subjournal", "voucher", "currency", "account", "account_name", "side", "debit", "credit", "memo")
#if headings != expected { panic("CSV columns do not match the CTLIST11 workpaper") }
#let amount-pattern = regex("^-?[0-9]+[.][0-9]{2}$")
#let date-pattern = regex("^[0-9]{4}-(0[1-9]|1[0-2])-[0-3][0-9]$")
#let entries = rows.slice(1).map(row => {
  if row.len() != headings.len() { panic("CSV row has the wrong number of columns") }
  if row.at(0) != "partial" { panic("CTLIST11 output must be marked partial") }
  if row.at(1) == "" or row.at(2) == "" { panic("Rubric code and name are required") }
  if row.at(3).match(date-pattern) == none or row.at(3).slice(0, 7) != month {
    panic("CSV contains a different month or an invalid date")
  }
  if row.at(4) == "" or row.at(5) == "" { panic("Subjournal and voucher are required") }
  if row.at(6) != currency { panic("CSV contains a different currency") }
  if row.at(7) == "" or row.at(8) == "" { panic("Account code and name are required") }
  if row.at(9) != "D" and row.at(9) != "H" { panic("Invalid debit/credit side") }
  if row.at(10).match(amount-pattern) == none or row.at(11).match(amount-pattern) == none {
    panic("Invalid journal amount")
  }
  row
})
#let cells = entries.map(row => (row.at(1), row.at(2), row.at(3), row.at(4), row.at(5), row.at(7), row.at(8), row.at(9), row.at(10), row.at(11), row.at(12)))
#set document(title: "Movimiento de Ingresos y Gastos")
#set page(paper: "a3", flipped: true, numbering: "1", margin: (x: 0.8cm, y: 1cm))
#set text(size: 8pt)
#align(center)[#text(size: 15pt, weight: "bold")[Movimiento de Ingresos y Gastos]]
#align(center)[CTLIST11 · Mes: #month · Moneda: #currency · Tabla 71]
#v(6pt)
#text(size: 8pt)[Trabajo parcial: la selección, los cálculos y la presentación con CONCAR no se han comparado.]
#v(8pt)
#if entries.len() == 0 {
  align(center)[No hay movimientos asignados a la Tabla 71 para el mes seleccionado.]
} else {
  table(
    columns: (0.55in, 0.9fr, 0.72in, 0.52in, 0.7in, 0.62in, 1.4fr, 0.42in, 0.7in, 0.7in, 1.4fr),
    align: (left, left, left, left, left, left, left, center, right, right, left),
    stroke: none,
    inset: (x: 2pt, y: 3pt),
    table.header(repeat: true, [*Rubro*], [*Descripción rubro*], [*Fecha*], [*Subdiario*], [*Comprobante*], [*Cuenta*], [*Descripción cuenta*], [*D/H*], [*Debe*], [*Haber*], [*Glosa*]),
    ..cells.map(row => row).flatten(),
  )
}
