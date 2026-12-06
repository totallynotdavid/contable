#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/workpaper.csv") }
#let month = sys.inputs.at("month", default: none)
#if month == none or month.match(regex("^[0-9]{4}-(0[1-9]|1[0-2])$")) == none {
  panic("Invalid month; expected YYYY-MM")
}
#let currency = sys.inputs.at("currency", default: none)
#if currency != "MN" and currency != "US" { panic("Currency must be MN or US") }
#let center-start = sys.inputs.at("center-start", default: none)
#let center-end = sys.inputs.at("center-end", default: none)
#if center-start == none or center-end == none { panic("Provide the selected cost-center range") }
#let subtotal-by = sys.inputs.at("subtotal-by", default: none)
#if subtotal-by != "rubro" and subtotal-by != "cuenta" {
  panic("subtotal-by must be rubro or cuenta")
}
#let rows = csv(source)
#if rows.len() == 0 { panic("The CSV is empty") }
#let headings = rows.first()
#let expected = (
  "row_type", "month", "currency", "subtotal_by", "cost_center", "cost_center_name",
  "cost_format", "cost_format_name", "title_account", "title_name", "account",
  "account_name", "debit", "credit", "scope",
)
#if headings.len() != expected.len() or headings.zip(expected).any(((actual, wanted)) => actual != wanted) {
  panic("CSV columns do not match the CTCOST08 workpaper")
}
#let index(name) = {
  let positions = headings.enumerate().filter(((i, value)) => value == name)
  if positions.len() != 1 { panic("Expected one CSV column named " + name) }
  positions.first().first()
}
#let type-index = index("row_type")
#let month-index = index("month")
#let currency-index = index("currency")
#let subtotal-index = index("subtotal_by")
#let cost-center-index = index("cost_center")
#let format-index = index("cost_format")
#let title-index = index("title_account")
#let account-index = index("account")
#let debit-index = index("debit")
#let credit-index = index("credit")
#let scope-index = index("scope")
#let amount-pattern = regex("^[0-9]+[.][0-9]{2}$")
#let valid-types = ("rubro_subtotal", "title_subtotal", "register_detail", "account_subtotal", "center_total", "general_total")
#let entries = rows.slice(1).map(row => {
  if row.len() != headings.len() { panic("CSV row has the wrong number of columns") }
  if row.at(month-index) != month { panic("CSV contains a different month than selected") }
  if row.at(currency-index) != currency { panic("CSV contains a different currency than selected") }
  if row.at(subtotal-index) != subtotal-by { panic("CSV contains a different subtotal choice") }
  if row.at(scope-index) != "partial" { panic("CTCOST08 workpaper scope must be marked partial") }
  if not (row.at(type-index) in valid-types) { panic("Unknown CTCOST08 row type") }
  let center = row.at(cost-center-index)
  if center != "" {
    if center < center-start or center > center-end {
      panic("CSV contains a cost center outside the selected range")
    }
  }
  if row.at(format-index) == "" and row.at(type-index) == "rubro_subtotal" {
    panic("Rubro subtotal requires a cost format code")
  }
  if row.at(title-index) != "" and row.at(title-index).len() != 2 {
    panic("Title account must contain two digits")
  }
  if row.at(account-index) != "" and row.at(account-index).match(regex("^[0-9]{1,8}$")) == none {
    panic("Invalid account code")
  }
  for amount in (row.at(debit-index), row.at(credit-index)) {
    if amount.match(amount-pattern) == none { panic("Invalid debit or credit amount " + amount) }
  }
  row
})
#let display(value) = if value == "" { "–" } else { value }
#let row-label(kind) = if kind == "rubro_subtotal" {
  "Subtotal rubro"
} else if kind == "title_subtotal" {
  "Título (2 dígitos)"
} else if kind == "register_detail" {
  "Cuenta registral"
} else if kind == "account_subtotal" {
  "Subtotal cuenta"
} else if kind == "center_total" {
  "Total centro"
} else {
  "Total general"
}
#set document(title: "Costos por centro de costo, rubro y cuenta")
#set page(paper: "a4", flipped: true, numbering: "1", margin: (x: 0.7cm, y: 0.9cm))
#set text(size: 8pt)
#align(center)[#text(size: 15pt, weight: "bold")[Costos por centro de costo, rubro y cuenta]]
#align(center)[Período: #month · Moneda: #currency · Centro de costo: #center-start–#center-end · Subtotal: #subtotal-by]
#v(6pt)
#block(fill: rgb("#fff1c2"), inset: 6pt)[
  *Reporte parcial.* Debe y haber se presentan por separado. La jerarquía y los subtotales
  son un workpaper nativo; su ubicación y formato no se han verificado contra una salida legacy.
]
#v(6pt)
#if entries.len() == 0 {
  align(center)[No hay movimientos para el rango seleccionado.]
} else {
  table(
    columns: (0.85fr, 0.65fr, 1.25fr, 0.65fr, 1.15fr, 0.55fr, 1fr, 0.75fr, 1.2fr, 0.85fr, 0.85fr),
    align: (left, left, left, left, left, left, left, left, left, right, right),
    stroke: none,
    inset: (x: 3pt, y: 3pt),
    table.header(
      repeat: true,
      [*Nivel*], [*Centro*], [*Descripción centro*], [*Rubro*], [*Descripción rubro*],
      [*Título*], [*Descripción título*], [*Cuenta registral*], [*Descripción cuenta*],
      [*Debe*], [*Haber*],
    ),
    ..entries.map(row => (
      row-label(row.at(type-index)),
      display(row.at(cost-center-index)),
      display(row.at(index("cost_center_name"))),
      display(row.at(format-index)),
      if row.at(index("cost_format_name")) == "" and row.at(format-index) == "" { "Sin rubro (parcial)" }
        else { display(row.at(index("cost_format_name"))) },
      display(row.at(title-index)),
      display(row.at(index("title_name"))),
      display(row.at(account-index)),
      display(row.at(index("account_name"))),
      row.at(debit-index),
      row.at(credit-index),
    )).flatten(),
  )
}
#v(6pt)
#text(size: 7pt)[Trabajo parcial: el filtro de gastos, los signos, la semántica de subtotales y el orden de líneas según CONCAR no están verificados.]
