#let source = sys.inputs.at("data", default: none)
#if source == none { panic("Provide --input data=/path/to/balances.csv") }
#let month = sys.inputs.at("month", default: none)
#if month == none { panic("Provide --input month=YYYY-MM") }
#if month.match(regex("^[0-9]{4}-(0[1-9]|1[0-2])$")) == none {
  panic("Invalid month; expected YYYY-MM")
}
#let digits = sys.inputs.at("digits", default: none)
#if digits == none or not (digits in ("2", "3", "4")) {
  panic("Provide --input digits=2|3|4")
}
#let digit-count = int(digits)
#let currency = sys.inputs.at("currency", default: none)
#if currency == none or not (currency in ("MN", "US")) {
  panic("Provide --input currency=MN|US")
}
#let spacing = sys.inputs.at("spacing", default: "1")
#if spacing != "1" and spacing != "2" { panic("Provide --input spacing=1|2") }
#let vertical-inset = if spacing == "1" { 3pt } else { 6pt }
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
#let level = index("level")
#let row-currency = index("currency")
#let debit = index("debit")
#let credit = index("credit")
#let debit-balance = index("debit_balance")
#let credit-balance = index("credit_balance")
#let monthly-fields = ("prior_debit_balance", "prior_credit_balance", "month_debit", "month_credit")
#let monthly = monthly-fields.any(field => field in headings)
#let amount-width = if monthly { 1.05in } else { 1.3in }
#let amount-columns = if monthly {
  monthly-fields.map(index) + (debit-balance, credit-balance)
} else {
  (debit, credit, debit-balance, credit-balance)
}
#let amount-headings = if monthly {
  ([*Deudor*], [*Acreedor*], [*Debe*], [*Haber*], [*Deudor*], [*Acreedor*])
} else {
  ([*Debe*], [*Haber*], [*Saldo debe*], [*Saldo haber*])
}
#let amount-groups = if monthly {
  (
    table.cell(colspan: 3)[],
    table.cell(colspan: 2, align: center)[*Saldo anterior*],
    table.cell(colspan: 2, align: center)[*Movimiento del mes*],
    table.cell(colspan: 2, align: center)[*Saldo actual*],
  )
} else { () }
#let amount-pattern = regex("^-?[0-9]+\\.[0-9]{2}$")
#let entries = rows.slice(1).map(row => {
  if row.len() != headings.len() { panic("CSV row has the wrong number of columns") }
  if row.at(level) != digits or row.at(row-currency) != currency {
    panic("CSV row does not match the selected balance level and currency")
  }
  if row.at(account).len() != digit-count or row.at(name) == "" {
    panic("CSV row has an invalid title account")
  }
  for value in amount-columns.map(column => row.at(column)) {
    if value.match(amount-pattern) == none { panic("Invalid amount " + value) }
  }
  row
})
#set document(title: "Balance de comprobación por nivel")
#set page(paper: "a4", numbering: "1", flipped: true, margin: (x: 1.2cm, y: 1.5cm))
#set text(size: 8pt)
#align(center)[#text(size: 15pt, weight: "bold")[Balance de comprobación por nivel]]
#align(center)[Período consolidado: #month · #digits dígitos · #currency · Espaciado: #spacing]
#v(8pt)
#let parity-limit = if monthly {
  "quedan por verificar la selección SQL y la paginación heredada."
} else {
  "no están verificados la agrupación heredada ni el diseño de impresión."
}
#text(size: 7pt, fill: gray)[Paridad parcial: #parity-limit]
#v(6pt)
#if entries.len() == 0 {
  align(center)[No hay movimientos para el período y la moneda indicados.]
} else {
  table(
    columns: (0.8in, 2fr, 0.5in) + (amount-width,) * amount-columns.len(),
    align: (left, left, center) + (right,) * amount-columns.len(),
    stroke: none,
    inset: (x: 4pt, y: vertical-inset),
    table.header(
      repeat: true,
      ..amount-groups,
      [*Cuenta*], [*Descripción*], [*Moneda*], ..amount-headings,
    ),
    ..entries.map(row => (
      row.at(account),
      row.at(name),
      row.at(row-currency),
      ..amount-columns.map(column => row.at(column)),
    )).flatten(),
    ..if monthly {
      (table.cell(colspan: 3)[*Total*],) + amount-columns.map(column => {
        let total = entries.fold(decimal("0.00"), (sum, row) => sum + decimal(row.at(column)))
        strong(str(total))
      })
    } else { () },
  )
}
