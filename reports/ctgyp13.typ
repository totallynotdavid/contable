#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/ctgyp13.csv") }
#let rows = csv(source)
#if rows.len() < 2 { panic("CTGYP13 CSV needs a header and metadata row") }
#let headings = rows.first()
#let expected-headings = ("record_type", "scope", "month", "currency", "statement", "format_variant", "columns", "line_code", "line_name", "format_table", "cost_center", "cost_center_name", "format_code", "format_name", "account", "account_name", "type", "month_debit", "month_credit", "accumulated_debit", "accumulated_credit")
#if headings != expected-headings { panic("CSV columns do not match the CTGYP13 workpaper") }
#let meta = rows.at(1)
#if meta.len() != headings.len() or meta.at(0) != "meta" { panic("CTGYP13 CSV needs one metadata row") }
#if meta.at(1) != "partial" { panic("CTGYP13 scope must be partial") }
#let month-pattern = regex("^[0-9]{4}-(0[1-9]|1[0-2])$")
#if meta.at(2).match(month-pattern) == none { panic("Invalid month; expected YYYY-MM") }
#let currency = meta.at(3)
#if currency != "MN" and currency != "US" { panic("Currency must be MN or US") }
#let statement = meta.at(4)
#if statement != "funcion" and statement != "naturaleza" { panic("statement must be funcion or naturaleza") }
#let variant = meta.at(5)
#if variant != "estandar" and variant != "alternativo" { panic("format must be estandar or alternativo") }
#let columns-choice = meta.at(6)
#if columns-choice != "mes" and columns-choice != "acumulado" and columns-choice != "ambos" { panic("columns must be mes, acumulado, or ambos") }
#let line-code = meta.at(7)
#if line-code.match(regex("^[0-9]{2}$")) == none { panic("Invalid two-digit line code") }
#let line-name = meta.at(8)
#let format-table = meta.at(9)
#let expected-table = if statement == "funcion" { if variant == "estandar" { "11" } else { "21" } } else { if variant == "estandar" { "13" } else { "23" } }
#if format-table != expected-table { panic("CSV contains a different P&L format table") }
#let amount-pattern = regex("^-?[0-9]+[.][0-9]{2}$")
#let account-pattern = regex("^[A-Za-z0-9]{1,8}$")
#let center-pattern = regex("^[A-Za-z0-9]{1,6}$")
#let entries = rows.slice(2).map(row => {
  if row.len() != headings.len() { panic("CSV row has the wrong number of columns") }
  if row.at(0) != "detail" { panic("Unexpected CTGYP13 record type") }
  if row.at(10).match(center-pattern) == none { panic("Invalid cost center code") }
  if row.at(11) == "" { panic("Cost center name is required") }
  if row.at(12) == "" or row.at(13) == "" { panic("P&L format code and name are required") }
  if row.at(14).match(account-pattern) == none { panic("Invalid account code") }
  if row.at(15) == "" { panic("Account name is required") }
  for amount in row.slice(17) {
    if amount.match(amount-pattern) == none { panic("Invalid amount " + amount) }
  }
  row
})
#let statement-label = if statement == "funcion" { "Función" } else { "Naturaleza" }
#let variant-label = if variant == "estandar" { "Estándar" } else { "Alternativo" }
#let display(value) = if value == "" { "–" } else { value }
#let amount-labels = if columns-choice == "mes" { ("Mes · Debe", "Mes · Haber") } else if columns-choice == "acumulado" { ("Acumulado · Debe", "Acumulado · Haber") } else { ("Mes · Debe", "Mes · Haber", "Acumulado · Debe", "Acumulado · Haber") }
#let amount-columns = range(amount-labels.len()).map(_ => 0.78in)
#let amount-values(row) = if columns-choice == "mes" { (row.at(17), row.at(18)) } else if columns-choice == "acumulado" { (row.at(19), row.at(20)) } else { (row.at(17), row.at(18), row.at(19), row.at(20)) }
#set document(title: "Ganancias y pérdidas por línea de centro de costo")
#set page(paper: "a3", flipped: true, numbering: "1", margin: (x: 0.8cm, y: 1cm))
#set text(size: 7pt)
#align(center)[#text(size: 15pt, weight: "bold")[Ganancias y pérdidas por línea de centro de costo · CTGYP13]]
#align(center)[#meta.at(2) · Moneda: #currency · #statement-label · #variant-label · Línea #line-code #if line-name != "" { [· #line-name] }]
#v(5pt)
#if entries.len() == 0 {
  align(center)[No hay movimientos de cuentas con centro de costo para la línea seleccionada.]
} else {
  table(
    columns: (0.55in, 1fr, 0.5in, 0.8fr, 0.55in, 1.2fr, ..amount-columns),
    align: (left, left, left, left, left, left, ..range(amount-labels.len()).map(_ => right)),
    stroke: none,
    inset: (x: 2pt, y: 2.5pt),
    table.header(repeat: true, [*Centro*], [*Descripción centro*], [*Rubro*], [*Descripción rubro*], [*Cuenta*], [*Descripción cuenta*], ..amount-labels.map(label => [*#label*])),
    ..entries.map(row => {
      let fixed = (row.at(10), row.at(11), row.at(12), row.at(13), row.at(14), row.at(15))
      fixed + amount-values(row)
    }).flatten(),
  )
}
#v(5pt)
#text(size: 7pt)[Trabajo parcial: se conservan los movimientos de debe y haber por cuenta y centro. El neto por rubro, las reglas de saldo inicial, la selección completa de cuentas y la paridad de cálculo y presentación con CONCAR no están verificados.]
