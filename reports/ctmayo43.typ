#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/ctmayo43.csv") }
#let rows = csv(source)
#if rows.len() < 2 { panic("The CSV needs a header and criteria row") }
#let headings = rows.first()
#let fixed = (
  "record_type", "parity", "currency", "period_start", "period_end",
  "include_order_accounts", "glosa",
)
#if headings.len() <= fixed.len() or headings.slice(0, fixed.len()) != fixed {
  panic("CSV columns do not match CTMAYO43 workpaper")
}
#let labels = (
  account: "Cuenta",
  account_name: "Nombre de cuenta",
  date: "Fecha",
  subjournal: "Subdiario",
  voucher: "Comprobante",
  memo: "Glosa",
  currency: "Moneda",
  debit: "Debe",
  credit: "Haber",
)
#let selected-fields = headings.slice(fixed.len())
#if selected-fields.len() == 0 { panic("Select at least one report field") }
#if selected-fields.any(field => not labels.keys().contains(field)) {
  panic("CSV contains an unknown CTMAYO43 field")
}
#if selected-fields.dedup().len() != selected-fields.len() {
  panic("CSV contains duplicate CTMAYO43 fields")
}
#let index(name) = {
  let positions = headings.enumerate().filter(((i, value)) => value == name)
  if positions.len() != 1 { panic("Expected one CSV column named " + name) }
  positions.first().first()
}
#let month-pattern = regex("^[0-9]{4}-(0[1-9]|1[0-2])$")
#let date-pattern = regex("^[0-9]{4}-[0-9]{2}-[0-9]{2}$")
#let criteria = none
#let movements = ()
#for row in rows.slice(1) {
  if row.len() != headings.len() { panic("CSV row has the wrong number of columns") }
  if row.at(index("record_type")) == "criteria" {
    if criteria != none or movements.len() != 0 { panic("CTMAYO43 criteria must be first and unique") }
    if (
      row.at(index("parity")) != "partial"
      or not (row.at(index("currency")) == "MN" or row.at(index("currency")) == "US")
      or row.at(index("period_start")).match(month-pattern) == none
      or row.at(index("period_end")).match(month-pattern) == none
      or row.at(index("period_start")) > row.at(index("period_end"))
      or not (row.at(index("include_order_accounts")) == "S" or row.at(index("include_order_accounts")) == "N")
      or not (row.at(index("glosa")) == "principal" or row.at(index("glosa")) == "movimientos")
    ) { panic("Invalid CTMAYO43 criteria") }
    criteria = row
  } else {
    if criteria == none { panic("CTMAYO43 criteria must precede report rows") }
    if row.at(index("record_type")) != "movement" { panic("Unknown CTMAYO43 row type") }
    for field in ("parity", "currency", "period_start", "period_end", "include_order_accounts", "glosa") {
      if row.at(index(field)) != criteria.at(index(field)) {
        panic("CTMAYO43 movement does not match its criteria")
      }
    }
    let date = row.at(index("date"))
    if date.match(date-pattern) == none {
      panic("CTMAYO43 movement has an invalid date")
    }
    if date.slice(0, 7) < criteria.at(index("period_start")) or date.slice(0, 7) > criteria.at(index("period_end")) {
      panic("CTMAYO43 movement falls outside its selected month range")
    }
    movements.push(row)
  }
}
#if criteria == none { panic("CTMAYO43 criteria row is required") }
#let display(value) = if value == "" { "—" } else { value }
#let currency = criteria.at(index("currency"))
#let period-start = criteria.at(index("period_start"))
#let period-end = criteria.at(index("period_end"))
#let order-accounts = criteria.at(index("include_order_accounts"))
#let glosa = criteria.at(index("glosa"))
#set document(title: "Libro Mayor Plano entre Meses")
#set page(paper: "a4", flipped: true, margin: (x: 0.6cm, y: 0.7cm))
#set text(size: 8pt)
#align(center)[#text(size: 14pt, weight: "bold")[Libro Mayor Plano entre Meses]]
#align(center)[Período: #period-start a #period-end · Moneda: #currency · Glosa: #glosa · Cuentas de orden: #order-accounts]
#v(7pt)
#text(size: 7pt, fill: gray)[
  Paridad parcial: la selección SQL, el orden persistido de campos y la salida
  impresa heredada no están verificados.
]
#v(5pt)
#if movements.len() == 0 {
  align(center)[No hay movimientos en el período seleccionado.]
} else {
  table(
    columns: selected-fields.len(),
    stroke: 0.4pt,
    inset: (x: 3pt, y: 2pt),
    table.header(
      repeat: true,
      ..selected-fields.map(field => [*#labels.at(field)*]),
    ),
    ..movements.map(row => selected-fields.map(field => display(row.at(index(field)))).flatten()).flatten(),
  )
}
