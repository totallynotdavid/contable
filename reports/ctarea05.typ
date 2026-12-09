#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/workpaper.csv") }
#let rows = csv(source)
#let expected = (
  "record_type", "year", "month_limit", "currency", "area", "area_name",
  "income_total", "expense_total", "net_total", "scope",
)
#if rows.len() < 3 { panic("The CSV needs a header, criteria row, and grand total") }
#let headings = rows.first()
#if headings.len() != expected.len() or headings.zip(expected).any(((actual, expected)) => actual != expected) {
  panic("CSV columns do not match CTAREA05")
}
#let criteria = rows.at(1)
#if criteria.len() != headings.len() or criteria.at(0) != "criteria" or criteria.at(9) != "partial" {
  panic("The CTAREA05 criteria row is missing")
}
#let year = criteria.at(1)
#let month = criteria.at(2)
#let currency = criteria.at(3)
#if year.match(regex("^[0-9]{4}$")) == none { panic("Invalid year") }
#if month.match(regex("^(0[1-9]|1[0-2])$")) == none { panic("Invalid month limit") }
#if currency != "MN" and currency != "US" { panic("Invalid currency") }
#let amount-pattern = regex("^[0-9]+[.][0-9]{2}$")
#let records = rows.slice(2).map(row => {
  if row.len() != headings.len() { panic("CSV row has the wrong number of columns") }
  if row.at(0) != "area_total" and row.at(0) != "grand_total" {
    panic("Invalid CTAREA05 record type")
  }
  if row.at(1) != year or row.at(2) != month or row.at(3) != currency or row.at(9) != "partial" {
    panic("CTAREA05 row does not match the criteria")
  }
  if (
    row.at(6).match(amount-pattern) == none or
    row.at(7).match(amount-pattern) == none or
    row.at(8).match(regex("^-?[0-9]+[.][0-9]{2}$")) == none
  ) {
    panic("Invalid annual area amount")
  }
  if row.at(0) == "area_total" and (row.at(4) == "" or row.at(5) == "") {
    panic("Area totals need a code and name")
  }
  row
})
#let area-rows = records.filter(row => row.at(0) == "area_total")
#let grand-rows = records.filter(row => row.at(0) == "grand_total")
#if grand-rows.len() != 1 { panic("The CTAREA05 report needs one grand total") }
#let grand-total = grand-rows.first()
#set document(title: "Acumulado anual por área · CTAREA05")
#set page(paper: "a4", numbering: "1", margin: (x: 1.5cm, y: 1.5cm))
#set text(size: 9pt)
#align(center)[#text(size: 14pt, weight: "bold")[Acumulado anual por área · CTAREA05]]
#align(center)[Ejercicio: #year · Mes límite: #month · Moneda: #currency]
#v(8pt)
#if area-rows.len() == 0 {
  align(center)[No hay áreas configuradas.]
} else {
  table(
    columns: (0.6fr, 1.8fr, 1fr, 1fr, 1fr),
    align: (left, left, right, right, right),
    stroke: none,
    inset: (x: 4pt, y: 3pt),
    table.header(repeat: true, [*Área*], [*Descripción*], [*Ingresos*], [*Egresos*], [*Neto*]),
    ..area-rows.map(row => (row.at(4), row.at(5), row.at(6), row.at(7), row.at(8))).flatten(),
    table.hline(stroke: 0.6pt),
    table.cell(colspan: 2)[*Total general*], [*#grand-total.at(6)*],
    [*#grand-total.at(7)*], [*#grand-total.at(8)*],
  )
}
#v(6pt)
#text(size: 7pt)[
  Trabajo parcial: acumula desde enero hasta el mes límite. Clasifica el Debe
  como ingresos y el Haber como egresos; neto = ingresos
  menos egresos, según la rutina recuperada. El filtro de cuentas con requiere
  área = S se aplica solo cuando se proporciona el plan de cuentas. Conserva
  códigos de área desconocidos como NO DEFINIDA EN TABLA 26. Incluye las filas
  del diario porque no se ha establecido el filtro de estados. La presentación
  no se ha comparado con una salida de CONCAR.
]
