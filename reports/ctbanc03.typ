#let source = sys.inputs.at("data", default: none)
#if source == none { panic("Provide --input data=/path/to/ctbanc03.csv") }
#let rows = csv(source)
#if rows.len() == 0 { panic("The CSV is empty") }
#let headings = rows.first()
#let index(name) = {
  let positions = headings.enumerate().filter(((i, value)) => value == name)
  if positions.len() != 1 { panic("Expected one CSV column named " + name) }
  positions.first().first()
}
#let record-type = index("record_type")
#let balance-date = index("balance_date")
#let currency = index("currency")
#let account-count = index("bank_account_count")
#let previous = index("previous_balance")
#let income = index("income")
#let expense = index("expense")
#let current = index("current_balance")
#let filter-currency = index("filter_currency")
#let parity-status = index("parity_status")
#let date-pattern = regex("^[0-9]{4}-[0-9]{2}-[0-9]{2}$")
#let count-pattern = regex("^[0-9]+$")
#let amount-pattern = regex("^-?[0-9]+\\.[0-9]{2}$")
#let summaries = ()
#let seen-currencies = (:)
#let criteria = none
#for row in rows.slice(1) {
  if row.len() != headings.len() { panic("CSV row has the wrong number of columns") }
  if row.at(parity-status) != "partial" { panic("CTBANC03 parity must remain marked partial") }
  if row.at(record-type) == "criteria" {
    if criteria != none { panic("Duplicate report criteria") }
    criteria = row
  } else if row.at(record-type) == "summary" {
    if row.at(currency) != "MN" and row.at(currency) != "US" {
      panic("Invalid balance currency " + row.at(currency))
    }
    if row.at(currency) in seen-currencies { panic("Duplicate currency total") }
    seen-currencies.insert(row.at(currency), true)
    if row.at(account-count).match(count-pattern) == none {
      panic("Invalid bank account count " + row.at(account-count))
    }
    if row.at(balance-date).match(date-pattern) == none {
      panic("Invalid balance date " + row.at(balance-date))
    }
    for value in (row.at(previous), row.at(income), row.at(expense), row.at(current)) {
      if value.match(amount-pattern) == none { panic("Invalid balance amount " + value) }
    }
    summaries.push(row)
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
  panic("Invalid bank-account currency filter")
}
if summaries.len() != 2 or "MN" not in seen-currencies or "US" not in seen-currencies {
  panic("Expected one MN and one US corporate total")
}
#set document(title: "CTBANC03 corporate bank balances")
#set page(paper: "a4", numbering: "1", margin: (x: 1.5cm, y: 1.5cm))
#set text(size: 10pt)
#align(center)[#text(size: 15pt, weight: "bold")[CTBANC03 · Corporate bank balances]]
#align(center)[Balance date: #criteria.at(balance-date) · Bank-account currency: #criteria.at(filter-currency)]
#v(8pt)
#table(
  columns: (0.7fr, 1fr, 1.2fr, 1.2fr, 1.2fr, 1.2fr),
  align: (left, right, right, right, right, right),
  inset: (x: 5pt, y: 4pt),
  stroke: none,
  table.header(repeat: true, [*Currency*], [*Bank accounts*], [*Previous*], [*Income*], [*Expense*], [*Current*]),
  ..summaries.map(row => (
    row.at(currency), row.at(account-count), row.at(previous), row.at(income), row.at(expense), row.at(current),
  )).flatten(),
)
#v(8pt)
#align(center)[#text(size: 8pt, weight: "bold")[Parity is partial. CTBANC03's legacy selection and corporate aggregation rules are not recovered.]]
