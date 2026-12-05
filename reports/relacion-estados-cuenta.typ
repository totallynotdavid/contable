#let source = sys.inputs.at("data", default: none)
#if source == none { panic("Provide --input data=/path/to/statement-relation.csv") }
#let selection = sys.inputs.at("selection", default: none)
#if selection == none { panic("Provide --input selection=numero|banco") }
#let range-start = sys.inputs.at("range-start", default: none)
#if range-start == none { panic("Provide --input range-start=VALUE") }
#let range-end = sys.inputs.at("range-end", default: none)
#if range-end == none { panic("Provide --input range-end=VALUE") }
#let date-start = sys.inputs.at("date-start", default: none)
#if date-start == none { panic("Provide --input date-start=YYYY-MM-DD") }
#let date-end = sys.inputs.at("date-end", default: none)
#if date-end == none { panic("Provide --input date-end=YYYY-MM-DD") }
#let currency-filter = sys.inputs.at("currency", default: none)
#if currency-filter == none { panic("Provide --input currency=MN|US|-") }
#if selection != "numero" and selection != "banco" {
  panic("Invalid selection; expected numero or banco")
}
#if currency-filter != "MN" and currency-filter != "US" and currency-filter != "-" {
  panic("Invalid currency; expected MN, US or -")
}
#let date-pattern = regex("^[0-9]{4}-(0[1-9]|1[0-2])-(0[1-9]|[12][0-9]|3[01])$")
#for value in (date-start, date-end) {
  if value.match(date-pattern) == none { panic("Invalid report date " + value) }
}
#let rows = csv(source)
#if rows.len() == 0 { panic("The CSV is empty") }
#let headings = rows.first()
#let index(name) = {
  let positions = headings.enumerate().filter(((i, value)) => value == name)
  if positions.len() != 1 { panic("Expected one CSV column named " + name) }
  positions.first().first()
}
#let bank = index("bank")
#let number = index("number")
#let currency = index("currency")
#let start = index("start_date")
#let end = index("end_date")
#let balance-date = index("balance_date")
#let charges = index("charges")
#let credits = index("credits")
#let opening-balance = index("opening_balance")
#let amount-pattern = regex("^-?[0-9]+\\.[0-9]{2}$")
#let entries = rows.slice(1).map(row => {
  if row.len() != headings.len() { panic("CSV row has the wrong number of columns") }
  if row.at(bank) == "" or row.at(number).match(regex("^[0-9]{6}$")) == none {
    panic("Invalid bank statement key")
  }
  if row.at(currency) != "MN" and row.at(currency) != "US" {
    panic("Invalid statement currency " + row.at(currency))
  }
  for value in (row.at(start), row.at(end), row.at(balance-date)) {
    if value.match(date-pattern) == none { panic("Invalid statement date " + value) }
  }
  if row.at(balance-date) != row.at(end) { panic("Balance date must equal end date") }
  for value in (row.at(charges), row.at(credits), row.at(opening-balance)) {
    if value != "" and value.match(amount-pattern) == none { panic("Invalid amount " + value) }
  }
  row
})
#let selection-label = if selection == "numero" { "Número de estado" } else { "Banco" }
#let currency-label = if currency-filter == "-" { "Todas" } else { currency-filter }
#set document(title: "Relación de estados de cuenta")
#set page(paper: "a4", numbering: "1", flipped: true, margin: (x: 1.2cm, y: 1.3cm))
#set text(size: 8pt)
#align(center)[#text(size: 15pt, weight: "bold")[Relación de estados de cuenta]]
#align(center)[#selection-label: #range-start – #range-end · Moneda: #currency-label]
#align(center)[Fecha saldo: #date-start – #date-end]
#v(8pt)
#if entries.len() == 0 {
  align(center)[No hay estados de cuenta para los filtros indicados.]
} else {
  table(
    columns: (0.75in, 0.75in, 0.45in, 1.0in, 1.0in, 1.0in, 1.1in, 1.1in, 1.1in),
    align: (left, left, center, center, center, center, right, right, right),
    stroke: none,
    inset: (x: 4pt, y: 3pt),
    table.header(
      repeat: true,
      [*Banco*], [*Estado*], [*Moneda*], [*Fecha inicial*], [*Fecha final*], [*Fecha saldo*], [*Cargos*], [*Abonos*], [*Saldo inicial*],
    ),
    ..entries.map(row => (
      row.at(bank),
      row.at(number),
      row.at(currency),
      row.at(start),
      row.at(end),
      row.at(balance-date),
      row.at(charges),
      row.at(credits),
      row.at(opening-balance),
    )).flatten(),
  )
}
