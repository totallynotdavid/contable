#let source = sys.inputs.at("data", default: none)
#let bank-start = sys.inputs.at("bank-start", default: none)
#let bank-end = sys.inputs.at("bank-end", default: none)
#let date-start = sys.inputs.at("date-start", default: none)
#let date-end = sys.inputs.at("date-end", default: none)
#for (name, value) in (("data", source), ("bank-start", bank-start), ("bank-end", bank-end), ("date-start", date-start), ("date-end", date-end)) {
  if value == none or value == "" { panic("Provide --input " + name + "=...") }
}
#if bank-start > bank-end { panic("Invalid bank range") }
#if date-start > date-end { panic("Invalid date range") }
#let rows = csv(source)
#if rows.len() == 0 { panic("The CSV is empty") }
#let headings = rows.first()
#let index(name) = {
  let positions = headings.enumerate().filter(((i, value)) => value == name)
  if positions.len() != 1 { panic("Expected one CSV column named " + name) }
  positions.first().first()
}
#let bank = index("bank")
#let statement = index("statement")
#let row-type = index("row_type")
#let statement-item = index("statement_item")
#let statement-date = index("statement_date")
#let statement-side = index("statement_side")
#let statement-document-type = index("statement_document_type")
#let statement-document-number = index("statement_document_number")
#let statement-amount = index("statement_amount")
#let accounting-subjournal = index("accounting_subjournal")
#let accounting-voucher = index("accounting_voucher")
#let accounting-sequence = index("accounting_sequence")
#let accounting-date = index("accounting_date")
#let accounting-side = index("accounting_side")
#let accounting-document-type = index("accounting_document_type")
#let accounting-document-number = index("accounting_document_number")
#let accounting-amount = index("accounting_amount")
#let status = index("status")
#let match-result = index("match_result")
#let date-pattern = regex("^[0-9]{4}-(0[1-9]|1[0-2])-(0[1-9]|[12][0-9]|3[01])$")
#let amount-pattern = regex("^[0-9]+\\.[0-9]{2}$")
#let entries = rows.slice(1).map(row => {
  if row.len() != headings.len() { panic("CSV row has the wrong number of columns") }
  if row.at(bank) < bank-start or row.at(bank) > bank-end { panic("CSV row is outside the bank range") }
  if row.at(statement-date) < date-start or row.at(statement-date) > date-end { panic("CSV row is outside the date range") }
  if row.at(statement-date).match(date-pattern) == none { panic("Invalid statement date") }
  if row.at(accounting-date).match(date-pattern) == none { panic("Invalid accounting date") }
  if row.at(row-type) != "CONCILIADO" or row.at(status) != "CANCELADO" or row.at(match-result) != "MANUAL" {
    panic("Report contains a movement that was not selected manually")
  }
  if row.at(statement-item) == "" or row.at(accounting-subjournal) == "" or row.at(accounting-voucher) == "" or row.at(accounting-sequence) == "" {
    panic("Manual pair is missing a movement key")
  }
  if row.at(statement-side) != row.at(accounting-side) or row.at(statement-side) != "D" and row.at(statement-side) != "H" {
    panic("Manual pair sides do not match")
  }
  for value in (row.at(statement-amount), row.at(accounting-amount)) {
    if value.match(amount-pattern) == none { panic("Invalid amount " + value) }
  }
  if row.at(statement-amount) != row.at(accounting-amount) { panic("Manual pair amounts do not match") }
  row
})
#set document(title: "Movimientos seleccionados para conciliación manual")
#set page(paper: "a4", numbering: "1", flipped: true, margin: (x: 1cm, y: 1.2cm))
#set text(size: 7pt)
#align(center)[#text(size: 14pt, weight: "bold")[Movimientos seleccionados para Conciliación Manual]]
#align(center)[Bancos: #bank-start a #bank-end · Fecha del movimiento bancario: #date-start a #date-end]
#v(8pt)
#if entries.len() == 0 {
  align(center)[No hay movimientos seleccionados para conciliación manual en los filtros indicados.]
} else {
  table(
    columns: (0.6in, 0.65in, 2.0in, 2.1in, 1.0in, 1.0in),
    align: (left, center, left, left, right, right),
    stroke: none,
    inset: (x: 3pt, y: 4pt),
    table.header(
      repeat: true,
      [*Banco*], [*Estado*], [*Movimiento bancario*], [*Movimiento contable*], [*Monto banco*], [*Monto contable*],
    ),
    ..entries.map(row => (
      row.at(bank),
      row.at(statement),
      [
        Ítem #row.at(statement-item) · #row.at(statement-date) · #row.at(statement-side)
        · #row.at(statement-document-type) #row.at(statement-document-number)
      ],
      [
        #row.at(accounting-subjournal)-#row.at(accounting-voucher)-#row.at(accounting-sequence)
        · #row.at(accounting-date) · #row.at(accounting-side)
        · #row.at(accounting-document-type) #row.at(accounting-document-number)
      ],
      row.at(statement-amount),
      row.at(accounting-amount),
    )).flatten(),
  )
}
