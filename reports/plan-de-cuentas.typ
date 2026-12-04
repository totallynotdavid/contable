#let source = sys.inputs.at("data", default: none)
#if source == none { panic("Provide --input data=/path/to/accounts.csv") }
#let rows = csv(source)
#if rows.len() == 0 { panic("The CSV is empty") }
#let headings = rows.first()
#let index(name) = {
  let positions = headings.enumerate().filter(((i, value)) => value == name)
  if positions.len() != 1 { panic("Expected one CSV column named " + name) }
  positions.first().first()
}
#let native = headings.contains("code") and headings.contains("name")
#let code = index(if native { "code" } else { "PCUENTA" })
#let description = index(if native { "name" } else { "PDESCRI" })
#let deleted = if native { none } else { index("_deleted") }
#let start = sys.inputs.at("start", default: "")
#let end = sys.inputs.at("end", default: "")
#if end != "" and start > end { panic("start must not be after end") }
#let accounts = rows.slice(1).filter(row => {
  if row.len() != headings.len() { panic("CSV row has the wrong number of columns") }
  let active = if deleted == none { true } else {
    if row.at(deleted) != "true" and row.at(deleted) != "false" {
      panic("Invalid _deleted value")
    }
    row.at(deleted) == "false"
  }
  let number = row.at(code)
  active and (start == "" or number >= start) and (end == "" or number <= end)
}).sorted(key: row => row.at(code))
#set document(title: "Plan de cuentas")
#set page(numbering: "1")
#set text(size: 9pt)
#align(center)[#text(size: 15pt, weight: "bold")[Plan de cuentas]]
#v(8pt)
#table(
  columns: (1.1in, 1fr),
  align: (left, left),
  stroke: none,
  inset: (x: 4pt, y: 3pt),
  table.header(
    repeat: true,
    [*Cuenta*], [*Descripción*],
  ),
  ..accounts.map(row => (row.at(code), row.at(description))).flatten(),
)
