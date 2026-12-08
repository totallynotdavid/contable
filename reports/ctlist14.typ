#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=...") }
#let rows = csv(source)
#if rows.len() < 2 { panic("The CSV must contain report criteria") }
#let headings = rows.first()
#let index(name) = {
  let positions = headings.enumerate().filter(((i, item)) => item == name)
  if positions.len() != 1 { panic("Expected one CSV column named " + name) }
  positions.first().first()
}
#let record-index = index("record_type")
#let parity-index = index("parity")
#let currency-index = index("selected_currency")
#let start-index = index("start_month")
#let end-index = index("end_month")
#let provider-code-index = index("provider_code")
#let ruc-index = index("provider_ruc")
#let name-index = index("provider_name")
#let row-count-index = index("source_rows")
#let total-index = index("period_total")
#let notes-index = index("notes")
#let month-columns = headings.enumerate().filter(((i, name)) => name.starts-with("amount_"))
#if month-columns.len() == 0 or month-columns.len() > 12 { panic("Expected one to twelve monthly amount columns") }
#let month-indices = month-columns.map(((i, _)) => i)
#let month-labels = month-columns.map(((_, name)) => name.replace("amount_", ""))
#let records = rows.slice(1).map(row => {
  if row.len() != headings.len() { panic("CSV row has the wrong number of columns") }
  row
})
#let criteria = records.filter(row => row.at(record-index) == "criteria")
#if criteria.len() != 1 { panic("Expected one criteria row") }
#let criteria = criteria.first()
#if criteria.at(parity-index) != "partial" { panic("Expected a partial report") }
#let currency = criteria.at(currency-index)
#if currency != "MN" and currency != "US" { panic("Invalid currency") }
#let start = criteria.at(start-index)
#let end = criteria.at(end-index)
#let month-pattern = regex("^[0-9]{4}-(0[1-9]|1[0-2])$")
#let amount-pattern = regex("^-?[0-9]+\\.[0-9]{2}$")
#if start.match(month-pattern) == none or end.match(month-pattern) == none or start > end {
  panic("Invalid month range")
}
#for month in month-labels {
  if month.match(month-pattern) == none { panic("Invalid monthly amount column") }
}
#let providers = records.filter(row => row.at(record-index) == "provider")
#let totals = records.filter(row => row.at(record-index) == "total")
#if totals.len() != 1 { panic("Expected one total row") }
#let total = totals.first()
#for row in records.filter(row => row.at(record-index) == "provider" or row.at(record-index) == "total") {
  if row.at(parity-index) != "partial" { panic("Expected partial provider rows") }
  if row.at(currency-index) != currency { panic("Provider currency differs from the criteria") }
  if row.at(row-count-index).match(regex("^[0-9]+$")) == none { panic("Invalid source row count") }
  if row.at(total-index) != "" and row.at(total-index).match(amount-pattern) == none {
    panic("Invalid provider total")
  }
  for i in month-indices {
    if row.at(i) != "" and row.at(i).match(amount-pattern) == none {
      panic("Invalid monthly provider total")
    }
  }
}
#set document(title: "Comparativo de compras por proveedor · parcial")
#set page(paper: "a3", flipped: true, numbering: "1", margin: (x: 0.8cm, y: 0.8cm))
#set text(size: 8pt)
#align(center)[#text(size: 15pt, weight: "bold")[Comparativo de compras por proveedor]]
#align(center)[Moneda: #currency · Periodo: #start a #end]
#align(center)[*Vista parcial. Se suman los totales almacenados por mes contable; no se reproduce la fórmula ni el orden del reporte legado.*]
#v(6pt)
#if providers.len() == 0 { align(center)[No hay compras para el periodo y moneda seleccionados.] }
#table(
  columns: (0.85in, 0.85in, 1.7fr, 0.55in, 0.85in, ..month-indices.map(_ => 0.72in)),
  align: (left, left, left, right, right, ..month-indices.map(_ => right)),
  stroke: none,
  inset: (x: 3pt, y: 2pt),
  table.header(repeat: true,
    [*Proveedor*], [*RUC*], [*Razón social*], [*Registros*], [*Total*],
    ..month-labels.map(label => [*#label*]),
  ),
  ..providers.map(row => (
    row.at(provider-code-index),
    row.at(ruc-index),
    row.at(name-index),
    row.at(row-count-index),
    row.at(total-index),
    ..month-indices.map(i => row.at(i)),
  )).flatten(),
  table.hline(stroke: 0.8pt),
  [*Total*], [], [], total.at(row-count-index), total.at(total-index),
  ..month-indices.map(i => total.at(i)),
)
#v(5pt)
#text(size: 7pt)[#criteria.at(notes-index)]
