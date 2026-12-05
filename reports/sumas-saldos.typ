#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/workpaper.csv") }
#let month = sys.inputs.at("month", default: none)
#if month == none or month.match(regex("^[0-9]{4}-(0[1-9]|1[0-2])$")) == none {
  panic("Invalid month; expected YYYY-MM")
}
#let currency = sys.inputs.at("currency", default: none)
#if currency != "MN" and currency != "US" { panic("Currency must be MN or US") }
#let include-order = sys.inputs.at("include-order", default: none)
#if include-order != "S" and include-order != "N" { panic("include-order must be S or N") }
#let level = sys.inputs.at("level", default: none)
#if level != "registral" and level != "2" and level != "3" and level != "4" {
  panic("level must be registral, 2, 3, or 4")
}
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
#let balance-format = index("balance_sheet_format")
#let function-format = index("income_function_format")
#let nature-format = index("income_nature_format")
#let cost-format = index("cost_format")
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
    if row.at(amount).match(amount-pattern) == none { panic("Invalid amount") }
  }
  row
})
#let display(value) = if value == "" { "–" } else { value }
#let level-title = if level == "registral" { "Cuenta registral" } else { "Nivel " + level + " dígitos" }
#set document(title: "Sumas y saldos")
#set page(paper: "a4", numbering: "1", flipped: true, margin: (x: 1.1cm, y: 1.3cm))
#set text(size: 7pt)
#align(center)[#text(size: 15pt, weight: "bold")[Sumas y saldos · #level-title]]
#align(center)[Período consolidado: #month · Moneda: #currency]
#align(center)[Cuentas de orden: #if include-order == "S" { "incluidas" } else { "excluidas" }]
#v(8pt)
#if entries.len() == 0 {
  align(center)[No hay movimientos para el período y los filtros indicados.]
} else {
  table(
    columns: (0.7in, 1.8fr, 0.4in, 0.65in, 0.65in, 0.65in, 0.55in, 0.4in, 0.8in, 0.8in, 0.8in, 0.8in),
    align: (left, left, center, center, center, center, center, center, right, right, right, right),
    stroke: none,
    inset: (x: 3pt, y: 3pt),
    table.header(
      repeat: true,
      [*Cuenta*], [*Descripción*], [*Tipo*], [*Balance*], [*Función*], [*Naturaleza*], [*Costo*], [*Moneda*], [*Debe*], [*Haber*], [*Saldo debe*], [*Saldo haber*],
    ),
    ..entries.map(row => (
      row.at(account),
      row.at(name),
      row.at(account-type),
      display(row.at(balance-format)),
      display(row.at(function-format)),
      display(row.at(nature-format)),
      display(row.at(cost-format)),
      row.at(row-currency),
      row.at(debit),
      row.at(credit),
      row.at(debit-balance),
      row.at(credit-balance),
    )).flatten(),
  )
}
