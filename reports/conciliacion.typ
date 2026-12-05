#let source = sys.inputs.at("data", default: none)
#if source == none { panic("Provide --input data=/path/to/reconciliation.csv") }
#let bank = sys.inputs.at("bank", default: none)
#if bank == none { panic("Provide --input bank=CODE") }
#let statement = sys.inputs.at("statement", default: none)
#if statement == none { panic("Provide --input statement=NUMBER") }
#let rows = csv(source)
#if rows.len() == 0 { panic("The CSV is empty") }
#let headings = rows.first()
#let index(name) = {
  let positions = headings.enumerate().filter(((i, value)) => value == name)
  if positions.len() != 1 { panic("Expected one CSV column named " + name) }
  positions.first().first()
}
#let bank-index = index("bank")
#let statement-index = index("statement")
#let row-type = index("row_type")
#let item = index("statement_item")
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
#let accounting-document-date = index("accounting_document_date")
#let accounting-amount = index("accounting_amount")
#let status = index("status")
#let result = index("match_result")
#let statement-situation = index("statement_situation")
#let amount-pattern = regex("^-?[0-9]+\\.[0-9]{2}$")
#let date-pattern = regex("^[0-9]{4}-(0[1-9]|1[0-2])-(0[1-9]|[12][0-9]|3[01])$")
#let entries = rows.slice(1).map(row => {
  if row.len() != headings.len() { panic("CSV row has the wrong number of columns") }
  if row.at(bank-index) != bank or row.at(statement-index) != statement {
    panic("CSV row belongs to another bank statement")
  }
  if row.at(row-type) != "CONCILIADO" and row.at(row-type) != "ESTADO" and row.at(row-type) != "CONTABLE" {
    panic("Invalid reconciliation row type " + row.at(row-type))
  }
  if row.at(status) != "CANCELADO" and row.at(status) != "PENDIENTE" {
    panic("Invalid reconciliation status " + row.at(status))
  }
  if row.at(result) != "COINCIDE" and row.at(result) != "MANUAL" and row.at(result) != "SIN_COINCIDENCIA" and row.at(result) != "AMBIGUO" and row.at(result) != "REQUIERE_MANUAL" {
    panic("Invalid reconciliation result " + row.at(result))
  }
  if row.at(row-type) == "CONTABLE" {
    if row.at(statement-situation) != "" { panic("Accounting-only rows cannot have statement situation") }
  } else if row.at(statement-situation) != "P" and row.at(statement-situation) != "R" {
    panic("Invalid statement situation " + row.at(statement-situation))
  }
  if (row.at(result) == "REQUIERE_MANUAL" and row.at(statement-situation) != "R") or (row.at(statement-situation) == "R" and row.at(result) != "MANUAL" and row.at(result) != "REQUIERE_MANUAL") {
    panic("Inconsistent manual reconciliation situation")
  }
  for value in (row.at(statement-amount), row.at(accounting-amount)) {
    if value != "" and value.match(amount-pattern) == none { panic("Invalid amount " + value) }
  }
  for value in (row.at(statement-date), row.at(accounting-date), row.at(accounting-document-date)) {
    if value != "" and value.match(date-pattern) == none { panic("Invalid date " + value) }
  }
  if row.at(statement-side) != "" and row.at(statement-side) != "D" and row.at(statement-side) != "H" {
    panic("Invalid statement side " + row.at(statement-side))
  }
  if row.at(accounting-side) != "" and row.at(accounting-side) != "D" and row.at(accounting-side) != "H" {
    panic("Invalid accounting side " + row.at(accounting-side))
  }
  if row.at(row-type) == "ESTADO" and (row.at(statement-amount) == "" or row.at(accounting-amount) != "") {
    panic("Statement-only rows need a statement amount")
  }
  if row.at(row-type) == "CONTABLE" and (row.at(statement-amount) != "" or row.at(accounting-amount) == "") {
    panic("Accounting-only rows need an accounting amount")
  }
  if row.at(row-type) == "CONCILIADO" and (row.at(statement-amount) == "" or row.at(accounting-amount) == "") {
    panic("Matched rows need both amounts")
  }
  row
})
#set document(title: "Conciliación bancaria")
#set page(paper: "a4", numbering: "1", flipped: true, margin: (x: 1cm, y: 1.2cm))
#set text(size: 7pt)
#align(center)[#text(size: 15pt, weight: "bold")[Conciliación bancaria]]
#align(center)[Banco: #bank · Estado de cuenta: #statement]
#v(8pt)
#if entries.len() == 0 {
  align(center)[No hay movimientos para el estado de cuenta seleccionado.]
} else {
  table(
    columns: (0.85in, 1.8in, 2.3in, 1.0in, 1.0in, 0.9in, 1.1in),
    align: (left, left, left, right, right, center, center),
    stroke: none,
    inset: (x: 3pt, y: 4pt),
    table.header(
      repeat: true,
      [*Fila*], [*Movimiento bancario*], [*Movimiento contable*], [*Monto estado*], [*Monto contable*], [*Estado*], [*Resultado*],
    ),
    ..entries.map(row => (
      if row.at(row-type) == "CONCILIADO" { "Conciliado" } else if row.at(row-type) == "ESTADO" { "Estado" } else { "Contable" },
      [
        #if row.at(item) != "" { [#text(weight: "bold")[Ítem #row.at(item)] · ] }
        #row.at(statement-document-type) #row.at(statement-document-number)
        #if row.at(statement-date) != "" { [ · #row.at(statement-date)] }
        #if row.at(statement-side) != "" { [ · #row.at(statement-side)] }
        #if row.at(statement-situation) == "R" { [ · R] }
      ],
      [
        #if row.at(accounting-voucher) != "" {
          [#row.at(accounting-subjournal)-#row.at(accounting-voucher)-#row.at(accounting-sequence)]
        }
        #if row.at(accounting-date) != "" { [ · #row.at(accounting-date)] }
        #if row.at(accounting-document-type) != "" {
          [ · #row.at(accounting-document-type) #row.at(accounting-document-number)]
        }
        #if row.at(accounting-document-date) != "" { [ · #row.at(accounting-document-date)] }
        #if row.at(accounting-side) != "" { [ · #row.at(accounting-side)] }
      ],
      row.at(statement-amount),
      row.at(accounting-amount),
      if row.at(status) == "CANCELADO" { "Conciliado" } else { "Pendiente" },
      if row.at(result) == "COINCIDE" { "Automático" } else if row.at(result) == "MANUAL" { "Manual" } else if row.at(result) == "AMBIGUO" { "Ambiguo" } else if row.at(result) == "REQUIERE_MANUAL" { "Requiere manual" } else { "Sin coincidencia" },
    )).flatten(),
  )
}
