#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/ctarea04.csv") }
#let rows = csv(source)
#let expected = ("record_type", "parity", "filter_month_start", "filter_month_end", "filter_currency", "month", "account", "account_name", "debit", "credit", "monthly_net", "running_net")
#if rows.len() < 2 or rows.first().len() != expected.len() or rows.first().zip(expected).any(((actual, expected)) => actual != expected) {
  panic("CSV columns do not match CTAREA04")
}
#let headers = rows.first()
#let criteria = rows.at(1)
#if criteria.len() != headers.len() or criteria.at(0) != "criteria" or criteria.at(1) != "partial" or criteria.at(6) != "104" {
  panic("The CTAREA04 criteria row is missing")
}
#let month-pattern = regex("^[0-9]{4}-[0-9]{2}$")
#let amount-pattern = regex("^-?[0-9]+[.][0-9]{2}$")
#let month-start = criteria.at(2)
#let month-end = criteria.at(3)
#let currency = criteria.at(4)
#if month-start.match(month-pattern) == none or month-end.match(month-pattern) == none or month-start > month-end {
  panic("Invalid CTAREA04 month range")
}
#if currency != "MN" and currency != "US" { panic("Currency must be MN or US") }
#let entries = rows.slice(2).map(row => {
  if row.len() != headers.len() or row.at(0) != "month_total" or row.at(1) != "partial" {
    panic("Invalid CTAREA04 month row")
  }
  if row.at(2) != month-start or row.at(3) != month-end or row.at(4) != currency or row.at(6) != "104" {
    panic("CTAREA04 row does not match the criteria")
  }
  if row.at(5).match(month-pattern) == none or row.at(8).match(amount-pattern) == none or row.at(9).match(amount-pattern) == none or row.at(10).match(amount-pattern) == none or row.at(11).match(amount-pattern) == none {
    panic("Invalid CTAREA04 month total")
  }
  row
})
#if entries.len() == 0 { panic("CTAREA04 needs at least one month total") }
#set document(title: "Evolución del flujo de caja · CTAREA04")
#set page(paper: "a4", flipped: true, margin: (x: 1.5cm, y: 1.5cm))
#set text(size: 9pt)
#align(center)[#text(size: 15pt, weight: "bold")[Evolución del flujo de caja · CTAREA04]]
#align(center)[Meses: #month-start–#month-end · Moneda: #currency · Cuenta: 104 · #criteria.at(7)]
#v(8pt)
#table(
  columns: (1fr, 1.25fr, 1.25fr, 1.25fr, 1.25fr),
  align: (left, right, right, right, right),
  stroke: none,
  inset: (x: 4pt, y: 3pt),
  table.header(repeat: true, [*Mes*], [*Debe*], [*Haber*], [*Neto mensual*], [*Neto acumulado del rango*]),
  ..entries.map(row => (row.at(5), row.at(8), row.at(9), row.at(10), row.at(11))).flatten(),
)
#v(8pt)
#text(size: 7pt)[Trabajo parcial: el informe acumula los movimientos por mes de la cuenta 104. La cuota proyectada, la clasificación de ingresos y egresos ordinarios o extraordinarios y los saldos de caja legacy no están recuperados. El neto acumulado empieza en el primer mes seleccionado.]
