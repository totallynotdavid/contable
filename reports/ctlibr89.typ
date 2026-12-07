#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/ctlibr89.csv") }
#let month = sys.inputs.at("month", default: none)
#if month == none or month.match(regex("^[0-9]{4}-(0[1-9]|1[0-2])$")) == none {
  panic("Invalid month; expected YYYY-MM")
}
#let currency = sys.inputs.at("currency", default: none)
#if currency != "MN" and currency != "US" { panic("Currency must be MN or US") }
#let rows = csv(source)
#if rows.len() == 0 { panic("The CSV is empty") }
#let headings = rows.first()
#let expected = (
  "record_type", "parity", "period", "annex_code", "start_date", "description",
  "intangible_type", "intangible_type_name", "currency", "book_value",
  "accumulated_amortization", "net_book_value", "filter_annex_start",
  "filter_annex_end", "filter_currency",
)
#if headings != expected { panic("CSV columns do not match the CTLIBR89 workpaper") }
#let index(name) = {
  let positions = headings.enumerate().filter(((i, value)) => value == name)
  if positions.len() != 1 { panic("Expected one CSV column named " + name) }
  positions.first().first()
}
#let record-type = index("record_type")
#let amount-pattern = regex("^-?[0-9]+[.][0-9]{2}$")
#let date-pattern = regex("^[0-9]{4}-(0[1-9]|1[0-2])-[0-3][0-9]$")
#let code-pattern = regex("^[A-Za-z0-9._-]+$")
#let criteria = none
#let entries = ()
#let general-total = none
#for row in rows.slice(1) {
  if row.len() != headings.len() { panic("CSV row has the wrong number of columns") }
  let kind = row.at(record-type)
  if kind == "criteria" {
    if criteria != none { panic("Duplicate report criteria") }
    criteria = row
  } else if kind == "intangible" {
    if criteria == none { panic("Report criteria must precede intangible rows") }
    if row.at(index("parity")) != "partial"
      or row.at(index("period")) != month
      or row.at(index("currency")) != currency {
      panic("CSV contains a different period, currency, or unmarked result")
    }
    if row.at(index("annex_code")).match(code-pattern) == none
      or row.at(index("start_date")).match(date-pattern) == none
      or row.at(index("description")) == ""
      or row.at(index("intangible_type")) == ""
      or row.at(index("intangible_type_name")) == "" {
      panic("Invalid intangible identity")
    }
    for field in ("book_value", "accumulated_amortization", "net_book_value") {
      if row.at(index(field)).match(amount-pattern) == none {
        panic("Invalid intangible balance")
      }
    }
    entries.push(row)
  } else if kind == "general_total" {
    if general-total != none { panic("Duplicate general total") }
    general-total = row
  } else {
    panic("Invalid record type " + kind)
  }
}
#if criteria == none { panic("Missing report criteria") }
#if criteria.at(index("period")) != month
  or criteria.at(index("filter_currency")) != currency {
  panic("CSV contains different report criteria")
}
#if general-total == none { panic("Missing general total") }
#for field in ("book_value", "accumulated_amortization", "net_book_value") {
  if general-total.at(index(field)).match(amount-pattern) == none {
    panic("Invalid general total")
  }
}
#let company = sys.inputs.at("company", default: "")
#let display-rows = entries.map(row => (
  row.at(index("start_date")),
  row.at(index("annex_code")),
  row.at(index("description")),
  row.at(index("intangible_type_name")),
  row.at(index("book_value")),
  row.at(index("accumulated_amortization")),
  row.at(index("net_book_value")),
))
#set document(title: "Formato 3.9 · Intangibles")
#set page(paper: "a4", flipped: true, numbering: "1", margin: (x: 1cm, y: 1cm))
#set text(size: 8pt)
#if company != "" { align(center)[#text(size: 11pt, weight: "bold")[#company]] }
#align(center)[#text(size: 14pt, weight: "bold")[Formato 3.9 · Detalle del Saldo de la Cuenta 34-Intangibles]]
#align(center)[CTLIBR89 · Período: #month · Moneda: #currency]
#align(center)[Anexos: #criteria.at(index("filter_annex_start")) a #criteria.at(index("filter_annex_end")) · Tipo de anexo: I]
#v(6pt)
#text(size: 8pt)[Paridad parcial: el signo de amortización, la selección de cuentas y el orden del formato requieren comparación con CONCAR.]
#v(8pt)
#if entries.len() == 0 {
  align(center)[No hay intangibles en el rango seleccionado.]
} else {
  table(
    columns: (0.8fr, 0.55fr, 2fr, 1fr, 0.9fr, 0.9fr, 0.9fr),
    align: (left, left, left, left, right, right, right),
    stroke: none,
    inset: (x: 3pt, y: 3pt),
    table.header(
      repeat: true,
      [*Fecha de inicio*], [*Código*], [*Descripción del intangible*], [*Tipo*],
      [*Valor contable*], [*Amortización acumulada*], [*Valor neto contable*],
    ),
    ..display-rows.map(row => row).flatten(),
    table.hline(),
    "", "", "", text(weight: "bold")[TOTALES],
    text(weight: "bold")[#general-total.at(index("book_value"))],
    text(weight: "bold")[#general-total.at(index("accumulated_amortization"))],
    text(weight: "bold")[#general-total.at(index("net_book_value"))],
  )
}
