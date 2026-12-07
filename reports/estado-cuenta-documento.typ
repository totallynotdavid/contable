#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/estado-cuenta-documento.csv") }
#let rows = csv(source)
#if rows.len() == 0 { panic("The CSV is empty") }
#let headings = rows.first()
#let expected = (
  "record_type", "parity", "date", "subjournal", "voucher", "sequence",
  "account", "account_name", "annex_type", "annex", "annex_name",
  "document_type", "document_type_name", "document_number", "document_date",
  "currency", "debit", "credit", "glosa", "filter_document_type_start",
  "filter_document_number_start", "filter_document_type_end",
  "filter_document_number_end", "filter_account_start", "filter_account_end",
  "filter_annex_start", "filter_annex_end", "filter_date_start",
  "filter_date_end", "glosa_mode", "print_annex", "print_document_totals",
)
#if headings != expected { panic("CSV columns do not match the account statement") }
#let index(name) = {
  let positions = headings.enumerate().filter(((i, value)) => value == name)
  if positions.len() != 1 { panic("Expected one CSV column named " + name) }
  positions.first().first()
}
#let type-index = index("record_type")
#let date-index = index("date")
#let voucher-index = index("voucher")
#let account-index = index("account")
#let account-name-index = index("account_name")
#let annex-index = index("annex")
#let annex-name-index = index("annex_name")
#let document-type-index = index("document_type")
#let document-type-name-index = index("document_type_name")
#let document-number-index = index("document_number")
#let document-date-index = index("document_date")
#let currency-index = index("currency")
#let debit-index = index("debit")
#let credit-index = index("credit")
#let glosa-index = index("glosa")
#let partial-amount = regex("^[0-9]+[.][0-9]{2}$")
#let date-pattern = regex("^[0-9]{4}-(0[1-9]|1[0-2])-[0-3][0-9]$")
#let criteria = none
#let documents = ()
#for row in rows.slice(1) {
  if row.len() != headings.len() { panic("CSV row has the wrong number of columns") }
  let kind = row.at(type-index)
  if kind == "criteria" {
    if criteria != none or documents.len() > 0 { panic("Invalid report criteria position") }
    if row.at(1) != "partial" { panic("Account statement must be marked partial") }
    criteria = row
  } else if kind == "detail" {
    if criteria == none { panic("Report criteria must precede details") }
    if row.at(1) != "partial" { panic("Account statement rows must be marked partial") }
    if row.at(date-index).match(date-pattern) == none { panic("Invalid voucher date") }
    if row.at(voucher-index) == "" or row.at(account-index) == "" or row.at(account-name-index) == "" {
      panic("Movement is missing its voucher key or account")
    }
    if row.at(document-type-index) == "" or row.at(document-type-name-index) == "" or row.at(document-number-index) == "" {
      panic("Movement is missing its document key")
    }
    if row.at(currency-index) != "MN" and row.at(currency-index) != "US" {
      panic("Invalid movement currency")
    }
    let debit = row.at(debit-index)
    let credit = row.at(credit-index)
    if (debit == "") == (credit == "") { panic("Movement must contain one debit or credit amount") }
    if debit != "" and debit.match(partial-amount) == none { panic("Invalid debit amount") }
    if credit != "" and credit.match(partial-amount) == none { panic("Invalid credit amount") }
    if row.at(document-date-index) != "" and row.at(document-date-index).match(date-pattern) == none {
      panic("Invalid document date")
    }
    if documents.len() == 0 or documents.last().document_type != row.at(document-type-index) or documents.last().document_number != row.at(document-number-index) {
      documents.push((
        document_type: row.at(document-type-index),
        document_type_name: row.at(document-type-name-index),
        document_number: row.at(document-number-index),
        details: (row,),
        totals: (),
      ))
    } else {
      documents.last().details.push(row)
    }
  } else if kind == "document_total" {
    if criteria == none or row.at(1) != "partial" { panic("Invalid document total") }
    if criteria.at(index("print_document_totals")) != "S" { panic("Unexpected document total") }
    if documents.len() == 0 or documents.last().document_type != row.at(document-type-index) or documents.last().document_number != row.at(document-number-index) {
      panic("Document total does not match its details")
    }
    if row.at(currency-index) != "MN" and row.at(currency-index) != "US" { panic("Invalid total currency") }
    for amount in (row.at(debit-index), row.at(credit-index)) {
      if amount.match(partial-amount) == none { panic("Invalid document total amount") }
    }
    documents.last().totals.push(row)
  } else {
    panic("Invalid record type " + kind)
  }
}
#if criteria == none { panic("Missing report criteria") }
#if criteria.at(index("glosa_mode")) != "principal" and criteria.at(index("glosa_mode")) != "movimiento" {
  panic("Invalid glosa mode")
}
#if criteria.at(index("print_annex")) != "S" and criteria.at(index("print_annex")) != "N" {
  panic("Invalid print annex option")
}
#if criteria.at(index("print_document_totals")) != "S" and criteria.at(index("print_document_totals")) != "N" {
  panic("Invalid document total option")
}
#if criteria.at(index("filter_date_start")).match(date-pattern) == none or criteria.at(index("filter_date_end")).match(date-pattern) == none {
  panic("Invalid selected date range")
}
#if criteria.at(index("print_document_totals")) == "S" and documents.any(document => document.totals.len() == 0) {
  panic("A document is missing its requested totals")
}
#let show-annex = criteria.at(index("print_annex")) == "S"
#let show-totals = criteria.at(index("print_document_totals")) == "S"
#let document-date-start = criteria.at(index("filter_date_start"))
#let document-date-end = criteria.at(index("filter_date_end"))
#let glosa-mode = criteria.at(index("glosa_mode"))
#set document(title: "Account statement by document")
#set page(paper: "a4", flipped: true, numbering: "1", margin: (x: 0.8cm, y: 1cm))
#set text(size: 8pt)
#align(center)[#text(size: 15pt, weight: "bold")[Account statement by document]]
#align(center)[Voucher dates: #document-date-start through #document-date-end · Glosa: #glosa-mode]
#v(5pt)
#text(size: 7pt)[Partial native workpaper. It includes finalized journal vouchers and keeps each currency separate. The manual does not identify which date field controls the filter; this report uses voucher date.]
#v(7pt)
#if documents.len() == 0 {
  align(center)[No document movements matched the selected filters.]
} else {
  for document in documents {
    v(7pt)
    text(size: 10pt, weight: "bold")[#document.document_type · #document.document_number · #document.document_type_name]
    v(2pt)
    let detail-columns = if show-annex {
      (0.75in, 0.65in, 1.4fr, 1.5fr, 0.8in, 0.6in, 0.8in, 0.8in, 2fr)
    } else {
      (0.75in, 0.65in, 1.4fr, 0.8in, 0.6in, 0.8in, 0.8in, 2fr)
    }
    let detail-header = if show-annex {
      ([*Date*], [*Voucher*], [*Account*], [*Annex*], [*Doc date*], [*Currency*], [*Debit*], [*Credit*], [*Glosa*])
    } else {
      ([*Date*], [*Voucher*], [*Account*], [*Doc date*], [*Currency*], [*Debit*], [*Credit*], [*Glosa*])
    }
    table(
      columns: detail-columns,
      align: if show-annex { (left, left, left, left, left, center, right, right, left) } else { (left, left, left, left, center, right, right, left) },
      stroke: none,
      inset: (x: 2pt, y: 2pt),
      table.header(repeat: true, ..detail-header),
      ..document.details.map(row => if show-annex {
        (
          row.at(date-index),
          row.at(voucher-index),
          row.at(account-index) + " " + row.at(account-name-index),
          row.at(annex-index) + " " + row.at(annex-name-index),
          row.at(document-date-index),
          row.at(currency-index),
          row.at(debit-index),
          row.at(credit-index),
          row.at(glosa-index),
        )
      } else {
        (
          row.at(date-index),
          row.at(voucher-index),
          row.at(account-index) + " " + row.at(account-name-index),
          row.at(document-date-index),
          row.at(currency-index),
          row.at(debit-index),
          row.at(credit-index),
          row.at(glosa-index),
        )
      }).flatten(),
    )
    if show-totals {
      v(2pt)
      text(weight: "bold")[Document totals]
      table(
        columns: (0.8in, 0.8in, 0.8in),
        align: (center, right, right),
        stroke: none,
        inset: (x: 2pt, y: 1pt),
        table.header(repeat: true, [*Currency*], [*Debit*], [*Credit*]),
        ..document.totals.map(row => (row.at(currency-index), row.at(debit-index), row.at(credit-index))).flatten(),
      )
    }
  }
}
