#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/ctanac05.csv") }
#let rows = csv(source)
#if rows.len() == 0 { panic("The CSV is empty") }
#let headings = rows.first()
#let expected = (
  "record_type", "parity", "annex_type", "annex", "annex_name", "account",
  "account_name", "date", "subjournal", "voucher", "sequence", "cost_center",
  "mn_debit", "mn_credit", "us_debit", "us_credit", "glosa",
  "filter_annex_type", "filter_annex_start", "filter_annex_end",
  "filter_date_start", "filter_date_end", "glosa_mode", "mn_balance", "us_balance",
)
#if headings != expected { panic("CSV columns do not match the CTANAC05 contract") }
#let index(name) = {
  let positions = headings.enumerate().filter(((i, value)) => value == name)
  if positions.len() != 1 { panic("Expected one CSV column named " + name) }
  positions.first().first()
}
#let type-index = index("record_type")
#let annex-type-index = index("annex_type")
#let annex-index = index("annex")
#let annex-name-index = index("annex_name")
#let account-index = index("account")
#let account-name-index = index("account_name")
#let date-index = index("date")
#let subjournal-index = index("subjournal")
#let voucher-index = index("voucher")
#let cost-center-index = index("cost_center")
#let mn-debit-index = index("mn_debit")
#let mn-credit-index = index("mn_credit")
#let us-debit-index = index("us_debit")
#let us-credit-index = index("us_credit")
#let glosa-index = index("glosa")
#let mn-balance-index = index("mn_balance")
#let us-balance-index = index("us_balance")
#let amount-pattern = regex("^[0-9]+[.][0-9]{2}$")
#let balance-pattern = regex("^-?[0-9]+[.][0-9]{2}$")
#let date-pattern = regex("^[0-9]{4}-(0[1-9]|1[0-2])-[0-3][0-9]$")
#let criteria = none
#let groups = ()
#for row in rows.slice(1) {
  if row.len() != headings.len() { panic("CSV row has the wrong number of columns") }
  let kind = row.at(type-index)
  if kind == "criteria" {
    if criteria != none or groups.len() > 0 { panic("Invalid CTANAC05 criteria position") }
    if row.at(1) != "partial" { panic("CTANAC05 must be marked partial") }
    criteria = row
  } else if kind == "detail" {
    if criteria == none or row.at(1) != "partial" { panic("Missing or invalid CTANAC05 criteria") }
    if row.at(annex-type-index) != criteria.at(index("filter_annex_type")) {
      panic("Movement annex type does not match the selected type")
    }
    if row.at(annex-index) == "" or row.at(annex-name-index) == "" {
      panic("Movement is missing its annex key")
    }
    if row.at(account-index) == "" or row.at(account-name-index) == "" {
      panic("Movement is missing its account key")
    }
    if row.at(date-index).match(date-pattern) == none { panic("Invalid voucher date") }
    if row.at(subjournal-index) == "" or row.at(voucher-index) == "" {
      panic("Movement is missing its voucher key")
    }
    let amounts = (
      row.at(mn-debit-index), row.at(mn-credit-index),
      row.at(us-debit-index), row.at(us-credit-index),
    )
    if amounts.filter(value => value != "").len() != 1 {
      panic("Movement must contain one native-currency debit or credit")
    }
    for amount in amounts.filter(value => value != "") {
      if amount.match(amount-pattern) == none { panic("Invalid movement amount") }
    }
    for balance in (row.at(mn-balance-index), row.at(us-balance-index)) {
      if balance.match(balance-pattern) == none { panic("Invalid running balance") }
    }
    if groups.len() == 0 or groups.last().annex != row.at(annex-index) {
      groups.push((
        annex: row.at(annex-index),
        annex_name: row.at(annex-name-index),
        entries: ((kind: "detail", row: row),),
        totals: none,
      ))
    } else {
      groups.last().entries.push((kind: "detail", row: row))
    }
  } else if kind == "account_total" {
    if criteria == none or groups.len() == 0 or row.at(1) != "partial" {
      panic("Invalid account total")
    }
    if groups.last().annex != row.at(annex-index) or row.at(account-index) == "" {
      panic("Account total does not match its details")
    }
    for amount in (
      row.at(mn-debit-index), row.at(mn-credit-index),
      row.at(us-debit-index), row.at(us-credit-index),
    ) {
      if amount.match(amount-pattern) == none { panic("Invalid account total amount") }
    }
    for balance in (row.at(mn-balance-index), row.at(us-balance-index)) {
      if balance.match(balance-pattern) == none { panic("Invalid account balance") }
    }
    groups.last().entries.push((kind: "account_total", row: row))
  } else if kind == "annex_total" {
    if criteria == none or groups.len() == 0 or row.at(1) != "partial" {
      panic("Invalid annex total")
    }
    if groups.last().annex != row.at(annex-index) or groups.last().totals != none {
      panic("Annex total does not match its movements")
    }
    for amount in (
      row.at(mn-debit-index), row.at(mn-credit-index),
      row.at(us-debit-index), row.at(us-credit-index),
    ) {
      if amount.match(amount-pattern) == none { panic("Invalid annex total amount") }
    }
    for balance in (row.at(mn-balance-index), row.at(us-balance-index)) {
      if balance.match(balance-pattern) == none { panic("Invalid annex balance") }
    }
    groups.last().totals = row
  } else {
    panic("Invalid record type " + kind)
  }
}
#if criteria == none { panic("Missing CTANAC05 criteria") }
#if criteria.at(index("glosa_mode")) != "principal" and criteria.at(index("glosa_mode")) != "movimiento" {
  panic("Invalid glosa mode")
}
#if criteria.at(index("filter_date_start")).match(date-pattern) == none or criteria.at(index("filter_date_end")).match(date-pattern) == none {
  panic("Invalid selected date range")
}
#if groups.any(group => group.totals == none) { panic("An annex is missing its total") }
#let date-start = criteria.at(index("filter_date_start"))
#let date-end = criteria.at(index("filter_date_end"))
#let annex-type = criteria.at(index("filter_annex_type"))
#let glosa-mode = criteria.at(index("glosa_mode"))
#let columns = (1.7fr, 0.75in, 0.65in, 0.7in, 1.8fr, 0.7in, 0.7in, 0.75in, 0.7in, 0.7in, 0.75in)
#let alignment = (left, left, left, left, left, right, right, right, right, right, right)
#let render-entry(entry) = {
  let row = entry.row
  if entry.kind == "detail" {
    (
      row.at(account-index) + " " + row.at(account-name-index),
      row.at(date-index),
      row.at(subjournal-index) + "-" + row.at(voucher-index),
      row.at(cost-center-index),
      row.at(glosa-index),
      row.at(mn-debit-index),
      row.at(mn-credit-index),
      row.at(mn-balance-index),
      row.at(us-debit-index),
      row.at(us-credit-index),
      row.at(us-balance-index),
    )
  } else {
    (
      "Account totals · " + row.at(account-index) + " " + row.at(account-name-index),
      "", "", "", "",
      row.at(mn-debit-index),
      row.at(mn-credit-index),
      row.at(mn-balance-index),
      row.at(us-debit-index),
      row.at(us-credit-index),
      row.at(us-balance-index),
    )
  }
}
#set document(title: "Estado de cuenta por anexo con cuentas automáticas · CTANAC05", author: "Contable")
#set page(paper: "a4", flipped: true, numbering: "1", margin: (x: 0.8cm, y: 1cm))
#set text(size: 8pt)
#align(center)[#text(size: 15pt, weight: "bold")[Estado de cuenta por anexo con cuentas automáticas · CTANAC05]]
#align(center)[Anexo #annex-type · Voucher dates: #date-start through #date-end · Glosa: #glosa-mode]
#align(center)[MN and US amounts remain separate]
#v(5pt)
#text(size: 7pt)[The recovered handler groups by annex and account, then orders voucher dates. Running balances start at zero in the selected date range and add debits or subtract credits. Only chart accounts referenced by fixed debit or credit destinations are included. Exact printed parity remains unverified.]
#v(7pt)
#if groups.len() == 0 {
  align(center)[No annex movements matched the selected filters.]
} else {
  for group in groups {
    v(7pt)
    text(size: 10pt, weight: "bold")[#group.annex · #group.annex_name]
    v(2pt)
    table(
      columns: columns,
      align: alignment,
      stroke: none,
      inset: (x: 2pt, y: 2pt),
      table.header(repeat: true,
        [*Account*], [*Date*], [*Voucher*], [*Cost center*], [*Glosa*],
        [*MN debit*], [*MN credit*], [*MN balance*],
        [*US debit*], [*US credit*], [*US balance*],
      ),
      ..group.entries.map(render-entry).flatten(),
    )
    v(2pt)
    let total = group.totals
    table(
      columns: columns,
      align: alignment,
      stroke: none,
      inset: (x: 2pt, y: 1pt),
      [*Annex totals*], [], [], [], [],
      [*#total.at(mn-debit-index)*], [*#total.at(mn-credit-index)*], [*#total.at(mn-balance-index)*],
      [*#total.at(us-debit-index)*], [*#total.at(us-credit-index)*], [*#total.at(us-balance-index)*],
    )
  }
}
