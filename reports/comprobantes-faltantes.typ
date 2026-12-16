#let source = sys.inputs.at("data", default: none)
#let month = sys.inputs.at("month", default: none)
#let subjournal = sys.inputs.at("subjournal", default: none)
#let selection = sys.inputs.at("selection", default: "faltantes")
#for (name, value) in (("data", source), ("month", month), ("subjournal", subjournal)) {
  if value == none or value == "" { panic("Provide --input " + name + "=...") }
}
#if selection != "todos" and selection != "faltantes" { panic("Selection must be todos or faltantes") }
#let rows = csv(source)
#if rows.len() == 0 { panic("The CSV is empty") }
#let headings = rows.first()
#let index(name) = {
  let positions = headings.enumerate().filter(((i, item)) => item == name)
  if positions.len() != 1 { panic("Expected one CSV column named " + name) }
  positions.first().first()
}
#let month-index = index("month")
#let subjournal-index = index("subjournal")
#let voucher-index = index("voucher")
#let status-index = index("status")
#let month-pattern = regex("^[0-9]{4}-(0[1-9]|1[0-2])$")
#if month.match(month-pattern) == none { panic("Invalid accounting month") }
#if subjournal.match(regex("^[0-9]{2}$")) == none { panic("Invalid subjournal") }
#let voucher-pattern = regex("^" + month.slice(5, 7) + "[0-9]{4}$")
#let entries = rows.slice(1).map(row => {
  if row.len() != headings.len() { panic("CSV row has the wrong number of columns") }
  if row.at(month-index) != month or row.at(subjournal-index) != subjournal {
    panic("CSV row is outside the selected month or subjournal")
  }
  if row.at(voucher-index).match(voucher-pattern) == none { panic("Invalid voucher number") }
  if row.at(status-index) != "P" and row.at(status-index) != "F" and row.at(status-index) != "missing" {
    panic("Invalid voucher status")
  }
  if selection == "faltantes" and row.at(status-index) != "missing" {
    panic("CSV row is not missing")
  }
  row
})
#let selection-label = if selection == "todos" { "Todos" } else { "Faltantes" }
#set document(title: "Comprobantes faltantes")
#set page(paper: "a4", numbering: "1", margin: (x: 1.6cm, y: 1.8cm))
#set text(size: 10pt)
#align(center)[#text(size: 16pt, weight: "bold")[Comprobantes faltantes]]
#align(center)[Mes contable: #month · Subdiario: #subjournal · Emisión: #selection-label]
#align(center)[#text(size: 8pt, weight: "bold")[Aviso: la paridad de cálculo y presentación con CONCAR no está verificada.]]
#v(10pt)
#if entries.len() == 0 {
  align(center)[No hay comprobantes faltantes en el rango.]
} else {
  table(
    columns: (1fr, 1fr),
    align: (left, center),
    stroke: none,
    inset: (x: 5pt, y: 5pt),
    table.header(repeat: true, [*Comprobante*], [*Situación*]),
    ..entries.map(row => (
      row.at(voucher-index),
      if row.at(status-index) == "P" { "Pendiente" } else if row.at(status-index) == "F" { "Finalizado" } else { "Faltante" },
    )).flatten(),
  )
}
