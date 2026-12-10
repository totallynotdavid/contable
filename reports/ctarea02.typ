#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/ctarea02.csv") }
#let date-start = sys.inputs.at("date-start", default: none)
#let date-end = sys.inputs.at("date-end", default: none)
#let currency = sys.inputs.at("currency", default: none)
#let glosa = sys.inputs.at("glosa", default: none)
#if date-start == none or date-end == none { panic("Select an inclusive date range") }
#if currency != "MN" and currency != "US" { panic("Currency must be MN or US") }
#if glosa != "principal" and glosa != "movimientos" and glosa != "ambas" {
  panic("Glosa must be principal, movimientos, or ambas")
}
#let rows = csv(source)
#if rows.len() < 2 { panic("The CSV needs a header and criteria row") }
#let headings = rows.first()
#let expected = ("record_type", "area", "area_name", "date", "document_date", "subjournal", "voucher", "account", "account_name", "principal_glosa", "movement_glosa", "debit", "credit", "scope", "filter_date_start", "filter_date_end", "filter_currency", "filter_glosa")
#if headings.len() != expected.len() or headings.zip(expected).any(((actual, expected)) => actual != expected) {
  panic("CSV columns do not match CTAREA02")
}
#let criteria = rows.at(1)
#if criteria.len() != headings.len() or criteria.at(0) != "criteria" or criteria.at(12) != "partial" {
  panic("The CTAREA02 criteria row is missing")
}
#if criteria.at(14) != date-start or criteria.at(15) != date-end or criteria.at(16) != currency or criteria.at(17) != glosa {
  panic("CSV contains a different CTAREA02 selection")
}
#let amount-pattern = regex("^-?[0-9]+[.][0-9]{2}$")
#let date-pattern = regex("^[0-9]{4}-[0-9]{2}-[0-9]{2}$")
#let entries = rows.slice(2).map(row => {
  if row.len() != headings.len() { panic("CSV row has the wrong number of columns") }
  if row.at(0) != "movement" and row.at(0) != "area_total" and row.at(0) != "grand_total" {
    panic("Invalid CTAREA02 record type")
  }
  if row.at(0) == "movement" and (row.at(3).match(date-pattern) == none or row.at(4).match(date-pattern) == none) {
    panic("Invalid CTAREA02 voucher or document date")
  }
  for amount in (row.at(11), row.at(12)) {
    if amount.match(amount-pattern) == none { panic("Invalid CTAREA02 amount " + amount) }
  }
  row
})
#let movements = entries.filter(row => row.at(0) == "movement")
#let totals = entries.filter(row => row.at(0) == "area_total" or row.at(0) == "grand_total")
#let display(value) = if value == "" { "–" } else { value }
#let voucher(row) = (row.at(5) + "-" + row.at(6)).trim()
#set document(title: "Movimiento por áreas · CTAREA02")
#set page(paper: "a3", flipped: true, numbering: "1", margin: (x: 0.8cm, y: 0.8cm))
#set text(size: 7pt)
#align(center)[#text(size: 15pt, weight: "bold")[Movimiento por áreas · CTAREA02]]
#align(center)[Fechas de documento: #date-start–#date-end · Moneda: #currency · Glosa: #glosa]
#v(6pt)
#if movements.len() == 0 {
  align(center)[No hay movimientos para los filtros seleccionados.]
} else {
  table(
    columns: (0.6fr, 0.75fr, 0.45fr, 0.75fr, 0.6fr, 0.5fr, 0.9fr, 1.1fr, 1.4fr, 1.4fr, 0.65fr, 0.65fr),
    align: (left, left, left, left, left, left, left, left, left, right, right, left),
    inset: (x: 2pt, y: 2pt),
    stroke: none,
    table.header(repeat: true,
      [*Fecha comprobante*], [*Comprobante*], [*Área*], [*Nombre área*], [*Fecha documento*], [*Cuenta*], [*Nombre cuenta*],
      [*Glosa principal*], [*Glosa movimiento*], [*Debe*], [*Haber*], [*Moneda*],
    ),
    ..movements.map(row => (
      row.at(3), voucher(row), row.at(1), row.at(2), row.at(4), row.at(7), row.at(8),
      display(row.at(9)), display(row.at(10)), row.at(11), row.at(12), currency,
    )).flatten(),
  )
}
#v(5pt)
#if totals.len() > 0 {
  table(
    columns: (1.5fr, 1fr, 1fr, 1fr),
    align: (left, left, right, right),
    inset: (x: 2pt, y: 2pt),
    stroke: none,
    table.header([*Totales*], [*Área*], [*Debe*], [*Haber*]),
    ..totals.map(row => (
      if row.at(0) == "grand_total" { [*Total general*] } else { [Total área] },
      display(row.at(1) + " " + row.at(2)), row.at(10), row.at(11),
    )).flatten(),
  )
}
#v(5pt)
#text(size: 7pt)[Trabajo parcial: se muestran movimientos del CSV seleccionado; el orden, los signos y el diseño legacy no se han comparado con un resultado de CONCAR.]
