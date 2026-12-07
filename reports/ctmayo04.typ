#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/ctmayo04.csv") }
#let month-start = sys.inputs.at("month-start", default: none)
#let month-end = sys.inputs.at("month-end", default: none)
#let digits = sys.inputs.at("digits", default: none)
#let currency = sys.inputs.at("currency", default: none)
#let month-pattern = regex("^[0-9]{4}-(0[1-9]|1[0-2])$")
#if month-start == none or month-start.match(month-pattern) == none or month-end == none or month-end.match(month-pattern) == none or month-start > month-end {
  panic("CTMAYO04 needs an ordered YYYY-MM range")
}
#if not (digits == "2" or digits == "3" or digits == "8") { panic("CTMAYO04 digits must be 2, 3, or 8") }
#if not (currency == "MN" or currency == "US") { panic("CTMAYO04 currency must be MN or US") }
#let rows = csv(source)
#if rows.len() < 2 { panic("The CSV needs a header and criteria row") }
#let headings = rows.first()
#let expected = (
  "record_type", "parity", "digits", "currency", "month", "account",
  "account_name", "previous_balance", "debit", "credit", "current_balance",
)
#if headings != expected { panic("CSV columns do not match CTMAYO04 workpaper") }
#let index(name) = {
  let positions = headings.enumerate().filter(((i, value)) => value == name)
  if positions.len() != 1 { panic("Expected one CSV column named " + name) }
  positions.first().first()
}
#let amount-pattern = regex("^-?[0-9]+[.][0-9]{2}$")
#let criteria = none
#let movements = ()
#let totals = ()
#for row in rows.slice(1) {
  if row.len() != headings.len() { panic("CSV row has the wrong number of columns") }
  let kind = row.at(index("record_type"))
  if kind == "criteria" {
    if criteria != none { panic("Duplicate CTMAYO04 criteria") }
    if (
      row.at(index("parity")) != "partial"
      or row.at(index("digits")) != digits
      or row.at(index("currency")) != currency
      or row.at(index("month")) != month-start + "/" + month-end
    ) { panic("CSV criteria do not match the report selection") }
    criteria = row
  } else if kind == "movement" {
    if criteria == none { panic("CTMAYO04 criteria must precede movements") }
    if (
      row.at(index("parity")) != "partial"
      or row.at(index("digits")) != digits
      or row.at(index("currency")) != currency
      or row.at(index("month")) < month-start
      or row.at(index("month")) > month-end
      or row.at(index("account")) == ""
      or row.at(index("account_name")) == ""
    ) { panic("Invalid CTMAYO04 movement identity") }
    for field in ("previous_balance", "debit", "credit", "current_balance") {
      if row.at(index(field)).match(amount-pattern) == none {
        panic("Invalid amount in " + field)
      }
    }
    movements.push(row)
  } else if kind == "period_total" {
    if criteria == none { panic("CTMAYO04 criteria must precede totals") }
    if (
      row.at(index("parity")) != "partial"
      or row.at(index("digits")) != digits
      or row.at(index("currency")) != currency
      or row.at(index("month")) < month-start
      or row.at(index("month")) > month-end
    ) { panic("Invalid CTMAYO04 period total") }
    for field in ("previous_balance", "debit", "credit", "current_balance") {
      if row.at(index(field)).match(amount-pattern) == none {
        panic("Invalid period total in " + field)
      }
    }
    totals.push(row)
  } else {
    panic("Invalid CTMAYO04 record type " + kind)
  }
}
#if criteria == none { panic("Missing CTMAYO04 criteria") }
#let report-rows = rows.slice(1).filter(row => row.at(index("record_type")) != "criteria").map(row => (
  if row.at(index("record_type")) == "movement" { "Movimiento" } else { "Total del mes" },
  row.at(index("account")),
  row.at(index("account_name")),
  row.at(index("month")),
  row.at(index("previous_balance")),
  row.at(index("debit")),
  row.at(index("credit")),
  row.at(index("current_balance")),
))
#let company = sys.inputs.at("company", default: "")
#set document(title: "Libro Mayor a 2/3/8 dígitos")
#set page(paper: "a4", flipped: true, numbering: "1", margin: (x: 1cm, y: 1cm))
#set text(size: 9pt)
#if company != "" { align(center)[#text(size: 11pt, weight: "bold")[#company]] }
#align(center)[#text(size: 15pt, weight: "bold")[Libro Mayor resumido]]
#align(center)[#digits dígitos · #currency · #month-start a #month-end]
#v(6pt)
#text(fill: red)[Paridad parcial: selección de estados, tratamiento de saldos y formato requieren comparación con CONCAR.]
#v(8pt)
#if movements.len() == 0 {
  align(center)[No hay movimientos para la selección indicada.]
} else {
  table(
    columns: (0.75fr, 0.8fr, 1.7fr, 0.75fr, 1fr, 0.9fr, 0.9fr, 1fr),
    align: (left, left, left, center, right, right, right, right),
    stroke: none,
    inset: (x: 3pt, y: 3pt),
    table.header(repeat: true,
      [*Tipo*], [*Cuenta*], [*Descripción*], [*Año-Mes*],
      [*Saldo anterior*], [*Debe*], [*Haber*], [*Saldo actual*],
    ),
    ..report-rows.map(row => row).flatten(),
  )
}
