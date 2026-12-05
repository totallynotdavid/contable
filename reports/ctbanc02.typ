#let source = sys.inputs.at("data", default: none)
#if source == none { panic("Provide --input data=/path/to/ctbanc02.csv") }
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
#let voucher-date = index("voucher_date")
#let document-date = index("document_date")
#let document-type = index("document_type")
#let document-number = index("document_number")
#let subjournal = index("subjournal")
#let voucher = index("voucher")
#let memo = index("memo")
#let currency = index("currency")
#let side = index("side")
#let income = index("income")
#let expense = index("expense")
#let filter-date-start = index("filter_date_start")
#let filter-date-end = index("filter_date_end")
#let filter-bank-start = index("filter_bank_start")
#let filter-bank-end = index("filter_bank_end")
#let filter-order = index("filter_order")
#let filter-show-zero = index("filter_show_zero")
#let date-pattern = regex("^[0-9]{4}-[0-9]{2}-[0-9]{2}$")
#let amount-pattern = regex("^-?[0-9]+\\.[0-9]{2}$")
#let details = ()
#let bank-totals = ()
#let grand-totals = ()
#let bank-order = ()
#let seen-banks = (:)
#let criteria = none
#for row in rows.slice(1) {
  if row.len() != headings.len() { panic("CSV row has the wrong number of columns") }
  let kind = row.at(record-type)
  if kind == "criteria" {
    if criteria != none { panic("Duplicate report criteria") }
    criteria = row
  } else if kind == "movement" {
    if row.at(bank) == "" or row.at(ledger-account) == "" or row.at(account-name) == "" {
      panic("Movement is missing its bank or ledger account")
    }
    for value in (row.at(voucher-date), row.at(document-date)) {
      if value != "" and value.match(date-pattern) == none {
        panic("Invalid report date " + value)
      }
    }
    if row.at(currency) == "" or row.at(subjournal) == "" or row.at(voucher) == "" {
      panic("Movement is missing its currency or voucher key")
    }
    if row.at(side) != "D" and row.at(side) != "H" { panic("Invalid movement side") }
    for value in (row.at(income), row.at(expense)) {
      if value.match(amount-pattern) == none { panic("Invalid movement amount " + value) }
    }
    details.push(row)
    let code = row.at(bank)
    if code not in seen-banks {
      seen-banks.insert(code, true)
      bank-order.push(code)
    }
  } else if kind == "bank_total" {
    if row.at(bank) == "" or row.at(currency) == "" { panic("Invalid bank total") }
    bank-totals.push(row)
  } else if kind == "grand_total" {
    if row.at(currency) == "" { panic("Invalid grand total") }
    grand-totals.push(row)
  } else {
    panic("Invalid record type " + kind)
  }
}
if criteria == none { panic("Missing report criteria") }
for value in (criteria.at(filter-date-start), criteria.at(filter-date-end)) {
  if value.match(date-pattern) == none { panic("Invalid filter date " + value) }
}
if criteria.at(filter-date-start) > criteria.at(filter-date-end) {
  panic("Invalid filter date range")
}
for value in (criteria.at(filter-bank-start), criteria.at(filter-bank-end)) {
  if value == "" { panic("Missing bank code filter") }
}
if criteria.at(filter-bank-start) > criteria.at(filter-bank-end) {
  panic("Invalid bank code range")
}
if criteria.at(filter-order) != "document-date"
  and criteria.at(filter-order) != "document-type"
  and criteria.at(filter-order) != "voucher-date" {
  panic("Invalid report order")
}
if criteria.at(filter-show-zero) != "S" and criteria.at(filter-show-zero) != "N" {
  panic("Invalid zero-row setting")
}
#set document(title: "CTBANC02 bank movements")
#set page(paper: "a4", numbering: "1", flipped: true, margin: (x: 1cm, y: 1.2cm))
#set text(size: 8pt)
#align(center)[#text(size: 15pt, weight: "bold")[CTBANC02 · Bank movements]]
#align(center)[Voucher dates: #criteria.at(filter-date-start) to #criteria.at(filter-date-end)]
#align(center)[Bank codes: #criteria.at(filter-bank-start) to #criteria.at(filter-bank-end) · Order: #criteria.at(filter-order) · Zero rows: #criteria.at(filter-show-zero)]
#v(8pt)
#if details.len() == 0 {
  align(center)[No bank movements matched the filters.]
} else {
  for code in bank-order {
    let entries = details.filter(row => row.at(bank) == code)
    let totals = bank-totals.filter(row => row.at(bank) == code)
    let first = entries.first()
    v(8pt)
    text(size: 11pt, weight: "bold")[
      #code · #first.at(bank-description) · #first.at(ledger-account) #first.at(account-name)
    ]
    v(3pt)
    table(
      columns: (0.72in, 0.72in, 0.42in, 0.8in, 0.45in, 0.68in, 1fr, 0.42in, 0.8in, 0.8in),
      align: (left, left, left, left, left, left, left, center, right, right),
      inset: (x: 3pt, y: 2pt),
      stroke: none,
      table.header(
        repeat: true,
        [*Voucher date*], [*Document date*], [*Type*], [*Document number*],
        [*Book*], [*Voucher*], [*Memo*], [*Currency*], [*Income*], [*Expense*],
      ),
      ..entries.map(row => (
        row.at(voucher-date),
        row.at(document-date),
        row.at(document-type),
        row.at(document-number),
        row.at(subjournal),
        row.at(voucher),
        row.at(memo),
        row.at(currency),
        row.at(income),
        row.at(expense),
      )).flatten(),
      table.hline(),
      ..totals.map(row => (
        "Total " + row.at(currency),
        "",
        "",
        "",
        "",
        "",
        "",
        "",
        row.at(income),
        row.at(expense),
      )).flatten(),
    )
  }
  if grand-totals.len() > 0 {
    v(12pt)
    text(size: 11pt, weight: "bold")[Grand totals by currency]
    table(
      columns: (1fr, 1fr, 1fr),
      align: (left, right, right),
      inset: (x: 3pt, y: 2pt),
      stroke: none,
      table.header(repeat: true, [*Currency*], [*Income*], [*Expense*]),
      ..grand-totals.map(row => (
        row.at(currency),
        row.at(income),
        row.at(expense),
      )).flatten(),
    )
  }
}
