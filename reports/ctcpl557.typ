#let source = sys.inputs.at("data", default: none)
#if source == none { panic("Provide --input data=/path/to/ctcpl557.csv") }
#let rows = csv(source)
#if rows.len() == 0 { panic("The CSV is empty") }
#let headings = rows.first()
#let index(name) = {
  let positions = headings.enumerate().filter(((i, value)) => value == name)
  if positions.len() != 1 { panic("Expected one CSV column named " + name) }
  positions.first().first()
}
#let record-type = index("record_type")
#let book = index("book")
#let period = index("period")
#let currency = index("currency")
#let glosa = index("glosa")
#let include-order = index("include_order_accounts")
#let date = index("date")
#let subjournal = index("subjournal")
#let voucher = index("voucher")
#let line = index("line")
#let account = index("account")
#let account-name = index("account_name")
#let account-type = index("account_type")
#let memo = index("memo")
#let debit = index("debit")
#let credit = index("credit")
#let chart-mode = index("chart_mode")
#let criteria = ()
#let chart-options = ()
#let movements = ()
#let chart-accounts = ()
#for row in rows.slice(1) {
  if row.len() != headings.len() { panic("CSV row has the wrong number of columns") }
  if row.at(record-type) == "criteria" {
    criteria.push(row)
  } else if row.at(record-type) == "chart_option" {
    chart-options.push(row)
  } else if row.at(record-type) == "movement" {
    if row.at(date).len() != 10 or row.at(subjournal) == "" or row.at(voucher) == "" {
      panic("Movement is missing its date or voucher key")
    }
    if row.at(account) == "" or row.at(line) == "" {
      panic("Movement is missing its account or line number")
    }
    movements.push(row)
  } else if row.at(record-type) == "chart_account" {
    chart-accounts.push(row)
  } else {
    panic("Invalid record type " + row.at(record-type))
  }
}
#if criteria.len() == 0 and chart-options.len() == 0 { panic("Missing generation options") }
#let summary = if criteria.len() > 0 { criteria.first() } else { chart-options.first() }
#set document(title: "CTCPL557 electronic book workpaper")
#set page(paper: "a4", margin: (x: 1cm, y: 1.2cm))
#set text(size: 8pt)
#align(center)[#text(size: 15pt, weight: "bold")[CTCPL557 · Electronic book workpaper]]
#align(center)[Period: #summary.at(period) · Currency: #summary.at(currency) · Glosa: #summary.at(glosa) · Order accounts: #summary.at(include-order)]
#v(6pt)
#set text(size: 8pt, fill: red)
#align(center)[Partial workpaper. It does not produce official SUNAT PLE files.]
#set text(size: 8pt, fill: black)
#v(8pt)
#if criteria.len() == 0 {
  [No journal books were selected.]
} else {
  #table(
    columns: (0.7fr, 1fr, 1fr, 1fr),
    inset: (x: 3pt, y: 2pt),
    stroke: none,
    table.header(repeat: true, [*Libro*], [*Período*], [*Moneda*], [*Glosa*]),
    ..criteria.map(row => (row.at(book), row.at(period), row.at(currency), row.at(glosa))).flatten(),
  )
}
#v(10pt)
#heading(level: 2)[Journal rows]
#if movements.len() == 0 {
  [No journal rows matched the selected period and currency.]
} else {
  #table(
    columns: (0.55fr, 0.75fr, 0.5fr, 0.65fr, 1.1fr, 1fr, 0.7fr, 0.7fr),
    align: (left, left, left, left, left, left, right, right),
    inset: (x: 2pt, y: 2pt),
    stroke: none,
    table.header(repeat: true, [*Libro*], [*Fecha*], [*Comp.*], [*Cuenta*], [*Nombre*], [*Glosa*], [*Debe*], [*Haber*]),
    ..movements.map(row => (
      row.at(book), row.at(date), row.at(voucher), row.at(account),
      row.at(account-name), row.at(memo), row.at(debit), row.at(credit),
    )).flatten(),
  )
}
#v(10pt)
#heading(level: 2)[Chart detail files]
#table(
  columns: (0.7fr, 0.8fr, 1.2fr),
  inset: (x: 3pt, y: 2pt),
  stroke: none,
  table.header(repeat: true, [*Formato*], [*Opción*], [*Cuenta rows*]),
  ..chart-options.map(row => (
    row.at(book), row.at(chart-mode),
    str(chart-accounts.filter(account-row => account-row.at(book) == row.at(book)).len()),
  )).flatten(),
)
#if chart-accounts.len() > 0 {
  #v(4pt)
  #table(
    columns: (0.8fr, 1fr, 2fr, 0.8fr),
    inset: (x: 3pt, y: 2pt),
    stroke: none,
    table.header(repeat: true, [*Formato*], [*Cuenta*], [*Nombre*], [*Tipo*]),
    ..chart-accounts.map(row => (row.at(book), row.at(account), row.at(account-name), row.at(account-type))).flatten(),
  )
}
