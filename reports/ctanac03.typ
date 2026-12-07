#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/ctanac03.csv") }
#let rows = csv(source)
#if rows.len() == 0 { panic("The CSV is empty") }
#let headings = rows.first()
#let expected = (
  "record_type", "parity", "annex_type", "annex", "annex_name", "account",
  "account_name", "date", "subjournal", "voucher", "sequence", "cost_center",
  "mn_debit", "mn_credit", "us_debit", "us_credit", "glosa",
  "filter_annex_type", "filter_annex_start", "filter_annex_end",
  "filter_date_start", "filter_date_end", "glosa_mode",
)
#let expected_unimoneda = (
  "record_type", "parity", "annex_type", "annex", "annex_name", "account",
  "account_name", "date", "subjournal", "voucher", "sequence", "cost_center",
  "mn_debit", "mn_credit", "us_debit", "us_credit", "glosa",
  "filter_annex_type", "filter_annex_start", "filter_annex_end",
  "filter_date_start", "filter_date_end", "glosa_mode", "filter_currency",
)
#let single_currency = headings == expected_unimoneda
#if headings != expected and not single_currency {
  panic("CSV columns do not match the annex account statement")
}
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
#let currency-index = if single_currency { index("filter_currency") } else { none }
#let partial-amount = regex("^[0-9]+[.][0-9]{2}$")
#let date-pattern = regex("^[0-9]{4}-(0[1-9]|1[0-2])-[0-3][0-9]$")
#let currency-amounts(row, currency) = {
  let all-amounts = (
    row.at(mn-debit-index), row.at(mn-credit-index),
    row.at(us-debit-index), row.at(us-credit-index),
  )
  if currency == "MN" {
    (row.at(mn-debit-index), row.at(mn-credit-index))
  } else if currency == "US" {
    (row.at(us-debit-index), row.at(us-credit-index))
  } else {
    all-amounts
  }
}
#let other-currency-amounts(row, currency) = if currency == "MN" {
  (row.at(us-debit-index), row.at(us-credit-index))
} else if currency == "US" {
  (row.at(mn-debit-index), row.at(mn-credit-index))
} else {
  ()
}
#let criteria = none
#let groups = ()
#for row in rows.slice(1) {
  if row.len() != headings.len() { panic("CSV row has the wrong number of columns") }
  let kind = row.at(type-index)
  if kind == "criteria" {
    if criteria != none or groups.len() > 0 { panic("Invalid CTANAC03 criteria position") }
    if row.at(1) != "partial" { panic("CTANAC03 must be marked partial") }
    criteria = row
  } else if kind == "detail" {
    if criteria == none or row.at(1) != "partial" { panic("Missing or invalid CTANAC03 criteria") }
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
    let selected-currency = if single_currency { criteria.at(currency-index) } else { "" }
    let selected-amounts = currency-amounts(row, selected-currency)
    let other-amounts = other-currency-amounts(row, selected-currency)
    if selected-amounts.filter(value => value != "").len() != 1 or other-amounts.filter(value => value != "").len() != 0 {
      panic("Movement must contain exactly one native-currency debit or credit")
    }
    for amount in selected-amounts.filter(value => value != "") {
      if amount.match(partial-amount) == none { panic("Invalid movement amount") }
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
    let total-currency = if single_currency { criteria.at(currency-index) } else { "" }
    let selected-total-amounts = currency-amounts(row, total-currency)
    let unused-total-amounts = other-currency-amounts(row, total-currency)
    if unused-total-amounts.any(value => value != "") { panic("Unexpected amount in unselected currency") }
    for amount in selected-total-amounts {
      if amount.match(partial-amount) == none { panic("Invalid account total amount") }
    }
    groups.last().entries.push((kind: "account_total", row: row))
  } else if kind == "annex_total" {
    if criteria == none or groups.len() == 0 or row.at(1) != "partial" {
      panic("Invalid annex total")
    }
    if groups.last().annex != row.at(annex-index) or groups.last().totals != none {
      panic("Annex total does not match its movements")
    }
    let total-currency = if single_currency { criteria.at(currency-index) } else { "" }
    let selected-total-amounts = currency-amounts(row, total-currency)
    let unused-total-amounts = other-currency-amounts(row, total-currency)
    if unused-total-amounts.any(value => value != "") { panic("Unexpected amount in unselected currency") }
    for amount in selected-total-amounts {
      if amount.match(partial-amount) == none { panic("Invalid annex total amount") }
    }
    groups.last().totals = row
  } else {
    panic("Invalid record type " + kind)
  }
}
#if criteria == none { panic("Missing CTANAC03 criteria") }
#if criteria.at(index("glosa_mode")) != "principal" and criteria.at(index("glosa_mode")) != "movimiento" {
  panic("Invalid glosa mode")
}
#let output-currency = if single_currency { criteria.at(currency-index) } else { "" }
#if single_currency and output-currency != "MN" and output-currency != "US" {
  panic("Invalid selected currency")
}
#if criteria.at(index("filter_date_start")).match(date-pattern) == none or criteria.at(index("filter_date_end")).match(date-pattern) == none {
  panic("Invalid selected date range")
}
#if groups.any(group => group.totals == none) { panic("An annex is missing its total") }
#let date-start = criteria.at(index("filter_date_start"))
#let date-end = criteria.at(index("filter_date_end"))
#let annex-type = criteria.at(index("filter_annex_type"))
#let glosa-mode = criteria.at(index("glosa_mode"))
#let debit-index = if output-currency == "MN" { mn-debit-index } else { us-debit-index }
#let credit-index = if output-currency == "MN" { mn-credit-index } else { us-credit-index }
#let title = if single_currency {
  "Single-currency account statement"
} else {
  "Account statement by annex and account"
}
#let currency-note = if single_currency {
  "It shows only " + output-currency + " amounts."
} else {
  "It keeps MN and US amounts separate."
}
#let columns = if single_currency {
  (1.7fr, 0.75in, 0.65in, 0.7in, 1.8fr, 0.7in, 0.7in)
} else {
  (1.7fr, 0.75in, 0.65in, 0.7in, 1.8fr, 0.7in, 0.7in, 0.7in, 0.7in)
}
#let alignment = if single_currency {
  (left, left, left, left, left, right, right)
} else {
  (left, left, left, left, left, right, right, right, right)
}
#let render-entry(entry) = {
  let row = entry.row
  if entry.kind == "detail" {
    if single_currency {
      (
        row.at(account-index) + " " + row.at(account-name-index),
        row.at(date-index),
        row.at(subjournal-index) + "-" + row.at(voucher-index),
        row.at(cost-center-index),
        row.at(glosa-index),
        row.at(debit-index),
        row.at(credit-index),
      )
    } else {
      (
        row.at(account-index) + " " + row.at(account-name-index),
        row.at(date-index),
        row.at(subjournal-index) + "-" + row.at(voucher-index),
        row.at(cost-center-index),
        row.at(glosa-index),
        row.at(mn-debit-index),
        row.at(mn-credit-index),
        row.at(us-debit-index),
        row.at(us-credit-index),
      )
    }
  } else {
    if single_currency {
      (
        "Account totals · " + row.at(account-index) + " " + row.at(account-name-index),
        "", "", "", "",
        row.at(debit-index),
        row.at(credit-index),
      )
    } else {
      (
        "Account totals · " + row.at(account-index) + " " + row.at(account-name-index),
        "", "", "", "",
        row.at(mn-debit-index),
        row.at(mn-credit-index),
        row.at(us-debit-index),
        row.at(us-credit-index),
      )
    }
  }
}
#set document(title: title, author: "Contable")
#set page(paper: "a4", flipped: true, numbering: "1", margin: (x: 0.8cm, y: 1cm))
#set text(size: 8pt)
#align(center)[#text(size: 15pt, weight: "bold")[#title · #annex-type]]
#align(center)[Voucher dates: #date-start through #date-end · Glosa: #glosa-mode]
#if single_currency { align(center)[Currency: #output-currency] }
#v(5pt)
#text(size: 7pt)[Partial native workpaper. It includes finalized journal vouchers. #currency-note Voucher date controls the selected range.]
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
      if single_currency {
        table.header(repeat: true,
          [*Account*], [*Date*], [*Voucher*], [*Cost center*], [*Glosa*],
          [*#output-currency debit*], [*#output-currency credit*],
        )
      } else {
        table.header(repeat: true,
          [*Account*], [*Date*], [*Voucher*], [*Cost center*], [*Glosa*],
          [*MN debit*], [*MN credit*], [*US debit*], [*US credit*],
        )
      },
      ..group.entries.map(render-entry).flatten(),
    )
    v(2pt)
    let total = group.totals
    let annex-total-cells = if single_currency {
      (
        [*Annex totals*], [], [], [], [],
        [*#total.at(debit-index)*], [*#total.at(credit-index)*],
      )
    } else {
      (
        [*Annex totals*], [], [], [], [],
        [*#total.at(mn-debit-index)*], [*#total.at(mn-credit-index)*],
        [*#total.at(us-debit-index)*], [*#total.at(us-credit-index)*],
      )
    }
    table(
      columns: columns,
      align: alignment,
      stroke: none,
      inset: (x: 2pt, y: 1pt),
      ..annex-total-cells,
    )
  }
}
