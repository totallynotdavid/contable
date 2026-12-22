#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/balances.csv") }
#let month = sys.inputs.at("month", default: none)
#if month == none or month.match(regex("^[0-9]{4}-(0[1-9]|1[0-2])$")) == none {
  panic("Invalid month; expected YYYY-MM")
}
#let currency = sys.inputs.at("currency", default: none)
#if currency != "MN" and currency != "US" { panic("Currency must be MN or US") }
#let company-extended = sys.inputs.at("company_extended", default: "")
#let rows = csv(source)
#if rows.len() == 0 { panic("The CSV is empty") }
#let headings = rows.first()
#let index(name) = {
  let positions = headings.enumerate().filter(((i, value)) => value == name)
  if positions.len() != 1 { panic("Expected one CSV column named " + name) }
  positions.first().first()
}
#let account = index("account")
#let name = index("name")
#let account-type = index("type")
#let row-currency = index("currency")
#let debit = index("debit")
#let credit = index("credit")
#let debit-balance = index("debit_balance")
#let credit-balance = index("credit_balance")
#let account-pattern = regex("^[0-9]{1,8}$")
#let amount-pattern = regex("^-?[0-9]+[.][0-9]{2}$")
#let entries = rows.slice(1).map(row => {
  if row.len() != headings.len() { panic("CSV row has the wrong number of columns") }
  if row.at(account).match(account-pattern) == none { panic("Invalid account code") }
  if row.at(name) == "" or row.at(account-type) == "" { panic("Account name and type are required") }
  if row.at(row-currency) != currency { panic("CSV contains a different currency than selected") }
  for amount in (debit, credit, debit-balance, credit-balance) {
    if row.at(amount).match(amount-pattern) == none { panic("Invalid balance amount") }
  }
  row
})
#let group(code) = code.slice(0, calc.min(2, code.len()))
#let report-rows = entries.enumerate().map(((position, row)) => {
  let prefix = group(row.at(account))
  let previous-prefix = if position == 0 { none } else { group(entries.at(position - 1).at(account)) }
  let detail = (
    row.at(account),
    row.at(name),
    row.at(account-type),
    row.at(row-currency),
    row.at(debit),
    row.at(credit),
    row.at(debit-balance),
    row.at(credit-balance),
  )
  if prefix == previous-prefix {
    detail
  } else {
    (table.cell(colspan: 8, fill: luma(235))[*Cuenta principal: #prefix*], detail)
  }
}).flatten()
#set document(title: "Balance de comprobación a 8 dígitos")
#set page(paper: "a4", numbering: "1", flipped: true, margin: (x: 1.2cm, y: 1.5cm))
#set text(size: 8pt)
#align(center)[#text(size: 15pt, weight: "bold")[Balance de comprobación a 8 dígitos]]
#if company-extended != "" {
  align(center)[#company-extended]
}
#align(center)[Período consolidado: #month · Moneda: #currency]
#align(center)[Detalle agrupado por los dos primeros dígitos de la cuenta.]
#v(8pt)
#if entries.len() == 0 {
  align(center)[No hay movimientos para el período y los filtros indicados.]
} else {
  table(
    columns: (0.9in, 2fr, 0.55in, 0.6in, 1.3in, 1.3in, 1.3in, 1.3in),
    align: (left, left, center, center, right, right, right, right),
    stroke: none,
    inset: (x: 4pt, y: 3pt),
    table.header(
      repeat: true,
      [*Cuenta*], [*Descripción*], [*Tipo*], [*Moneda*], [*Debe*], [*Haber*], [*Saldo debe*], [*Saldo haber*],
    ),
    ..report-rows,
  )
}
#v(6pt)
#align(left)[#text(size: 8pt, weight: "bold")[Aviso: la paridad de cálculos y presentación con CONCAR no está verificada.]]
