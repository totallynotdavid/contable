#let source = sys.inputs.at("data", default: none)
#if source == none { panic("Provide --input data=/path/to/balances.csv") }
#let month = sys.inputs.at("month", default: none)
#if month == none { panic("Provide --input month=YYYY-MM") }
#if month.match(regex("^[0-9]{4}-(0[1-9]|1[0-2])$")) == none {
  panic("Invalid month; expected YYYY-MM")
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
#let currency = index("currency")
#let debit = index("debit")
#let credit = index("credit")
#let debit-balance = index("debit_balance")
#let credit-balance = index("credit_balance")
#let amount-pattern = regex("^-?[0-9]+\\.[0-9]{2}$")
#let entries = rows.slice(1).map(row => {
  if row.len() != headings.len() { panic("CSV row has the wrong number of columns") }
  for value in (row.at(account), row.at(name), row.at(account-type), row.at(currency)) {
    if value == "" { panic("CSV row has an empty account, name, type or currency") }
  }
  for value in (row.at(debit), row.at(credit), row.at(debit-balance), row.at(credit-balance)) {
    if value.match(amount-pattern) == none { panic("Invalid amount " + value) }
  }
  row
})
#set document(title: "Balance de comprobación")
#set page(paper: "a4", numbering: "1", flipped: true, margin: (x: 1.2cm, y: 1.5cm))
#set text(size: 8pt)
#align(center)[#text(size: 15pt, weight: "bold")[Balance de comprobación]]
#align(center)[Período consolidado: #month]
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
    ..entries.map(row => (
      row.at(account),
      row.at(name),
      row.at(account-type),
      row.at(currency),
      row.at(debit),
      row.at(credit),
      row.at(debit-balance),
      row.at(credit-balance),
    )).flatten(),
  )
}
