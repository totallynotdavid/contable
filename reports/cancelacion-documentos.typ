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
#let statement = index("statement")
#let row-type = index("row_type")
#let item = index("statement_item")
#let statement-date = index("statement_date")
#let statement-side = index("statement_side")
#let statement-document-type = index("statement_document_type")
#let statement-document-number = index("statement_document_number")
#let statement-amount = index("statement_amount")
#let accounting-voucher = index("accounting_voucher")
#let accounting-date = index("accounting_date")
#let accounting-side = index("accounting_side")
#let accounting-document-type = index("accounting_document_type")
#let accounting-document-number = index("accounting_document_number")
#let accounting-document-date = index("accounting_document_date")
#let accounting-amount = index("accounting_amount")
#let status = index("status")
#let result = index("match_result")
#let statement-situation = index("statement_situation")
#let amount-pattern = regex("^-?[0-9]+\\.[0-9]{2}$")
#let entries = rows.slice(1).map(row => {
  if row.len() != headings.len() { panic("CSV row has the wrong number of columns") }
  if row.at(bank) < bank-start or row.at(bank) > bank-end { panic("CSV row is outside the bank range") }
  if row.at(statement) == "" { panic("CSV row has no statement number") }
  if row.at(row-type) != "CONCILIADO" and row.at(row-type) != "ESTADO" and row.at(row-type) != "CONTABLE" {
    panic("Invalid reconciliation row type")
  }
  if row.at(status) != "CANCELADO" and row.at(status) != "PENDIENTE" {
    panic("Invalid reconciliation status")
  }
  if row.at(result) != "COINCIDE" and row.at(result) != "MANUAL" and row.at(result) != "SIN_COINCIDENCIA" and row.at(result) != "AMBIGUO" and row.at(result) != "REQUIERE_MANUAL" {
    panic("Invalid reconciliation result")
  }
  for value in (row.at(statement-amount), row.at(accounting-amount)) {
    if value != "" and value.match(amount-pattern) == none { panic("Invalid amount " + value) }
  }
  row
})
#set document(title: "Cancelación de documentos bancarios")
#set page(paper: "a4", numbering: "1", flipped: true, margin: (x: 1cm, y: 1.2cm))
#set text(size: 7pt)
#align(center)[#text(size: 14pt, weight: "bold")[Cancelación de documentos bancarios]]
#align(center)[Moneda: #currency · Bancos: #bank-start a #bank-end · Última conciliación definitiva por banco]
#v(8pt)
#if entries.len() == 0 {
  align(center)[No hay documentos para los filtros indicados.]
} else {
  table(
    columns: (0.55in, 0.85in, 0.5in, 1.9in, 2.0in, 0.8in, 0.8in, 0.55in, 0.65in, 1.0in),
    align: (left, center, center, left, left, right, right, center, center, center),
    stroke: none,
    inset: (x: 3pt, y: 4pt),
    table.header(
      repeat: true,
      [*Banco*], [*Estado de cuenta*], [*Tipo*], [*Movimiento bancario*], [*Movimiento contable*], [*Monto estado*], [*Monto contable*], [*Situación*], [*Estado*], [*Resultado*],
    ),
    ..entries.map(row => (
      row.at(bank),
      row.at(statement),
      if row.at(row-type) == "CONCILIADO" { "Conciliado" } else if row.at(row-type) == "ESTADO" { "Estado" } else { "Contable" },
      [
        #if row.at(item) != "" { [Ítem #row.at(item) · ] }
        #row.at(statement-document-type) #row.at(statement-document-number)
        #if row.at(statement-date) != "" { [ · #row.at(statement-date)] }
        #if row.at(statement-side) != "" { [ · #row.at(statement-side)] }
        #if row.at(statement-situation) == "R" { [ · R] }
      ],
      [
        #if row.at(accounting-voucher) != "" { [#row.at(accounting-voucher)] }
        #if row.at(accounting-date) != "" { [ · #row.at(accounting-date)] }
        #if row.at(accounting-document-type) != "" {
          [ · #row.at(accounting-document-type) #row.at(accounting-document-number)]
        }
        #if row.at(accounting-document-date) != "" { [ · #row.at(accounting-document-date)] }
        #if row.at(accounting-side) != "" { [ · #row.at(accounting-side)] }
      ],
      row.at(statement-amount),
      row.at(accounting-amount),
      row.at(statement-situation),
      if row.at(status) == "CANCELADO" { "Cancelado" } else { "Pendiente" },
      if row.at(result) == "COINCIDE" { "Automático" } else if row.at(result) == "MANUAL" { "Manual" } else if row.at(result) == "AMBIGUO" { "Ambiguo" } else if row.at(result) == "REQUIERE_MANUAL" { "Requiere manual" } else { "Sin coincidencia" },
    )).flatten(),
  )
}
