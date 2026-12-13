#let source = sys.inputs.at("data", default: none)
#if source == none { panic("Provide --input data=/path/to/initial-entries.csv") }
#let bank-start = sys.inputs.at("bank-start", default: "-")
#let bank-end = sys.inputs.at("bank-end", default: "-")
#let date-start = sys.inputs.at("date-start", default: "-")
#let date-end = sys.inputs.at("date-end", default: "-")
#if (bank-start == "-") != (bank-end == "-") { panic("Provide both bank range bounds") }
#if (date-start == "-") != (date-end == "-") { panic("Provide both date range bounds") }
#let date-pattern = regex("^[0-9]{4}-(0[1-9]|1[0-2])-(0[1-9]|[12][0-9]|3[01])$")
#for date in (date-start, date-end) {
  if date != "-" and date.match(date-pattern) == none { panic("Invalid date filter " + date) }
}
#if bank-start != "-" and bank-start > bank-end or date-start != "-" and date-start > date-end { panic("Invalid report range") }
#let rows = csv(source)
#if rows.len() == 0 { panic("The CSV is empty") }
#let headings = rows.first()
#let index(name) = {
  let positions = headings.enumerate().filter(((i, value)) => value == name)
  if positions.len() != 1 { panic("Expected one CSV column named " + name) }
  positions.first().first()
}
#let bank = index("bank")
#let date = index("date")
#let subjournal = index("subjournal")
#let voucher = index("voucher")
#let sequence = index("sequence")
#let account = index("account")
#let currency = index("currency")
#let side = index("side")
#let document-type = index("document_type")
#let document-number = index("document_number")
#let document-date = index("document_date")
#let description = index("description")
#let amount = index("amount")
#let status = index("status")
#let amount-pattern = regex("^[0-9]+\\.[0-9]{2}$")
#let entries = rows.slice(1).map(row => {
  if row.len() != headings.len() { panic("CSV row has the wrong number of columns") }
  if bank-start != "-" and (row.at(bank) < bank-start or row.at(bank) > bank-end) { panic("CSV row is outside the bank range") }
  if row.at(date).match(date-pattern) == none or row.at(document-date).match(date-pattern) == none {
    panic("Invalid movement date")
  }
  if date-start != "-" and (row.at(date) < date-start or row.at(date) > date-end) { panic("CSV row is outside the date range") }
  if row.at(currency) != "MN" and row.at(currency) != "US" { panic("Invalid movement currency") }
  if row.at(side) != "D" and row.at(side) != "H" { panic("Invalid movement side") }
  if row.at(status) != "P" { panic("Initial reconciliation movement is not pending") }
  if row.at(amount).match(amount-pattern) == none { panic("Invalid amount " + row.at(amount)) }
  row
})
#set document(title: "Movimientos contables de carga inicial")
#set page(paper: "a4", flipped: true, margin: (x: 1.1cm, y: 1.3cm))
#set text(size: 6.5pt)
#align(center)[#text(size: 13pt, weight: "bold")[Movimientos contables de carga inicial]]
#let bank-label = if bank-start == "-" { "Todos" } else { bank-start + " a " + bank-end }
#let date-label = if date-start == "-" { "Todas" } else { date-start + " a " + date-end }
#align(center)[Bancos: #bank-label · Fecha contable: #date-label]
#v(6pt)
#if entries.len() == 0 {
  align(center)[No hay movimientos para los filtros indicados.]
} else {
  table(
    columns: (0.52in, 0.68in, 0.4in, 0.62in, 0.45in, 0.72in, 0.38in, 0.34in, 0.4in, 0.85in, 0.68in, 2.7in, 0.7in, 0.52in),
    align: (left, center, center, center, center, left, center, center, center, left, center, left, right, center),
    stroke: none,
    inset: (x: 2pt, y: 3pt),
    table.header(
      repeat: true,
      [*Banco*], [*Fecha contable*], [*Subd.*], [*Comprobante*], [*Sec.*], [*Cuenta*], [*Moneda*], [*D/H*], [*Tipo doc.*], [*Número doc.*], [*Fecha doc.*], [*Glosa*], [*Importe*], [*Sit.*],
    ),
    ..entries.map(row => (
      row.at(bank),
      row.at(date),
      row.at(subjournal),
      row.at(voucher),
      row.at(sequence),
      row.at(account),
      row.at(currency),
      row.at(side),
      row.at(document-type),
      row.at(document-number),
      row.at(document-date),
      row.at(description),
      row.at(amount),
      "Pendiente",
    )).flatten(),
  )
}
