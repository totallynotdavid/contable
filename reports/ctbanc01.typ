#let source = sys.inputs.at("data", default: none)
#if source == none { panic("Provide --input data=/path/to/ctbanc01.csv") }
#let rows = csv(source)
#if rows.len() == 0 { panic("The CSV is empty") }
#let headings = rows.first()
#let index(name) = {
  let positions = headings.enumerate().filter(((i, value)) => value == name)
  if positions.len() != 1 { panic("Expected one CSV column named " + name) }
  positions.first().first()
}
#let record-type = index("record_type")
#let bank = index("bank")
#let bank-description = index("bank_description")
#let ledger-account = index("ledger_account")
#let account-name = index("account_name")
#let currency = index("currency")
#let balance-date = index("balance_date")
#let previous-balance = index("previous_balance")
#let income = index("income")
#let expense = index("expense")
#let current-balance = index("current_balance")
#let filter-currency = index("filter_currency")
#let date-pattern = regex("^[0-9]{4}-[0-9]{2}-[0-9]{2}$")
#let amount-pattern = regex("^-?[0-9]+\\.[0-9]{2}$")
#let balances = ()
#let criteria = none
#for row in rows.slice(1) {
  if row.len() != headings.len() { panic("CSV row has the wrong number of columns") }
  if row.at(record-type) == "criteria" {
    if criteria != none { panic("Duplicate report criteria") }
    criteria = row
  } else if row.at(record-type) == "balance" {
    if row.at(bank) == "" or row.at(ledger-account) == "" or row.at(account-name) == "" {
      panic("Bank balance is missing its account details")
    }
    if row.at(currency) != "MN" and row.at(currency) != "US" {
      panic("Invalid bank currency " + row.at(currency))
    }
    if row.at(balance-date).match(date-pattern) == none {
      panic("Invalid balance date " + row.at(balance-date))
    }
    for value in (
      row.at(previous-balance),
      row.at(income),
      row.at(expense),
      row.at(current-balance),
    ) {
      if value.match(amount-pattern) == none { panic("Invalid balance amount " + value) }
    }
    balances.push(row)
  } else {
    panic("Invalid record type " + row.at(record-type))
  }
}
if criteria == none { panic("Missing report criteria") }
if criteria.at(balance-date).match(date-pattern) == none {
  panic("Invalid balance date " + criteria.at(balance-date))
}
if criteria.at(filter-currency) != "MN"
  and criteria.at(filter-currency) != "US"
  and criteria.at(filter-currency) != "XX" {
  panic("Invalid currency filter")
}
#let currency-label = if criteria.at(filter-currency) == "XX" {
  "All currencies"
} else {
  criteria.at(filter-currency)
}
#set document(title: "CTBANC01 bank balances")
#set page(paper: "a4", numbering: "1", flipped: true, margin: (x: 1cm, y: 1.2cm))
#set text(size: 9pt)
#align(center)[#text(size: 15pt, weight: "bold")[CTBANC01 · Bank balances]]
#align(center)[Balance date: #criteria.at(balance-date) · Currency: #currency-label]
#v(8pt)
#if balances.len() == 0 {
  align(center)[No bank accounts matched the currency filter.]
} else {
  table(
    columns: (0.65in, 1fr, 0.85in, 1fr, 0.45in, 0.95in, 0.85in, 0.85in, 0.95in),
    align: (left, left, left, left, center, right, right, right, right),
    inset: (x: 4pt, y: 3pt),
    stroke: none,
    table.header(
      repeat: true,
      [*Bank*], [*Description*], [*Ledger account*], [*Account name*], [*Currency*],
      [*Previous balance*], [*Income*], [*Expense*], [*Current balance*],
    ),
    ..balances.map(row => (
      row.at(bank),
      row.at(bank-description),
      row.at(ledger-account),
      row.at(account-name),
      row.at(currency),
      row.at(previous-balance),
      row.at(income),
      row.at(expense),
      row.at(current-balance),
    )).flatten(),
  )
}
