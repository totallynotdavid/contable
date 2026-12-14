#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/ctgyp70.csv") }
#let rows = csv(source)
#if rows.len() < 2 { panic("CTGYP70 CSV needs a header and metadata row") }
#let headings = rows.first()
#let expected = ("record_type", "scope", "initial_month", "final_month", "period", "currency", "report_title", "statement", "format_variant", "format_table", "center_mode", "center_initial", "center_final", "columns", "order", "cost_center", "cost_center_name", "format_code", "format_name", "account", "account_name", "type", "debit", "credit")
#if headings != expected { panic("CSV columns do not match the CTGYP70 workpaper") }
#let meta = rows.at(1)
#if meta.len() != headings.len() or meta.at(0) != "meta" { panic("CTGYP70 CSV needs one metadata row") }
#if meta.at(1) != "partial" { panic("CTGYP70 scope must be partial") }
#let month-pattern = regex("^[0-9]{4}-(0[1-9]|1[0-2])$")
#if meta.at(2).match(month-pattern) == none or meta.at(3).match(month-pattern) == none { panic("Invalid month range; expected YYYY-MM") }
#let currency = meta.at(5)
#if currency != "MN" and currency != "US" { panic("Currency must be MN or US") }
#let statement = meta.at(7)
#if statement != "funcion" and statement != "naturaleza" { panic("statement must be funcion or naturaleza") }
#let variant = meta.at(8)
#if variant != "estandar" and variant != "alternativo" { panic("format must be estandar or alternativo") }
#let format-table = meta.at(9)
#let expected-table = if statement == "funcion" { if variant == "estandar" { "11" } else { "21" } } else { if variant == "estandar" { "13" } else { "23" } }
#if format-table != expected-table { panic("CSV contains a different P&L format table") }
#if meta.at(10) != "centro" { panic("Only cost-center grouping is supported") }
#if meta.at(13) != "mensual" and meta.at(13) != "acumulado" { panic("columns must be mensual or acumulado") }
#if meta.at(14) != "centro-cuenta" and meta.at(14) != "cuenta-centro" { panic("Invalid output order") }
#let amount-pattern = regex("^-?[0-9]+[.][0-9]{2}$")
#let account-pattern = regex("^[A-Za-z0-9]{1,8}$")
#let center-pattern = regex("^[A-Za-z0-9]{1,6}$")
#let entries = rows.slice(2).map(row => {
  if row.len() != headings.len() { panic("CSV row has the wrong number of columns") }
  if row.at(0) != "detail" or row.at(1) != "partial" { panic("Unexpected CTGYP70 record") }
  if row.at(15).match(center-pattern) == none or row.at(16) == "" { panic("Invalid cost center") }
  if row.at(17) == "" or row.at(18) == "" { panic("P&L format code and name are required") }
  if row.at(19).match(account-pattern) == none or row.at(20) == "" { panic("Invalid account") }
  if row.at(22).match(amount-pattern) == none or row.at(23).match(amount-pattern) == none { panic("Invalid debit or credit amount") }
  row
})
#let statement-label = if statement == "funcion" { "Función" } else { "Naturaleza" }
#let variant-label = if variant == "estandar" { "Estándar" } else { "Alternativo" }
#let column-label = if meta.at(13) == "mensual" { "Mensual" } else { "Acumulado del rango" }
#set document(title: meta.at(6))
#set page(paper: "a3", flipped: true, numbering: "1", margin: (x: 0.8cm, y: 1cm))
#set text(size: 8pt)
#align(center)[#text(size: 15pt, weight: "bold")[#meta.at(6) · CTGYP70]]
#align(center)[#meta.at(2) – #meta.at(3) · #column-label · Moneda: #currency · #statement-label · #variant-label]
#align(center)[Centros #meta.at(11) – #meta.at(12) · Orden: #meta.at(14)]
#v(5pt)
#if entries.len() == 0 {
  align(center)[No hay movimientos para la selección indicada.]
} else {
  table(
    columns: (0.8fr, 0.9fr, 1fr, 1.2fr, 0.8fr, 1.2fr, 0.8fr, 0.8fr),
    align: (left, left, left, left, left, left, right, right),
    stroke: none,
    inset: (x: 3pt, y: 3pt),
    table.header(repeat: true, [*Periodo*], [*Centro*], [*Descripción centro*], [*Formato*], [*Cuenta*], [*Descripción cuenta*], [*Debe*], [*Haber*]),
    ..entries.map(row => (
      row.at(4), row.at(15), row.at(16), row.at(17) + " · " + row.at(18),
      row.at(19), row.at(20), row.at(22), row.at(23),
    )).flatten(),
  )
}
#v(5pt)
#text(size: 7pt)[Trabajo parcial: usa la acumulación nativa de resultados por centro y cuenta. La agrupación por título de centro, las reglas exactas de selección, los signos y el formato impreso de CONCAR no están verificados.]
