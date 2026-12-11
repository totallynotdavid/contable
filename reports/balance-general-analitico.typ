#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/workpaper.csv") }
#let month = sys.inputs.at("month", default: none)
#if month == none or month.match(regex("^[0-9]{4}-(0[1-9]|1[0-2])$")) == none {
  panic("Invalid month; expected YYYY-MM")
}
#let currency = sys.inputs.at("currency", default: none)
#if currency != "MN" and currency != "US" { panic("Currency must be MN or US") }
#let format-table = sys.inputs.at("table", default: none)
#if format-table != "10" and format-table != "20" { panic("Table must be 10 or 20") }
#let company = sys.inputs.at("company", default: "")
#let company-extended = sys.inputs.at("company_extended", default: "")
#let use-extended-company = sys.inputs.at("use_extended_company", default: "N")
#if use-extended-company != "S" and use-extended-company != "N" {
  panic("Invalid company-name option")
}
#if use-extended-company == "S" and company-extended == "" {
  panic("Provide --input company_extended when use_extended_company is S")
}
#let report-company = if use-extended-company == "S" { company-extended } else { company }
#let rows = csv(source)
#if rows.len() == 0 { panic("The CSV is empty") }
#let headings = rows.first()
#let index(name) = {
  let positions = headings.enumerate().filter(((i, value)) => value == name)
  if positions.len() != 1 { panic("Expected one CSV column named " + name) }
  positions.first().first()
}
#let row-table = index("format_table")
#let format-code = index("format_code")
#let format-name = index("format_name")
#let account = index("account")
#let account-name = index("account_name")
#let account-type = index("type")
#let row-currency = index("currency")
#let debit = index("debit_balance")
#let credit = index("credit_balance")
#let account-pattern = regex("^[0-9]{1,8}$")
#let amount-pattern = regex("^[0-9]+[.][0-9]{2}$")
#let entries = rows.slice(1).map(row => {
  if row.len() != headings.len() { panic("CSV row has the wrong number of columns") }
  if row.at(row-table) != format-table { panic("CSV contains a different balance table") }
  if row.at(format-code) == "" { panic("Balance format code is required") }
  if row.at(account).match(account-pattern) == none { panic("Invalid account code") }
  if row.at(account-name) == "" { panic("Account name is required") }
  if row.at(account-type) != "A" and row.at(account-type) != "P" {
    panic("General balance rows must be asset or liability accounts")
  }
  if row.at(row-currency) != currency { panic("CSV contains a different currency than selected") }
  for amount in (row.at(debit), row.at(credit)) {
    if amount.match(amount-pattern) == none { panic("Invalid balance amount " + amount) }
  }
  row
})
#let display(value) = if value == "" { "–" } else { value }
#let format-label = if format-table == "10" { "estándar" } else { "alternativo" }
#set document(title: "Balance general analítico")
#set page(paper: "a4", flipped: true, numbering: "1", margin: (x: 1cm, y: 1.2cm))
#set text(size: 9pt)
#if report-company != "" {
  align(center)[#text(size: 11pt, weight: "bold")[#report-company]]
}
#align(center)[#text(size: 16pt, weight: "bold")[Balance general analítico]]
#align(center)[Período consolidado: #month · Moneda: #currency · Formato Tabla #format-table (#format-label)]
#v(8pt)
#text(size: 7pt, fill: gray)[
  Paridad parcial: no están verificados la aritmética heredada, la selección
  exacta de cuentas, los subtotales, la presentación de signos ni el diseño de
  impresión.
]
#v(6pt)
#if entries.len() == 0 {
  align(center)[No hay cuentas analíticas asignadas al formato seleccionado.]
} else {
  table(
    columns: (0.8in, 1.3fr, 0.7in, 1.6fr, 0.4in, 0.9in, 0.9in),
    align: (left, left, left, left, center, right, right),
    stroke: none,
    inset: (x: 4pt, y: 3pt),
    table.header(
      repeat: true,
      [*Rubro*], [*Descripción del rubro*], [*Cuenta*], [*Descripción de la cuenta*], [*Tipo*], [*Saldo debe*], [*Saldo haber*],
    ),
    ..entries.map(row => (
      row.at(format-code),
      display(row.at(format-name)),
      row.at(account),
      row.at(account-name),
      row.at(account-type),
      row.at(debit),
      row.at(credit),
    )).flatten(),
  )
}
