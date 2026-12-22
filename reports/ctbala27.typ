#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/comparison.csv") }
#let current-month = sys.inputs.at("current_month", default: none)
#if current-month == none or current-month.match(regex("^[0-9]{4}-(0[1-9]|1[0-2])$")) == none {
  panic("Invalid current month; expected YYYY-MM")
}
#let previous-month = sys.inputs.at("previous_month", default: none)
#if previous-month == none or previous-month.match(regex("^[0-9]{4}-(0[1-9]|1[0-2])$")) == none {
  panic("Invalid previous month; expected YYYY-MM")
}
#let third-month = sys.inputs.at("third_month", default: "")
#if third-month != "" and third-month.match(regex("^[0-9]{4}-(0[1-9]|1[0-2])$")) == none {
  panic("Invalid third month; expected YYYY-MM")
}
#let currency = sys.inputs.at("currency", default: none)
#if currency != "MN" and currency != "US" { panic("Currency must be MN or US") }
#let format-table = sys.inputs.at("table", default: none)
#if format-table != "10" and format-table != "20" { panic("Table must be 10 or 20") }
#let company = sys.inputs.at("company", default: "")
#let rows = csv(source)
#if rows.len() == 0 { panic("The CSV is empty") }
#let headings = rows.first()
#let index(name) = {
  let positions = headings.enumerate().filter(((i, value)) => value == name)
  if positions.len() != 1 { panic("Expected one CSV column named " + name) }
  positions.first().first()
}
#let parity = index("parity")
#let row-table = index("format_table")
#let format-code = index("format_code")
#let format-name = index("format_name")
#let account = index("account")
#let account-name = index("account_name")
#let account-type = index("type")
#let row-currency = index("currency")
#let current-debit = index("current_debit_balance")
#let current-credit = index("current_credit_balance")
#let previous-debit = index("previous_debit_balance")
#let previous-credit = index("previous_credit_balance")
#let third-debit = if third-month == "" { none } else { index("third_debit_balance") }
#let third-credit = if third-month == "" { none } else { index("third_credit_balance") }
#let account-pattern = regex("^[0-9]{1,8}$")
#let amount-pattern = regex("^[0-9]+[.][0-9]{2}$")
#let entries = rows.slice(1).map(row => {
  if row.len() != headings.len() { panic("CSV row has the wrong number of columns") }
  if row.at(parity) != "partial" { panic("CSV row must be marked partial") }
  if row.at(row-table) != format-table { panic("CSV contains a different balance table") }
  if row.at(format-code) == "" { panic("Balance format code is required") }
  if row.at(account).match(account-pattern) == none { panic("Invalid account code") }
  if row.at(account-name) == "" { panic("Account name is required") }
  if row.at(account-type) != "A" and row.at(account-type) != "P" {
    panic("General balance rows must be asset or liability accounts")
  }
  if row.at(row-currency) != currency { panic("CSV contains a different currency than selected") }
  for amount in (row.at(current-debit), row.at(current-credit), row.at(previous-debit), row.at(previous-credit)) {
    if amount != "" and amount.match(amount-pattern) == none { panic("Invalid balance amount " + amount) }
  }
  if third-month != "" {
    for amount in (row.at(third-debit), row.at(third-credit)) {
      if amount != "" and amount.match(amount-pattern) == none { panic("Invalid balance amount " + amount) }
    }
  }
  row
})
#let display(value) = if value == "" { "–" } else { value }
#let format-label = if format-table == "10" { "estándar" } else { "alternativo" }
#let columns = (0.75in, 1.2fr, 0.65in, 1.4fr, 0.35in, 0.85in, 0.85in, 0.85in, 0.85in) + (if third-month == "" { () } else { (0.85in, 0.85in) })
#let alignments = (left, left, left, left, center, right, right, right, right) + (if third-month == "" { () } else { (right, right) })
#let base-headers = (
  [*Rubro*], [*Descripción del rubro*], [*Cuenta*], [*Descripción de la cuenta*], [*Tipo*],
  [*Debe #current-month*], [*Haber #current-month*],
  [*Debe #previous-month*], [*Haber #previous-month*],
)
#let headers = base-headers + (if third-month == "" { () } else { ([*Debe #third-month*], [*Haber #third-month*]) })
#let cells(row) = {
  let base = (
    row.at(format-code), display(row.at(format-name)), row.at(account),
    row.at(account-name), row.at(account-type),
    display(row.at(current-debit)), display(row.at(current-credit)),
    display(row.at(previous-debit)), display(row.at(previous-credit)),
  )
  base + (if third-month == "" { () } else { (display(row.at(third-debit)), display(row.at(third-credit))) })
}
#set document(title: "General anual comparativo")
#set page(paper: "a4", flipped: true, numbering: "1", margin: (x: 0.8cm, y: 1cm))
#set text(size: 8pt)
#if company != "" {
  align(center)[#text(size: 11pt, weight: "bold")[#company]]
}
#align(center)[#text(size: 16pt, weight: "bold")[General anual comparativo]]
#align(center)[Tabla #format-table (#format-label) · Moneda: #currency]
#v(8pt)
#text(size: 7pt, fill: gray)[
  Paridad parcial: comparación de dos o tres períodos sin porcentajes. Los
  modos base cien y valores absolutos/relativos no están implementados. La
  selección heredada de cuentas, los rubros, las fórmulas, los signos y el
  diseño impreso siguen sin verificar.
]
#v(6pt)
#if entries.len() == 0 {
  align(center)[No hay cuentas analíticas asignadas al formato seleccionado.]
} else {
  table(
    columns: columns,
    align: alignments,
    stroke: none,
    inset: (x: 3pt, y: 3pt),
    table.header(repeat: true, ..headers),
    ..entries.map(cells).flatten(),
  )
}
