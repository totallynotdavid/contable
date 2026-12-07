#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/ctarea01.csv") }
#let rows = csv(source)
#if rows.len() < 3 { panic("The CSV needs a header, criteria row, and grand total") }
#let headings = rows.first()
#let expected = ("record_type", "date_start", "date_end", "currency", "area", "area_name", "debit_total", "credit_total", "scope")
#if headings.len() != expected.len() or headings.zip(expected).any(((actual, expected)) => actual != expected) {
  panic("CSV columns do not match CTAREA01")
}
#let criteria = rows.at(1)
#if criteria.len() != headings.len() or criteria.at(0) != "criteria" or criteria.at(8) != "partial" {
  panic("The CTAREA01 criteria row is missing")
}
#let date-pattern = regex("^[0-9]{4}-[0-9]{2}-[0-9]{2}$")
#let amount-pattern = regex("^[0-9]+[.][0-9]{2}$")
#let date-start = criteria.at(1)
#let date-end = criteria.at(2)
#let currency = criteria.at(3)
#if date-start.match(date-pattern) == none or date-end.match(date-pattern) == none or date-start > date-end {
  panic("Invalid CTAREA01 date range")
}
#if currency != "MN" and currency != "US" { panic("Currency must be MN or US") }
#let records = rows.slice(2).map(row => {
  if row.len() != headings.len() { panic("CSV row has the wrong number of columns") }
  if row.at(0) != "area_total" and row.at(0) != "grand_total" {
    panic("Invalid CTAREA01 record type")
  }
  if row.at(1) != date-start or row.at(2) != date-end or row.at(3) != currency or row.at(8) != "partial" {
    panic("CTAREA01 row does not match the criteria")
  }
  if row.at(6).match(amount-pattern) == none or row.at(7).match(amount-pattern) == none {
    panic("Invalid CTAREA01 amount")
  }
  if row.at(0) == "area_total" and (row.at(4) == "" or row.at(5) == "") {
    panic("Area totals need a code and name")
  }
  row
})
#let area-rows = records.filter(row => row.at(0) == "area_total")
#let grand-rows = records.filter(row => row.at(0) == "grand_total")
#if grand-rows.len() != 1 { panic("The CTAREA01 report needs one grand total") }
#let grand-total = grand-rows.first()
#set document(title: "Resumen por áreas · CTAREA01")
#set page(paper: "a4", numbering: "1", margin: (x: 1.5cm, y: 1.5cm))
#set text(size: 9pt)
#align(center)[#text(size: 14pt, weight: "bold")[Resumen por áreas · CTAREA01]]
#align(center)[Fechas: #date-start–#date-end · Moneda: #currency]
#v(8pt)
#if area-rows.len() == 0 {
  align(center)[No hay áreas configuradas.]
} else {
  table(
    columns: (0.65fr, 2fr, 1fr, 1fr),
    align: (left, left, right, right),
    stroke: none,
    inset: (x: 4pt, y: 3pt),
    table.header(repeat: true, [*Área*], [*Nombre*], [*Debe*], [*Haber*]),
    ..area-rows.map(row => (row.at(4), row.at(5), row.at(6), row.at(7))).flatten(),
    table.hline(stroke: 0.6pt),
    [*Total general*], [], [*#grand-total.at(6)*], [*#grand-total.at(7)*],
  )
}
#v(6pt)
#text(size: 7pt)[Trabajo parcial: se muestran movimientos brutos Debe/Haber. La asignación de los rubros de ingresos y egresos, el filtro de estados y la presentación no se han comparado con una salida de CONCAR.]
