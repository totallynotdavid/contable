#let source = sys.inputs.at("data", default: none)
#let bank-start = sys.inputs.at("bank-start", default: none)
#let bank-end = sys.inputs.at("bank-end", default: none)
#let date-start = sys.inputs.at("date-start", default: none)
#let date-end = sys.inputs.at("date-end", default: none)
#for (name, value) in (("data", source), ("bank-start", bank-start), ("bank-end", bank-end), ("date-start", date-start), ("date-end", date-end)) {
  if value == none or value == "" { panic("Provide --input " + name + "=...") }
}
#if bank-start > bank-end { panic("Invalid bank range") }
#if date-start > date-end { panic("Invalid date range") }
#let rows = csv(source)
#if rows.len() == 0 { panic("The CSV is empty") }
#let headings = rows.first()
#let index(name) = {
  let positions = headings.enumerate().filter(((i, value)) => value == name)
  if positions.len() != 1 { panic("Expected one CSV column named " + name) }
  positions.first().first()
}
#let bank = index("bank")
#let statement = index("statement")
#let item = index("item")
#let date = index("date")
#let document-column = index("document")
#let situation = index("situation")
#let side = index("side")
#let amount = index("amount")
#let date-pattern = regex("^[0-9]{4}-(0[1-9]|1[0-2])-(0[1-9]|[12][0-9]|3[01])$")
#let amount-pattern = regex("^[0-9]+\\.[0-9]{2}$")
#let entries = rows.slice(1).map(row => {
  if row.len() != headings.len() { panic("CSV row has the wrong number of columns") }
  if row.at(bank) < bank-start or row.at(bank) > bank-end { panic("CSV row is outside the bank range") }
  if row.at(date) < date-start or row.at(date) > date-end { panic("CSV row is outside the date range") }
  if row.at(date).match(date-pattern) == none { panic("Invalid movement date") }
  if row.at(statement) == "" or row.at(item) == "" or row.at(document-column) == "" { panic("Movement key and document are required") }
  if row.at(situation) != "P" and row.at(situation) != "C" { panic("Invalid reconciliation situation") }
  if row.at(side) != "D" and row.at(side) != "H" { panic("Invalid movement side") }
  if row.at(amount).match(amount-pattern) == none { panic("Invalid amount") }
  row
})
#set document(title: "Movimientos del estado de cuenta")
#set page(paper: "a4", numbering: "1", flipped: true, margin: (x: 1cm, y: 1.2cm))
#set text(size: 8pt)
#align(center)[#text(size: 14pt, weight: "bold")[Movimientos del estado de cuenta]]
#align(center)[Bancos: #bank-start a #bank-end · Fecha del movimiento: #date-start a #date-end]
#v(8pt)
#if entries.len() == 0 {
  align(center)[No hay movimientos para los filtros indicados.]
} else {
  table(
    columns: (0.7in, 0.9in, 0.6in, 1.0in, 2.0in, 0.7in, 0.7in, 1.0in),
    align: (left, center, center, left, left, center, center, right),
    stroke: none,
    inset: (x: 3pt, y: 4pt),
    table.header(
      repeat: true,
      [*Banco*], [*Estado*], [*Ítem*], [*Fecha*], [*Documento*], [*Situación*], [*Debe/Haber*], [*Importe*],
    ),
    ..entries.map(row => (
      row.at(bank),
      row.at(statement),
      row.at(item),
      row.at(date),
      row.at(document-column),
      if row.at(situation) == "C" { "Conciliado" } else { "Pendiente" },
      row.at(side),
      row.at(amount),
    )).flatten(),
  )
}
