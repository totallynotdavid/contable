#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/ctgyp30.csv") }
#let rows = csv(source)
#if rows.len() < 2 { panic("CTGYP30 CSV needs a header and metadata row") }
#let headings = rows.first()
#let fixed = (
  "record_type", "scope", "initial_period", "final_period", "currency",
  "format_table", "account_digits", "include_acm", "center_mode",
  "center_start", "center_end", "center_level", "center_code",
  "center_name", "format_group", "format_group_name", "format_code",
  "format_name", "account", "account_name", "label",
)
#if headings.len() < fixed.len() + 2 or headings.slice(0, fixed.len()) != fixed {
  panic("CSV columns do not match the CTGYP30 workpaper")
}
#let periods = headings.slice(fixed.len(), headings.len() - 1)
#let period-pattern = regex("^[0-9]{4}(0[1-9]|1[0-2])$")
#if periods.len() == 0 or periods.any(period => period.match(period-pattern) == none) {
  panic("CTGYP30 needs monthly columns in YYYYMM format")
}
#if headings.last() != "total" { panic("CTGYP30 CSV must end with a total column") }
#let meta = rows.at(1)
#if meta.len() != headings.len() or meta.at(0) != "meta" { panic("CTGYP30 CSV needs one metadata row") }
#if meta.at(1) != "partial" { panic("CTGYP30 scope must be partial") }
#if meta.at(2) != periods.first() or meta.at(3) != periods.last() {
  panic("CTGYP30 monthly columns do not match the selected range")
}
#let currency = meta.at(4)
#if currency not in ("MN", "US", "TERMINAL") { panic("Currency must be MN, US, or TERMINAL") }
#let format-table = meta.at(5)
#if format-table not in ("11", "13", "21", "23") { panic("Invalid P&L format table") }
#if meta.at(6) not in ("2", "3", "5", "12") { panic("Invalid account digit count") }
#if meta.at(7) != "ACM" and meta.at(7) != "SIN_ACM" { panic("Invalid ACM selection") }
#if meta.at(8) not in ("all", "center", "title") { panic("Invalid center selection") }
#let amount-pattern = regex("^-?[0-9]+[.][0-9]{2}$")
#let record-types = ("center", "format_group", "format", "detail", "format_total", "group_total", "center_total", "grand_total")
#let entries = rows.slice(2).map(row => {
  if row.len() != headings.len() { panic("CSV row has the wrong number of columns") }
  if row.at(1) != "partial" or row.at(0) not in record-types { panic("Unexpected CTGYP30 record") }
  if row.at(0) in ("detail", "format", "format_total") and row.at(16) == "" {
    panic("CTGYP30 format code is required")
  }
  if row.at(0) == "detail" and row.at(18) == "" { panic("CTGYP30 account code is required") }
  for amount in row.slice(fixed.len()) {
    if amount.match(amount-pattern) == none { panic("Invalid CTGYP30 amount " + amount) }
  }
  row
})
#if entries.len() == 0 { panic("CTGYP30 CSV has no report rows") }
#let month-names = ("Ene", "Feb", "Mar", "Abr", "May", "Jun", "Jul", "Ago", "Set", "Oct", "Nov", "Dic")
#let month-label(period) = month-names.at(int(period.slice(4)) - 1) + " " + period.slice(0, 4)
#let company = sys.inputs.at("company", default: "")
#let description(row) = {
  let kind = row.at(0)
  if kind == "center" {
    strong("Centro " + row.at(12) + if row.at(13) == "" { "" } else { " · " + row.at(13) })
  } else if kind == "format_group" {
    strong(row.at(14) + if row.at(15) == "" { "" } else { " · " + row.at(15) })
  } else if kind == "format" {
    h(0.8em) + "Formato " + row.at(16) + if row.at(17) == "" { ":" } else { " · " + row.at(17) + ":" }
  } else if kind == "detail" {
    h(1.6em) + "Cuenta " + row.at(18) + if row.at(19) == "" { "" } else { " · " + row.at(19) }
  } else {
    row.at(20)
  }
}
#let bold-row(row) = row.at(0) in ("center", "format_group", "format_total", "group_total", "center_total", "grand_total")
#let entries-as-cells = entries.map(row => {
  let strong-row = bold-row(row)
  let title-cell = description(row)
  let title-cell = if strong-row { strong(title-cell) } else { title-cell }
  let amounts = if row.at(0) in ("center", "format_group", "format") {
    range(periods.len() + 1).map(_ => "")
  } else {
    row.slice(fixed.len())
  }
  (title-cell,) + amounts.map(value => if strong-row { strong(value) } else { value })
}).flatten()
#let format-label = if format-table in ("11", "21") { "Función" } else { "Naturaleza" }
#let currency-label = if currency == "TERMINAL" { "Moneda terminal" } else { currency }
#let center-label = if meta.at(8) == "all" {
  "Todos los centros"
} else if meta.at(8) == "center" {
  "Centros " + meta.at(9) + "–" + meta.at(10)
} else {
  "Títulos " + meta.at(9) + "–" + meta.at(10) + " · nivel " + meta.at(11)
}
#set document(title: "Análisis de ganancias y pérdidas · CTGYP30")
#set page(paper: "a3", flipped: true, numbering: "1", margin: (x: 0.8cm, y: 1cm))
#set text(size: 8pt)
#if company != "" { align(center)[#text(size: 11pt, weight: "bold")[#company]] }
#align(center)[#text(size: 15pt, weight: "bold")[Análisis de ganancias y pérdidas · CTGYP30]]
#align(center)[#periods.first()–#periods.last() · Moneda: #currency-label · #format-label · Tabla #format-table]
#align(center)[Cuenta a #meta.at(6) dígitos · ACM: #meta.at(7) · #center-label]
#v(5pt)
#align(center)[
  #layout(size => block(
    width: calc.min(size.width, 6in + 0.68in * (periods.len() + 1)),
    table(
      columns: (2.8fr, ..range(periods.len() + 1).map(_ => 0.68in)),
      align: (left, ..range(periods.len() + 1).map(_ => right)),
      stroke: none,
      inset: (x: 3pt, y: 2.5pt),
      table.header(repeat: true, [*Cuenta o concepto*], ..periods.map(month-label), [*Total*]),
      ..entries-as-cells,
    ),
  ))
]
#v(5pt)
#text(size: 7pt)[Trabajo parcial: el CTCOST y las reglas de agrupación y signo se recuperaron del formulario SQL. La moneda terminal requiere las columnas TE de una exportación SQL; la comparación con datos poblados y la paridad de cálculo y presentación con CONCAR siguen sin verificarse.]
