#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/workpaper.csv") }
#let from = sys.inputs.at("from", default: none)
#let to = sys.inputs.at("to", default: none)
#let month-pattern = regex("^[0-9]{4}-(0[1-9]|1[0-2])$")
#if from == none or from.match(month-pattern) == none { panic("Invalid initial month; expected YYYY-MM") }
#if to == none or to.match(month-pattern) == none { panic("Invalid final month; expected YYYY-MM") }
#if from.slice(0, 4) != to.slice(0, 4) { panic("Initial and final months must be in the same year") }
#if from > to { panic("Initial month must be on or before final month") }
#let currency = sys.inputs.at("currency", default: none)
#if currency != "MN" and currency != "US" { panic("Currency must be MN or US") }
#let company = sys.inputs.at("company", default: "")
#let company-extended = sys.inputs.at("company_extended", default: "")
#let use-extended-company = sys.inputs.at("use_extended_company", default: "N")
#if use-extended-company != "S" and use-extended-company != "N" {
  panic("Invalid company-name option")
}
#if use-extended-company == "S" and company-extended == "" {
  panic("Provide --input company_extended when use_extended_company is S")
}
#let report-company = if use-extended-company == "S" {
  company-extended
} else {
  company
}
#let statement = sys.inputs.at("statement", default: none)
#if statement != "funcion" and statement != "naturaleza" { panic("statement must be funcion or naturaleza") }
#let form = sys.inputs.at("form", default: none)
#if form != "80" and form != "132" { panic("form must be 80 or 132") }
#let first-number = int(from.slice(5, 7))
#let last-number = int(to.slice(5, 7))
#let months = range(first-number, last-number + 1).map(number => {
  let suffix = if number < 10 { "0" + str(number) } else { str(number) }
  from.slice(0, 4) + "-" + suffix
})
#let rows = csv(source)
#if rows.len() == 0 { panic("The CSV is empty") }
#let headings = rows.first()
#let fixed-headings = ("scope", "format_table", "format_code", "format_name", "account", "account_name", "type", "currency")
#let amount-headings = months.map(month => (month + "_debit", month + "_credit")).flatten()
#let expected-headings = fixed-headings + amount-headings
#if headings != expected-headings { panic("CSV columns do not match the selected months") }
#let index(name) = {
  let positions = headings.enumerate().filter(((i, value)) => value == name)
  if positions.len() != 1 { panic("Expected one CSV column named " + name) }
  positions.first().first()
}
#let expected-table = if statement == "funcion" { "11" } else { "13" }
#let amount-pattern = regex("^-?[0-9]+[.][0-9]{2}$")
#let account-pattern = regex("^[0-9]{1,8}$")
#let entries = rows.slice(1).map(row => {
  if row.len() != headings.len() { panic("CSV row has the wrong number of columns") }
  if row.at(0) != "partial" { panic("CTGYP03 scope must be partial") }
  if row.at(1) != expected-table { panic("CSV contains a different statement format") }
  if row.at(2) == "" or row.at(3) == "" { panic("Format code and name are required") }
  if row.at(4).match(account-pattern) == none { panic("Invalid account code") }
  if row.at(5) == "" { panic("Account name is required") }
  if row.at(7) != currency { panic("CSV contains a different currency than selected") }
  for amount in row.slice(8) {
    if amount.match(amount-pattern) == none { panic("Invalid monthly amount " + amount) }
  }
  row
})
#let format-label = if statement == "funcion" { "Función" } else { "Naturaleza" }
#let display(value) = if value == "" { "–" } else { value }
#let render-month-group(group) = {
  let amount-columns = range(group.len() * 2).map(_ => if form == "80" { 0.58in } else { 0.43in })
  let table-columns = (0.55in, 0.9fr, 0.55in, 1.15fr, ..amount-columns)
  let table-align = (left, left, left, left, ..range(group.len() * 2).map(_ => right))
  let header-cells = group.map(month => ([*#month Debe*], [*Haber*])).flatten()
  table(
    columns: table-columns,
    align: table-align,
    stroke: none,
    inset: (x: 2pt, y: 2.5pt),
    table.header(repeat: true, [*Rubro*], [*Descripción rubro*], [*Cuenta*], [*Descripción cuenta*], ..header-cells),
    ..entries.map(row => {
      let fixed = (row.at(2), display(row.at(3)), row.at(4), display(row.at(5)))
      let values = group.map(month => (row.at(index(month + "_debit")), row.at(index(month + "_credit")))).flatten()
      fixed + values
    }).flatten(),
  )
}
#set document(title: "Comparativo de ganancias y pérdidas")
#set page(paper: "a3", flipped: true, numbering: "1", margin: (x: 0.8cm, y: 1cm))
#set text(size: if form == "80" { 7pt } else { 5.5pt })
#if report-company != "" {
  align(center)[#text(size: 11pt, weight: "bold")[#report-company]]
}
#align(center)[#text(size: 15pt, weight: "bold")[Comparativo mensual de ganancias y pérdidas · CTGYP03]]
#align(center)[#from–#to · Moneda: #currency · #format-label · Tabla #expected-table · Formato #form]
#v(5pt)
#if entries.len() == 0 {
  align(center)[No hay movimientos para el período seleccionado.]
} else if form == "80" {
  let first-group = months.slice(0, calc.min(6, months.len()))
  render-month-group(first-group)
  if months.len() > 6 {
    pagebreak()
    render-month-group(months.slice(6))
  }
} else {
  render-month-group(months)
}
#v(5pt)
#text(size: 7pt)[Trabajo parcial: se conservan los importes mensuales de debe y haber por cuenta. Los subtotales, fórmulas de presentación, selección de parámetros y paridad con CONCAR no están verificados.]
