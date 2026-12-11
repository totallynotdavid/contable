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
#let measure = sys.inputs.at("measure", default: none)
#if measure != "S" and measure != "M" { panic("Measure must be S or M") }
#let form = sys.inputs.at("form", default: none)
#if form != "80" and form != "132" { panic("Form must be 80 or 132") }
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
#let row-measure = index("measure")
#let initial-balance = index("initial_balance")
#let periods = headings.slice(9)
#let period-names = (
  "month_01", "month_02", "month_03", "month_04", "month_05", "month_06",
  "month_07", "month_08", "month_09", "month_10", "month_11", "month_12",
)
#if periods.len() == 0 or periods.len() > 12 { panic("Expected one to twelve monthly columns") }
#for (number, period) in periods.enumerate() {
  if period != period-names.at(number) {
    panic("Monthly columns must run from January through the selected month")
  }
}
#let amount-pattern = regex("^-?[0-9]+[.][0-9]{2}$")
#let account-pattern = regex("^[0-9]{1,8}$")
#let measure-name = if measure == "S" { "saldo_del_mes" } else { "movimiento_mensual" }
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
  if row.at(row-measure) != measure-name { panic("CSV contains a different balance measure") }
  if row.at(initial-balance).match(amount-pattern) == none { panic("Invalid opening balance") }
  for field in periods {
    if row.at(index(field)).match(amount-pattern) == none { panic("Invalid monthly amount") }
  }
  row
})
#let display(value) = if value == "" { "–" } else { value }
#let month-names = ("Ene", "Feb", "Mar", "Abr", "May", "Jun", "Jul", "Ago", "Sep", "Oct", "Nov", "Dic")
#let format-label = if format-table == "10" { "estándar" } else { "alternativo" }
#let measure-label = if measure == "S" { "Saldos al cierre de cada mes" } else { "Movimientos netos del mes" }
#let report-table(month-columns, offset) = table(
  columns: (0.6in, 1fr, 0.55in, 1.3fr, 0.3in, 0.68in, ..month-columns.map(_ => 0.58in)),
  align: (left, left, left, left, center, right, ..month-columns.map(_ => right)),
  stroke: none,
  inset: (x: 2pt, y: 3pt),
  table.header(
    repeat: true,
    [*Rubro*], [*Descripción rubro*], [*Cuenta*], [*Descripción cuenta*], [*Tipo*], [*Saldo inicial*],
    ..month-columns.enumerate().map(((i, _)) => [*#month-names.at(offset + i)*]).flatten(),
  ),
  ..entries.map(row => (
    row.at(format-code),
    display(row.at(format-name)),
    row.at(account),
    row.at(account-name),
    row.at(account-type),
    display(row.at(initial-balance)),
    ..month-columns.map(field => display(row.at(index(field)))),
  )).flatten(),
)
#set document(title: "Balance general hasta doce meses")
#set page(
  paper: if form == "80" { "us-letter" } else { "us-legal" },
  flipped: form == "132",
  margin: (x: 0.45cm, y: 0.65cm),
)
#set text(size: if form == "80" { 8pt } else { 7pt })
#if report-company != "" {
  align(center)[#text(size: 11pt, weight: "bold")[#report-company]]
}
#align(center)[#text(size: 15pt, weight: "bold")[Balance general hasta doce meses]]
#align(center)[Período hasta: #month · Moneda: #currency · Formato Tabla #format-table (#format-label)]
#align(center)[#measure-label · Debe positivo y haber negativo · Formulario #form columnas]
#v(8pt)
#text(size: 7pt, fill: gray)[
  Paridad parcial: los subtotales por formato y la salida impresa heredada no
  están verificados.
]
#v(6pt)
#if entries.len() == 0 {
  align(center)[No hay cuentas con movimientos y formato asignado en el período.]
} else if form == "80" and periods.len() > 6 {
  report-table(periods.slice(0, 6), 0)
  pagebreak()
  align(center)[Balance general · meses julio a #month]
  v(6pt)
  report-table(periods.slice(6), 6)
} else {
  report-table(periods, 0)
}
