#let source = sys.inputs.at("data", default: none)
#if source == none { panic("Provide --input data=/path/to/journal.csv") }
#let rows = csv(source)
#if rows.len() == 0 { panic("The CSV is empty") }
#let headings = rows.first()
#let index(name) = {
  let positions = headings.enumerate().filter(((i, value)) => value == name)
  if positions.len() != 1 { panic("Expected one CSV column named " + name) }
  positions.first().first()
}
#let date = index("date")
#let subjournal = index("subjournal")
#let voucher = index("voucher")
#let currency = index("currency")
#let account = index("account")
#let side = index("side")
#let amount = index("amount")
#let entries = rows.slice(1).map(row => {
  if row.len() != headings.len() { panic("CSV row has the wrong number of columns") }
  if row.at(side) != "D" and row.at(side) != "+" and row.at(side) != "H" and row.at(side) != "-" {
    panic("Invalid side value")
  }
  row
}).sorted(key: row => row.at(date))
#let columns = (date, subjournal, voucher, account, currency, side, amount)
#set document(title: "Libro diario")
#set page(numbering: "1")
#set text(size: 9pt)
#align(center)[#text(size: 15pt, weight: "bold")[Libro diario]]
#v(8pt)
#table(
  columns: (auto, auto, auto, auto, auto, auto, 1fr),
  align: (left, left, left, left, left, center, right),
  stroke: none,
  inset: (x: 4pt, y: 3pt),
  table.header(
    repeat: true,
    [*Fecha*], [*Subdiario*], [*Comprobante*], [*Cuenta*], [*Moneda*], [*D/H*], [*Importe*],
  ),
  ..entries.map(row => columns.map(i => row.at(i))).flatten(),
)
