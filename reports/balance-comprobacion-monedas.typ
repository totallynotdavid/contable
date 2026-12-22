#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/balances.csv") }
#let month = sys.inputs.at("month", default: none)
#if month == none or month.match(regex("^[0-9]{4}-(0[1-9]|1[0-2])$")) == none {
  panic("Invalid month; expected YYYY-MM")
}
#let spacing = sys.inputs.at("spacing", default: "1")
#if spacing not in ("1", "2") { panic("Invalid spacing; expected 1 or 2 lines") }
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
#let mn-debit-balance = index("mn_debit_balance")
#let mn-credit-balance = index("mn_credit_balance")
#let us-debit-balance = index("us_debit_balance")
#let us-credit-balance = index("us_credit_balance")
#let exchange-rate-columns = headings.enumerate().filter(((i, value)) => value == "exchange_rate")
#if exchange-rate-columns.len() > 1 { panic("CSV has more than one exchange_rate column") }
#let show-exchange-rate = exchange-rate-columns.len() == 1
#let exchange-rate = if show-exchange-rate { exchange-rate-columns.first().first() } else { 0 }
#let account-pattern = regex("^[0-9]{1,8}$")
#let amount-pattern = regex("^-?[0-9]+[.][0-9]{2}$")
#let rate-pattern = regex("^-?[0-9]+[.][0-9]{4}$")
#let entries = rows.slice(1).map(row => {
  if row.len() != headings.len() { panic("CSV row has the wrong number of columns") }
  if row.at(account).match(account-pattern) == none { panic("Invalid account code") }
  if row.at(name) == "" or row.at(account-type) == "" {
    panic("Account name and type are required")
  }
  for amount in (mn-debit-balance, mn-credit-balance, us-debit-balance, us-credit-balance) {
    if row.at(amount).match(amount-pattern) == none { panic("Invalid balance amount") }
  }
  if show-exchange-rate and row.at(exchange-rate) != "" and row.at(exchange-rate).match(rate-pattern) == none {
    panic("Invalid exchange rate")
  }
  row
})
#let extra-column = if show-exchange-rate { (0.72in,) } else { () }
#let extra-alignment = if show-exchange-rate { (right,) } else { () }
#let extra-heading = if show-exchange-rate { ([*Tipo de cambio*],) } else { () }
#let extra-cell(row) = if show-exchange-rate { (row.at(exchange-rate),) } else { () }
#let row-inset = if spacing == "2" { 6pt } else { 3pt }
#set document(title: "Saldos en dólares y moneda nacional")
#set page(paper: "a4", numbering: "1", flipped: true, margin: (x: 1.2cm, y: 1.5cm))
#set text(size: 8pt)
#align(center)[#text(size: 15pt, weight: "bold")[Saldos en dólares y moneda nacional]]
#align(center)[Período consolidado: #month]
#align(center)[Espaciado: #spacing]
#align(center)[Los saldos se muestran en la moneda de registro de cada cuenta.]
#v(8pt)
#if entries.len() == 0 {
  align(center)[No hay movimientos para el período y los filtros indicados.]
} else {
  table(
    columns: (0.9in, 2.3fr, 0.5in, 1fr, 1fr, 1fr, 1fr, ..extra-column),
    align: (left, left, center, right, right, right, right, ..extra-alignment),
    stroke: none,
    inset: (x: 4pt, y: row-inset),
    table.header(
      repeat: true,
      [*Cuenta*],
      [*Descripción*],
      [*Tipo*],
      [*Saldo MN debe*],
      [*Saldo MN haber*],
      [*Saldo US debe*],
      [*Saldo US haber*],
      ..extra-heading,
    ),
    ..entries.map(row => (
      row.at(account),
      row.at(name),
      row.at(account-type),
      row.at(mn-debit-balance),
      row.at(mn-credit-balance),
      row.at(us-debit-balance),
      row.at(us-credit-balance),
      ..extra-cell(row),
    )).flatten(),
  )
}
#v(6pt)
#align(left)[#text(size: 8pt, weight: "bold")[Aviso: la paridad de cálculos y presentación con CONCAR no está verificada.]]
