#let source = sys.inputs.at("data", default: none)
#let currency = sys.inputs.at("currency", default: none)
#let bank-start = sys.inputs.at("bank-start", default: none)
#let bank-end = sys.inputs.at("bank-end", default: none)
#for (name, value) in (("data", source), ("currency", currency), ("bank-start", bank-start), ("bank-end", bank-end)) {
  if value == none or value == "" { panic("Provide --input " + name + "=...") }
}
#if currency != "MN" and currency != "US" { panic("Currency must be MN or US") }
#if bank-start > bank-end { panic("Invalid bank range") }
#let rows = csv(source)
#if rows.len() == 0 { panic("The CSV is empty") }
#let headings = rows.first()
#let index(name) = {
  let positions = headings.enumerate().filter(((i, value)) => value == name)
  if positions.len() != 1 { panic("Expected one CSV column named " + name) }
  positions.first().first()
}
#let bank = index("bank")
#let month-column = index("month")
#let run = index("run")
#let row-currency = index("currency")
#let statement-count = index("statement_count")
#let statement-amount = index("statement_amount")
#let accounting-count = index("accounting_count")
#let accounting-amount = index("accounting_amount")
#let matched-count = index("matched_count")
#let matched-amount = index("matched_amount")
#let pending-statement-count = index("pending_statement_count")
#let pending-statement-amount = index("pending_statement_amount")
#let pending-accounting-count = index("pending_accounting_count")
#let pending-accounting-amount = index("pending_accounting_amount")
#let manual-required-count = index("manual_required_count")
#let manual-required-amount = index("manual_required_amount")
#let count-pattern = regex("^[0-9]+$")
#let amount-pattern = regex("^[0-9]+\\.[0-9]{2}$")
#let entries = rows.slice(1).map(row => {
  if row.len() != headings.len() { panic("CSV row has the wrong number of columns") }
  if row.at(bank) < bank-start or row.at(bank) > bank-end { panic("CSV row is outside the bank range") }
  if row.at(row-currency) != currency { panic("CSV row has a different currency") }
  if row.at(month-column).match(regex("^[0-9]{4}-(0[1-9]|1[0-2])$")) == none { panic("Invalid accounting month") }
  if row.at(run) == "" { panic("CSV row has no reconciliation run") }
  for value in (row.at(statement-count), row.at(accounting-count), row.at(matched-count), row.at(pending-statement-count), row.at(pending-accounting-count), row.at(manual-required-count)) {
    if value.match(count-pattern) == none { panic("Invalid movement count " + value) }
  }
  for value in (row.at(statement-amount), row.at(accounting-amount), row.at(matched-amount), row.at(pending-statement-amount), row.at(pending-accounting-amount), row.at(manual-required-amount)) {
    if value.match(amount-pattern) == none { panic("Invalid amount " + value) }
  }
  row
})
#let month = if entries.len() == 0 { none } else { entries.first().at(month-column) }
#if month != none and entries.any(row => row.at(month-column) != month) { panic("CSV rows contain different accounting months") }
#set document(title: "Resumen de conciliación bancaria")
#set page(paper: "a4", numbering: "1", flipped: true, margin: (x: 1cm, y: 1.2cm))
#set text(size: 8pt)
#align(center)[#text(size: 14pt, weight: "bold")[Resumen de conciliación bancaria]]
#if month == none {
  align(center)[Moneda: #currency · Bancos: #bank-start a #bank-end]
} else {
  align(center)[Periodo: #month · Moneda: #currency · Bancos: #bank-start a #bank-end]
}
#v(8pt)
#if entries.len() == 0 {
  align(center)[No hay conciliaciones para los filtros indicados.]
} else {
  table(
    columns: (0.7in, 1.55in, 1.55in, 1.35in, 1.65in, 1.65in, 1.65in),
    align: (center, right, right, right, right, right, right),
    stroke: none,
    inset: (x: 3pt, y: 4pt),
    table.header(
      repeat: true,
      [*Banco*], [*Movimiento de estado*], [*Movimiento contable*], [*Conciliado*], [*Pendiente de estado*], [*Pendiente contable*], [*Requiere manual*],
    ),
    ..entries.map(row => (
      row.at(bank),
      [#row.at(statement-count) · #row.at(statement-amount)],
      [#row.at(accounting-count) · #row.at(accounting-amount)],
      [#row.at(matched-count) · #row.at(matched-amount)],
      [#row.at(pending-statement-count) · #row.at(pending-statement-amount)],
      [#row.at(pending-accounting-count) · #row.at(pending-accounting-amount)],
      [#row.at(manual-required-count) · #row.at(manual-required-amount)],
    )).flatten(),
  )
}
