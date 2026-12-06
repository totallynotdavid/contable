#let source = sys.inputs.at("data", default: none)
#if source == none { panic("Provide --input data=/path/to/issued-cheques.csv") }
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
#let cheque-date = index("cheque_date")
#let cheque-number = index("cheque_number")
#let payee = index("payee")
#let subjournal = index("subjournal")
#let voucher = index("voucher")
#let bank-currency = index("bank_currency")
#let amount-us = index("amount_us")
#let amount-mn = index("amount_mn")
#let state = index("state")
#let concept = index("concept")
#let filter-date-start = index("filter_date_start")
#let filter-date-end = index("filter_date_end")
#let filter-bank-start = index("filter_bank_start")
#let filter-bank-end = index("filter_bank_end")
#let filter-include-concept = index("filter_include_concept")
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
  } else if kind == "cheque" {
    if row.at(bank) == "" or row.at(bank-currency) == "" {
      panic("Cheque is missing its bank or currency")
    }
    if row.at(cheque-date).match(date-pattern) == none {
      panic("Invalid cheque date " + row.at(cheque-date))
    }
    if row.at(bank-currency) != "MN" and row.at(bank-currency) != "US" {
      panic("Invalid bank currency " + row.at(bank-currency))
    }
    for value in (row.at(amount-us), row.at(amount-mn)) {
      if value.match(amount-pattern) == none { panic("Invalid cheque amount " + value) }
    }
    details.push(row)
    let code = row.at(bank)
    if code not in seen-banks {
      seen-banks.insert(code, true)
      bank-order.push(code)
    }
  } else if kind == "bank_total" {
    if row.at(bank) == "" or row.at(bank-currency) == "" {
      panic("Invalid bank total")
    }
    bank-totals.push(row)
  } else if kind == "grand_total" {
    if row.at(bank-currency) == "" { panic("Invalid grand total") }
    grand-totals.push(row)
  } else {
    panic("Invalid record type " + kind)
  }
}
#if criteria == none { panic("Missing report criteria") }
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
if criteria.at(filter-include-concept) != "S"
  and criteria.at(filter-include-concept) != "N" {
  panic("Invalid include-concept setting")
}
#set document(title: "CTCHEQ02 issued cheques")
#set page(paper: "a4", numbering: "1", flipped: true, margin: (x: 1cm, y: 1.2cm))
#set text(size: 8pt)
#align(center)[#text(size: 15pt, weight: "bold")[CTCHEQ02 · Issued cheques]]
#align(center)[Cheque dates: #criteria.at(filter-date-start) to #criteria.at(filter-date-end)]
#align(center)[Bank codes: #criteria.at(filter-bank-start) to #criteria.at(filter-bank-end) · Include concept: #criteria.at(filter-include-concept)]
#align(center)[*Paridad con CONCAR no verificada. El estado EA y la presentación exacta siguen pendientes de confirmar.*]
#v(8pt)
#if details.len() == 0 {
  align(center)[No cheques matched the filters.]
} else {
  for code in bank-order {
    let entries = details.filter(row => row.at(bank) == code)
    let totals = bank-totals.filter(row => row.at(bank) == code)
    let first = entries.first()
    v(8pt)
    text(size: 11pt, weight: "bold")[#code · #first.at(bank-description) · #first.at(bank-currency)]
    v(3pt)
    table(
      columns: (0.72in, 0.72in, 1.55in, 0.42in, 0.72in, 0.48in, 1fr, 0.78in, 0.78in),
      align: (left, left, left, left, left, left, left, right, right),
      inset: (x: 3pt, y: 2pt),
      stroke: none,
      table.header(
        repeat: true,
        [*Cheque date*], [*Number*], [*Payee*], [*Book*], [*Voucher*], [*State*], [*Concept*], [*US dollars*], [*MN*],
      ),
      ..entries.map(row => (
        row.at(cheque-date),
        row.at(cheque-number),
        row.at(payee),
        row.at(subjournal),
        row.at(voucher),
        row.at(state),
        row.at(concept),
        row.at(amount-us),
        row.at(amount-mn),
      )).flatten(),
      table.hline(),
      ..totals.map(row => (
        "Bank total",
        "",
        "",
        "",
        "",
        "",
        "",
        row.at(amount-us),
        row.at(amount-mn),
      )).flatten(),
    )
  }
  if grand-totals.len() > 0 {
    v(12pt)
    text(size: 11pt, weight: "bold")[Grand totals]
    table(
      columns: (1fr, 1fr, 1fr),
      align: (left, right, right),
      inset: (x: 3pt, y: 2pt),
      stroke: none,
      table.header(repeat: true, [*Currency*], [*US dollars*], [*MN*]),
      ..grand-totals.map(row => (
        row.at(bank-currency),
        row.at(amount-us),
        row.at(amount-mn),
      )).flatten(),
    )
  }
}
