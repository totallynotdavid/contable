#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/ventas-por-cliente.csv") }
#let rows = csv(source)
#if rows.len() < 2 { panic("Sales-by-customer CSV needs a header and criteria row") }
#let headings = rows.first()
#let fixed-headings = (
  "record_type", "parity", "month_start", "month_end", "currency", "grouping",
  "customer_key", "annex_type", "customer_code", "customer_ruc", "customer_name",
)
#if headings.len() < 13 or headings.slice(0, fixed-headings.len()) != fixed-headings or headings.last() != "period_total" {
  panic("CSV columns do not match the sales-by-customer report")
}
#let month-headings = headings.slice(fixed-headings.len(), headings.len() - 1)
#let month-pattern = regex("^[0-9]{4}-(0[1-9]|1[0-2])$")
#if month-headings.len() == 0 or month-headings.any(month => month.match(month-pattern) == none) {
  panic("Sales-by-customer month columns must use YYYY-MM")
}
#let criteria-rows = rows.slice(1).filter(row => row.at(0) == "criteria")
#if criteria-rows.len() != 1 { panic("Sales-by-customer CSV needs one criteria row") }
#let criteria = criteria-rows.first()
#if criteria.len() != headings.len() or criteria.at(1) != "partial" {
  panic("Sales-by-customer criteria row is malformed or missing its partial marker")
}
#let start-month = criteria.at(2)
#let end-month = criteria.at(3)
#let currency = criteria.at(4)
#if start-month.match(month-pattern) == none or end-month.match(month-pattern) == none or start-month > end-month {
  panic("Sales-by-customer month range is invalid")
}
#if currency != "MN" and currency != "US" { panic("Sales-by-customer currency must be MN or US") }
#if month-headings.first() != start-month or month-headings.last() != end-month {
  panic("Monthly columns do not match the selected range")
}
#let expected-month-count = (int(end-month.slice(0, 4)) - int(start-month.slice(0, 4))) * 12 + int(end-month.slice(5, 7)) - int(start-month.slice(5, 7)) + 1
#if month-headings.len() != expected-month-count { panic("Monthly columns must cover every selected month") }
#let pad-year = year => {
  let value = str(year)
  if value.len() == 1 { "000" + value }
  else if value.len() == 2 { "00" + value }
  else if value.len() == 3 { "0" + value }
  else { value }
}
#let next-month = month => {
  let year = int(month.slice(0, 4))
  let number = int(month.slice(5, 7))
  if number == 12 {
    pad-year(year + 1) + "-01"
  } else {
    let next-number = number + 1
    let suffix = if next-number < 10 { "0" + str(next-number) } else { str(next-number) }
    month.slice(0, 4) + "-" + suffix
  }
}
#if month-headings.enumerate().any(((index, month)) => index > 0 and month != next-month(month-headings.at(index - 1))) {
  panic("Monthly columns must be consecutive")
}
#let amount-pattern = regex("^-?[0-9]+[.][0-9]{2}$")
#let body-rows = rows.slice(1)
#if body-rows.any(row => row.at(0) not in ("criteria", "detail")) {
  panic("Sales-by-customer CSV contains an unknown record type")
}
#let detail-rows = body-rows.filter(row => row.at(0) == "detail")
#for row in detail-rows {
  if row.len() != headings.len() or row.at(1) != "partial" {
    panic("Sales-by-customer row is malformed or missing its partial marker")
  }
  if row.at(2) != start-month or row.at(3) != end-month or row.at(4) != currency {
    panic("Sales-by-customer row has a different selection")
  }
  if row.at(5) not in ("annex", "ruc", "name", "document") or row.at(6) == "" {
    panic("Sales-by-customer row has no valid customer key")
  }
  for amount in row.slice(fixed-headings.len()) {
    if amount.match(amount-pattern) == none { panic("Invalid sales-by-customer amount " + amount) }
  }
}
#let render-row = row => row.slice(5)
#let table-columns = (0.65in, 1.1in, 0.55in, 0.85in, 0.8in, 1.8fr, ..month-headings.map(_ => 0.78in), 0.85in)
#let table-align = (left, left, left, left, left, left, ..month-headings.map(_ => right), right)
#set document(title: "Comparativo de Ventas por Cliente")
#set page(paper: "a3", flipped: true, numbering: "1", margin: (x: 0.8cm, y: 0.8cm))
#set text(size: 7pt)
#align(center)[#text(size: 15pt, weight: "bold")[Comparativo de Ventas por Cliente]]
#align(center)[#start-month–#end-month · Moneda #currency]
#v(4pt)
#block(fill: rgb("#fff1c2"), inset: 6pt)[
  *Reporte parcial.* El reporte suma el total mensual guardado en los archivos de Registro de Ventas. Agrupa por tipo y código de anexo; si faltan, usa RUC, nombre o documento en ese orden. No convierte moneda. La clave de agrupación, el cálculo y el formato legado no se han comparado con una salida poblada de CONCAR.
]
#v(4pt)
#if detail-rows.len() == 0 {
  align(center)[No hay comprobantes con importes en la moneda seleccionada.]
}
table(
  columns: table-columns,
  align: table-align,
  stroke: none,
  inset: (x: 2pt, y: 3pt),
  table.header(repeat: true,
    [*Agrupación*], [*Clave*], [*Tipo anexo*], [*Código cliente*], [*RUC*], [*Cliente*],
    ..month-headings.map(month => strong(month)), [*Total del período*],
  ),
  ..detail-rows.map(render-row).flatten(),
)
