#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/ratios.csv") }
#let month = sys.inputs.at("month", default: none)
#if month == none or month.match(regex("^[0-9]{4}-(0[1-9]|1[0-2])$")) == none {
  panic("Invalid month; expected YYYY-MM")
}
#let currency = sys.inputs.at("currency", default: none)
#if currency != "MN" and currency != "US" { panic("Currency must be MN or US") }
#let rows = csv(source)
#if rows.len() < 2 { panic("The CSV needs a header and criteria row") }
#let headings = rows.first()
#let expected = (
  "record_type", "parity", "period", "currency", "ratio_code",
  "ratio_description", "item_sequence", "formula", "item_description", "value",
)
#if headings != expected { panic("CSV columns do not match the ratios workpaper") }
#let index(name) = {
  let positions = headings.enumerate().filter(((i, value)) => value == name)
  if positions.len() != 1 { panic("Expected one CSV column named " + name) }
  positions.first().first()
}
#let criteria = none
#let entries = ()
#let code-pattern = regex("^[A-Za-z0-9]{1,8}$")
#let sequence-pattern = regex("^(0[1-9]|[1-9][0-9])$")
#let value-pattern = regex("^-?[0-9]+[.][0-9]{6}$")
#for row in rows.slice(1) {
  if row.len() != headings.len() { panic("CSV row has the wrong number of columns") }
  if row.at(index("record_type")) == "criteria" {
    if criteria != none { panic("Duplicate report criteria") }
    criteria = row
  } else if row.at(index("record_type")) == "ratio_item" {
    if criteria == none { panic("Report criteria must precede ratio rows") }
    if (
      row.at(index("parity")) != "partial"
      or row.at(index("period")) != month
      or row.at(index("currency")) != currency
      or row.at(index("ratio_code")).match(code-pattern) == none
      or row.at(index("ratio_description")) == ""
      or row.at(index("item_sequence")).match(sequence-pattern) == none
      or row.at(index("formula")) == ""
      or row.at(index("item_description")) == ""
      or row.at(index("value")).match(value-pattern) == none
    ) {
      panic("Invalid or unmarked ratio result")
    }
    entries.push(row)
  } else {
    panic("Invalid record type " + row.at(index("record_type")))
  }
}
#if criteria == none { panic("Missing report criteria") }
#if (
  criteria.at(index("parity")) != "partial"
  or criteria.at(index("period")) != month
  or criteria.at(index("currency")) != currency
  ) {
  panic("CSV contains different report criteria or is not marked partial")
}
#let company = sys.inputs.at("company", default: "")
#set document(title: "Ratios financieros")
#set page(paper: "a4", flipped: true, numbering: "1", margin: (x: 1cm, y: 1cm))
#set text(size: 9pt)
#if company != "" { align(center)[#text(size: 11pt, weight: "bold")[#company]] }
#align(center)[#text(size: 15pt, weight: "bold")[Ratios financieros]]
#align(center)[Período: #month · Moneda: #currency]
#v(6pt)
#text(size: 8pt)[Paridad parcial: el período y la moneda son selecciones de Contable; los signos, la acumulación, la selección de cuentas y la presentación requieren comparación con CONCAR.]
#v(8pt)
#if entries.len() == 0 {
  align(center)[No hay ítems de ratio configurados.]
} else {
  table(
    columns: (0.7fr, 1.5fr, 0.35fr, 1.6fr, 1.4fr, 0.8fr),
    align: (left, left, center, left, left, right),
    stroke: none,
    inset: (x: 3pt, y: 3pt),
    table.header(repeat: true,
      [*Código*], [*Ratio*], [*Ítem*], [*Fórmula*], [*Descripción*], [*Resultado*],
    ),
    ..entries.map(row => (
      row.at(index("ratio_code")),
      row.at(index("ratio_description")),
      row.at(index("item_sequence")),
      row.at(index("formula")),
      row.at(index("item_description")),
      row.at(index("value")),
    )).flatten(),
  )
}
