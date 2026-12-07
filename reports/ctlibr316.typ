#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/ctlibr316.csv") }
#let year = sys.inputs.at("year", default: none)
#if year == none or year.match(regex("^[0-9]{4}$")) == none { panic("Invalid year") }
#let currency = sys.inputs.at("currency", default: none)
#if currency != "MN" and currency != "US" { panic("Currency must be MN or US") }
#let rows = csv(source)
#if rows.len() == 0 { panic("The CSV is empty") }
#let headings = rows.first()
#let expected = (
  "record_type", "parity", "period", "currency", "nominal_value_per_share",
  "shares_subscribed", "shares_paid", "shareholder_count", "annex_code",
  "shareholder_name", "identity_number", "share_type", "share_type_name",
  "share_count", "ledger_balance", "filter_currency",
)
#if headings != expected { panic("CSV columns do not match the CTLIBR316 workpaper") }
#let index(name) = {
  let positions = headings.enumerate().filter(((i, value)) => value == name)
  if positions.len() != 1 { panic("Expected one CSV column named " + name) }
  positions.first().first()
}
#let record-type = index("record_type")
#let amount-pattern = regex("^-?[0-9]+[.][0-9]{2}$")
#let whole-pattern = regex("^[0-9]+$")
#let criteria = none
#let entries = ()
#let general-total = none
#for row in rows.slice(1) {
  if row.len() != headings.len() { panic("CSV row has the wrong number of columns") }
  let kind = row.at(record-type)
  if kind == "criteria" {
    if criteria != none { panic("Duplicate report criteria") }
    criteria = row
  } else if kind == "shareholder" {
    if criteria == none { panic("Report criteria must precede shareholder rows") }
    if row.at(index("parity")) != "partial"
      or row.at(index("period")) != year
      or row.at(index("currency")) != currency
      or row.at(index("annex_code")) == ""
      or row.at(index("shareholder_name")) == ""
      or row.at(index("share_type_name")) == "" {
      panic("Invalid shareholder row")
    }
    if row.at(index("share_count")).match(whole-pattern) == none
      or row.at(index("ledger_balance")).match(amount-pattern) == none {
      panic("Invalid shareholder amount")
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
#if criteria.at(index("period")) != year
  or criteria.at(index("currency")) != currency
  or criteria.at(index("filter_currency")) != currency {
  panic("CSV contains different report criteria")
}
#for field in ("nominal_value_per_share", "shares_subscribed", "shares_paid", "shareholder_count") {
  if criteria.at(index(field)) == "" { panic("Missing capital setting " + field) }
}
#if criteria.at(index("nominal_value_per_share")).match(amount-pattern) == none
  or criteria.at(index("shares_subscribed")).match(whole-pattern) == none
  or criteria.at(index("shares_paid")).match(whole-pattern) == none
  or criteria.at(index("shareholder_count")).match(whole-pattern) == none {
  panic("Invalid capital settings")
}
#if general-total == none { panic("Missing general total") }
#if general-total.at(index("ledger_balance")).match(amount-pattern) == none {
  panic("Invalid capital balance")
}
#let company = sys.inputs.at("company", default: "")
#let display-rows = entries.map(row => (
  row.at(index("annex_code")),
  row.at(index("identity_number")),
  row.at(index("shareholder_name")),
  row.at(index("share_type")) + " · " + row.at(index("share_type_name")),
  row.at(index("share_count")),
  row.at(index("ledger_balance")),
))
#set document(title: "Formato 3.16 · Capital")
#set page(paper: "a4", flipped: true, numbering: "1", margin: (x: 1cm, y: 1cm))
#set text(size: 8pt)
#if company != "" { align(center)[#text(size: 11pt, weight: "bold")[#company]] }
#align(center)[#text(size: 14pt, weight: "bold")[Formato 3.16 · Detalle del Saldo de la Cuenta 50-Capital]]
#align(center)[CTLIBR316 · Período: #year · Moneda: #currency]
#v(6pt)
#text(size: 8pt)[Valor nominal por acción: #criteria.at(index("nominal_value_per_share")) · Acciones suscritas: #criteria.at(index("shares_subscribed")) · Pagadas: #criteria.at(index("shares_paid")) · Accionistas: #criteria.at(index("shareholder_count"))]
#text(size: 8pt)[Paridad parcial: asignación de cuentas, composición del reporte, signos y presentación requieren comparación con CONCAR.]
#v(8pt)
#if entries.len() == 0 {
  align(center)[No hay accionistas configurados.]
} else {
  table(
    columns: (0.8fr, 1.1fr, 2fr, 1.7fr, 0.8fr, 1fr),
    align: (left, left, left, left, right, right),
    stroke: none,
    inset: (x: 3pt, y: 3pt),
    table.header(
      repeat: true,
      [*Código*], [*Documento*], [*Accionista*], [*Tipo de acción*],
      [*Acciones*], [*Saldo contable*],
    ),
    ..display-rows.map(row => row).flatten(),
    table.hline(),
    "", "", "", "", text(weight: "bold")[TOTAL CAPITAL],
    text(weight: "bold")[#general-total.at(index("ledger_balance"))],
  )
}
