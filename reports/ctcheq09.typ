#let source = sys.inputs.at("data", default: none)
#if source == none { panic("Provide --input data=/path/to/ctcheq09.csv") }
#let rows = csv(source)
#if rows.len() == 0 { panic("The CSV is empty") }
#let headings = rows.first()
#let index(name) = {
  let positions = headings.enumerate().filter(((i, value)) => value == name)
  if positions.len() != 1 { panic("Expected one CSV column named " + name) }
  positions.first().first()
}
#let record-type = index("record_type")
#let annex-type = index("annex_type")
#let annex-code = index("annex_code")
#let annex-name = index("annex_name")
#let cheque-date = index("cheque_date")
#let cheque-number = index("cheque_number")
#let subjournal = index("subjournal")
#let voucher = index("voucher")
#let payee-name = index("payee_name")
#let concept = index("concept")
#let amount-us = index("amount_us")
#let amount-mn = index("amount_mn")
#let cheque-count = index("cheque_count")
#let filter-date-start = index("filter_date_start")
#let filter-date-end = index("filter_date_end")
#let filter-annex-start-type = index("filter_annex_start_type")
#let filter-annex-start-code = index("filter_annex_start_code")
#let filter-annex-end-type = index("filter_annex_end_type")
#let filter-annex-end-code = index("filter_annex_end_code")
#let filter-state-excluded = index("filter_state_excluded")
#let date-pattern = regex("^[0-9]{4}-[0-9]{2}-[0-9]{2}$")
#let amount-pattern = regex("^-?[0-9]+\\.[0-9]{2}$")
#let criteria = none
#let details = ()
#let annex-totals = ()
#let grand-total = none
#let annex-order = ()
#let seen-annexes = (:)
#for row in rows.slice(1) {
  if row.len() != headings.len() { panic("CSV row has the wrong number of columns") }
  let kind = row.at(record-type)
  if kind == "criteria" {
    if criteria != none { panic("Duplicate report criteria") }
    criteria = row
  } else if kind == "cheque" {
    if row.at(annex-code) == "" or row.at(annex-name) == "" or row.at(cheque-number) == "" {
      panic("Cheque is missing its annex, payee, or number")
    }
    if row.at(cheque-date).match(date-pattern) == none {
      panic("Invalid cheque date " + row.at(cheque-date))
    }
    for value in (row.at(amount-us), row.at(amount-mn)) {
      if value.match(amount-pattern) == none { panic("Invalid cheque amount " + value) }
    }
    details.push(row)
    let key = row.at(annex-type) + "\u{1f}" + row.at(annex-code)
    if key not in seen-annexes {
      seen-annexes.insert(key, true)
      annex-order.push(key)
    }
  } else if kind == "annex_total" {
    annex-totals.push(row)
  } else if kind == "grand_total" {
    if grand-total != none { panic("Duplicate grand total") }
    grand-total = row
  } else {
    panic("Invalid record type " + kind)
  }
}
if criteria == none { panic("Missing report criteria") }
if grand-total == none { panic("Missing grand total") }
for value in (criteria.at(filter-date-start), criteria.at(filter-date-end)) {
  if value.match(date-pattern) == none { panic("Invalid filter date " + value) }
}
if criteria.at(filter-date-start) > criteria.at(filter-date-end) {
  panic("Invalid filter date range")
}
if criteria.at(filter-annex-start-code) == "" or criteria.at(filter-annex-end-code) == "" {
  panic("Missing annex range endpoint")
}
if criteria.at(filter-state-excluded) != "EA" { panic("Invalid excluded cheque state") }
#set document(title: "CTCHEQ09 cheque payments by creditor")
#set page(paper: "a4", numbering: "1", margin: (x: 1.4cm, y: 1.2cm))
#set text(size: 9pt)
#align(center)[#text(size: 15pt, weight: "bold")[Reporte de Cheques por Acreedor]]
#align(center)[Cheques girados entre #criteria.at(filter-date-start) y #criteria.at(filter-date-end)]
#align(center)[Anexos #criteria.at(filter-annex-start-type) / #criteria.at(filter-annex-start-code) a #criteria.at(filter-annex-end-type) / #criteria.at(filter-annex-end-code)]
#align(center)[*Paridad parcial: la exclusión E/A viene del código recuperado; la presentación exacta no está verificada.*]
#v(8pt)
#if details.len() == 0 {
  align(center)[No cheques matched the selected filters.]
} else {
  for key in annex-order {
    let entries = details.filter(row => row.at(annex-type) + "\u{1f}" + row.at(annex-code) == key)
    let total = annex-totals.filter(row => row.at(annex-type) + "\u{1f}" + row.at(annex-code) == key).first()
    let first = entries.first()
    v(8pt)
    text(size: 11pt, weight: "bold")[#first.at(annex-type) · #first.at(annex-code) · #first.at(annex-name)]
    v(3pt)
    table(
      columns: (0.75in, 0.65in, 0.42in, 0.62in, 1fr, 0.72in, 0.72in),
      align: (left, left, left, left, left, right, right),
      inset: (x: 3pt, y: 2pt),
      stroke: none,
      table.header(
        repeat: true,
        [*Date*], [*Cheque*], [*Book*], [*Voucher*], [*Payee / concept*], [*US dollars*], [*MN*],
      ),
      ..entries.map(row => (
        row.at(cheque-date),
        row.at(cheque-number),
        row.at(subjournal),
        row.at(voucher),
        row.at(payee-name) + " / " + row.at(concept),
        row.at(amount-us),
        row.at(amount-mn),
      )).flatten(),
      table.hline(),
      ..(
        "",
        "",
        "",
        "",
        "Total · " + total.at(cheque-count) + " cheques",
        total.at(amount-us),
        total.at(amount-mn),
      ),
    )
  }
  v(12pt)
  text(size: 11pt, weight: "bold")[Grand total · #grand-total.at(cheque-count) cheques]
  table(
    columns: (1fr, 1fr),
    align: (right, right),
    inset: (x: 3pt, y: 2pt),
    stroke: none,
    table.header(repeat: true, [*US dollars*], [*MN*]),
    ..(grand-total.at(amount-us), grand-total.at(amount-mn)),
  )
}
