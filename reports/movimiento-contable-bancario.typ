#let source = sys.inputs.at("data", default: none)
#let currency = sys.inputs.at("currency", default: none)
#if source == none or source == "" { panic("Provide --input data=...") }
#if currency != "MN" and currency != "US" { panic("Currency must be MN or US") }
#let rows = csv(source)
#if rows.len() == 0 { panic("The CSV is empty") }
#let headings = rows.first()
#let index(name) = {
  let positions = headings.enumerate().filter(((i, value)) => value == name)
  if positions.len() != 1 { panic("Expected one CSV column named " + name) }
  positions.first().first()
}
#let bank = index("bank")
#let description = index("description")
#let ledger-account = index("ledger_account")
#let row-currency = index("currency")
#let month-column = index("month")
#let prior-debit = index("prior_debit_balance")
#let prior-credit = index("prior_credit_balance")
#let period-debit = index("period_debit")
#let period-credit = index("period_credit")
#let current-debit = index("current_debit_balance")
#let current-credit = index("current_credit_balance")
#let amount-pattern = regex("^[0-9]+\\.[0-9]{2}$")
#let entries = rows.slice(1).map(row => {
  if row.len() != headings.len() { panic("CSV row has the wrong number of columns") }
  if row.at(bank) == "" or row.at(ledger-account) == "" { panic("Bank and ledger account are required") }
  if row.at(row-currency) != currency { panic("CSV row has a different currency") }
  if row.at(month-column).match(regex("^[0-9]{4}-(0[1-9]|1[0-2])$")) == none { panic("Invalid accounting month") }
  for value in (row.at(prior-debit), row.at(prior-credit), row.at(period-debit), row.at(period-credit), row.at(current-debit), row.at(current-credit)) {
    if value.match(amount-pattern) == none { panic("Invalid amount " + value) }
  }
  row
})
#let month = if entries.len() == 0 { "No definitive month" } else { entries.first().at(month-column) }
#if entries.any(row => row.at(month-column) != month) { panic("CSV rows contain different accounting months") }
#set document(title: "Movimiento contable bancario")
#set page(paper: "a4", numbering: "1", flipped: true, margin: (x: 1cm, y: 1.2cm))
#set text(size: 8pt)
#align(center)[#text(size: 14pt, weight: "bold")[Movimiento contable bancario]]
#align(center)[Periodo: #month · Moneda: #currency]
#v(8pt)
#if entries.len() == 0 {
  align(center)[No hay cuentas bancarias para la moneda indicada.]
} else {
  table(
    columns: (0.7in, 1.7in, 0.9in, 0.9in, 0.9in, 0.9in, 0.9in, 0.9in, 0.9in),
    align: (left, left, center, right, right, right, right, right, right),
    stroke: none,
    inset: (x: 3pt, y: 4pt),
    table.header(
      repeat: true,
      [*Banco*], [*Descripción*], [*Cuenta*], [*Saldo anterior Debe*], [*Saldo anterior Haber*], [*Movimiento Debe*], [*Movimiento Haber*], [*Saldo actual Debe*], [*Saldo actual Haber*],
    ),
    ..entries.map(row => (
      row.at(bank),
      row.at(description),
      row.at(ledger-account),
      row.at(prior-debit),
      row.at(prior-credit),
      row.at(period-debit),
      row.at(period-credit),
      row.at(current-debit),
      row.at(current-credit),
    )).flatten(),
  )
}
