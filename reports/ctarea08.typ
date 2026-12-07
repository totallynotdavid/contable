#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/ctarea08.csv") }
#let rows = csv(source)
#if rows.len() < 2 { panic("The CSV needs a header and criteria row") }
#let headings = rows.first()
#let expected = ("record_type", "date_start", "date_end", "area_start", "area_end", "currency", "area", "area_name", "account", "account_name", "debit_total", "credit_total", "scope")
#if headings.len() != expected.len() or headings.zip(expected).any(((actual, expected)) => actual != expected) {
  panic("CSV columns do not match CTAREA08")
}
#let criteria = rows.at(1)
#if criteria.len() != headings.len() or criteria.at(0) != "criteria" or criteria.at(12) != "partial" {
  panic("The CTAREA08 criteria row is missing")
}
#let date-pattern = regex("^[0-9]{4}-[0-9]{2}-[0-9]{2}$")
#let amount-pattern = regex("^[0-9]+[.][0-9]{2}$")
#let date-start = criteria.at(1)
#let date-end = criteria.at(2)
#let area-start = criteria.at(3)
#let area-end = criteria.at(4)
#let currency = criteria.at(5)
#if date-start.match(date-pattern) == none or date-end.match(date-pattern) == none or date-start > date-end {
  panic("Invalid CTAREA08 date range")
}
#if area-start == "" or area-end == "" or area-start > area-end { panic("Invalid CTAREA08 area range") }
#if currency != "MN" and currency != "US" { panic("Currency must be MN or US") }
#let entries = rows.slice(2).map(row => {
  if row.len() != headings.len() { panic("CSV row has the wrong number of columns") }
  if row.at(0) != "account_total" and row.at(0) != "area_total" and row.at(0) != "grand_total" {
    panic("Invalid CTAREA08 record type")
  }
  if row.at(1) != date-start or row.at(2) != date-end or row.at(3) != area-start or row.at(4) != area-end or row.at(5) != currency or row.at(12) != "partial" {
    panic("CTAREA08 row does not match the criteria")
  }
  if row.at(10).match(amount-pattern) == none or row.at(11).match(amount-pattern) == none {
    panic("Invalid CTAREA08 amount")
  }
  if row.at(0) == "account_total" and (row.at(6) == "" or row.at(8) == "") {
    panic("Account totals need an area and account code")
  }
  if row.at(0) == "area_total" and row.at(6) == "" { panic("Area totals need an area code") }
  row
})
#let account-rows = entries.filter(row => row.at(0) == "account_total")
#let area-rows = entries.filter(row => row.at(0) == "area_total")
#let grand-rows = entries.filter(row => row.at(0) == "grand_total")
#if grand-rows.len() != 1 { panic("The CTAREA08 report needs one grand total") }
#let grand-total = grand-rows.first()
#set document(title: "Resumen por área-cuenta · CTAREA08")
#set page(paper: "a4", flipped: true, numbering: "1", margin: (x: 1.2cm, y: 1.2cm))
#set text(size: 8pt)
#align(center)[#text(size: 14pt, weight: "bold")[Resumen por área-cuenta · CTAREA08]]
#align(center)[Fechas: #date-start–#date-end · Áreas: #area-start–#area-end · Moneda: #currency]
#v(8pt)
#if account-rows.len() == 0 {
  align(center)[No hay movimientos para los filtros seleccionados.]
} else {
  table(
    columns: (0.7fr, 1.8fr, 0.7fr, 2fr, 1fr, 1fr),
    align: (left, left, left, left, right, right),
    stroke: none,
    inset: (x: 3pt, y: 2pt),
    table.header(repeat: true, [*Área*], [*Nombre área*], [*Cuenta*], [*Nombre cuenta*], [*Debe*], [*Haber*]),
    ..account-rows.map(row => (row.at(6), row.at(7), row.at(8), row.at(9), row.at(10), row.at(11))).flatten(),
  )
}
#v(8pt)
#if area-rows.len() > 0 {
  table(
    columns: (1fr, 2fr, 1fr, 1fr),
    align: (left, left, right, right),
    stroke: none,
    inset: (x: 3pt, y: 2pt),
    table.header([*Total área*], [*Nombre*], [*Debe*], [*Haber*]),
    ..area-rows.map(row => (row.at(6), row.at(7), row.at(10), row.at(11))).flatten(),
  )
}
#v(5pt)
#table(
  columns: (1fr, 2fr, 1fr, 1fr),
  align: (left, left, right, right),
  stroke: none,
  inset: (x: 3pt, y: 2pt),
  [*Total general*], [], [*#grand-total.at(10)*], [*#grand-total.at(11)*],
)
#v(5pt)
#text(size: 7pt)[Trabajo parcial: Debe/Haber se presentan por separado; filtro de estados, signos, agrupación y diseño legacy no se han comparado con una salida de CONCAR.]
