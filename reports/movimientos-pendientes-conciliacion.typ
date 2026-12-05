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
#let document-date = index("document_date")
#let document-column = index("document")
#let voucher-date = index("voucher_date")
#let currency = index("currency")
#let side = index("side")
#let amount = index("amount")
#let situation = index("situation")
#let date-pattern = regex("^[0-9]{4}-(0[1-9]|1[0-2])-(0[1-9]|[12][0-9]|3[01])$")
#let amount-pattern = regex("^-?[0-9]+\\.[0-9]{2}$")
#let entries = rows.slice(1).map(row => {
  if row.len() != headings.len() { panic("CSV row has the wrong number of columns") }
  if row.at(bank) < bank-start or row.at(bank) > bank-end { panic("CSV row is outside the bank range") }
  if row.at(voucher-date) < date-start or row.at(voucher-date) > date-end { panic("CSV row is outside the date range") }
  if row.at(voucher-date).match(date-pattern) == none { panic("Invalid voucher date") }
  if row.at(document-date) != "" and row.at(document-date).match(date-pattern) == none { panic("Invalid document date") }
  if row.at(currency) != "MN" and row.at(currency) != "US" { panic("Invalid currency") }
  if row.at(side) != "D" and row.at(side) != "H" { panic("Invalid accounting side") }
  if row.at(amount).match(amount-pattern) == none { panic("Invalid amount") }
  if row.at(situation) != "P" { panic("Report contains a non-pending movement") }
  row
})
#set document(title: "Movimientos contables pendientes de conciliación")
#set page(paper: "a4", numbering: "1", flipped: true, margin: (x: 1cm, y: 1.2cm))
#set text(size: 8pt)
#align(center)[#text(size: 14pt, weight: "bold")[Movimientos contables pendientes de conciliación]]
#align(center)[Bancos: #bank-start a #bank-end · Fecha del comprobante: #date-start a #date-end]
#v(8pt)
#if entries.len() == 0 {
  align(center)[No hay movimientos pendientes para los filtros indicados.]
} else {
  table(
    columns: (0.7in, 1.0in, 1.5in, 1.0in, 0.6in, 0.6in, 1.0in, 0.8in),
    align: (left, left, left, left, center, center, right, center),
    stroke: none,
    inset: (x: 3pt, y: 4pt),
    table.header(
      repeat: true,
      [*Banco*], [*Fecha doc.*], [*Documento*], [*Fecha comprob.*], [*Moneda*], [*Debe/Haber*], [*Importe*], [*Situación*],
    ),
    ..entries.map(row => (
      row.at(bank),
      row.at(document-date),
      row.at(document-column),
      row.at(voucher-date),
      row.at(currency),
      row.at(side),
      row.at(amount),
      "Pendiente",
    )).flatten(),
  )
}
