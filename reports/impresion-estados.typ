#let source = sys.inputs.at("data", default: none)
#if source == none { panic("Provide --input data=/path/to/statement-detail.csv") }
#let selection = sys.inputs.at("selection", default: none)
#if selection == none { panic("Provide --input selection=numero|banco") }
#let range-start = sys.inputs.at("range-start", default: none)
#if range-start == none { panic("Provide --input range-start=VALUE") }
#let range-end = sys.inputs.at("range-end", default: none)
#if range-end == none { panic("Provide --input range-end=VALUE") }
#let date-start = sys.inputs.at("date-start", default: none)
#if date-start == none { panic("Provide --input date-start=YYYY-MM-DD") }
#let date-end = sys.inputs.at("date-end", default: none)
#if date-end == none { panic("Provide --input date-end=YYYY-MM-DD") }
#if selection != "numero" and selection != "banco" {
  panic("Invalid selection; expected numero or banco")
}
#let date-pattern = regex("^[0-9]{4}-(0[1-9]|1[0-2])-(0[1-9]|[12][0-9]|3[01])$")
#for value in (date-start, date-end) {
  if value.match(date-pattern) == none { panic("Invalid report date " + value) }
}
#let rows = csv(source)
#if rows.len() == 0 { panic("The CSV is empty") }
#let headings = rows.first()
#let index(name) = {
  let positions = headings.enumerate().filter(((i, value)) => value == name)
  if positions.len() != 1 { panic("Expected one CSV column named " + name) }
  positions.first().first()
}
#let record-type = index("record_type")
#let bank = index("bank")
#let statement = index("statement")
#let currency = index("currency")
#let start = index("start_date")
#let end = index("end_date")
#let balance-date = index("balance_date")
#let opening-balance = index("opening_balance")
#let charges = index("charges")
#let credits = index("credits")
#let item = index("item")
#let movement-date = index("date")
#let reference = index("reference")
#let document-type = index("document_type")
#let document-number = index("document_number")
#let side = index("side")
#let amount = index("amount")
#let situation = index("situation")
#let amount-pattern = regex("^-?[0-9]+\\.[0-9]{2}$")
#let entries = rows.slice(1).map(row => {
  if row.len() != headings.len() { panic("CSV row has the wrong number of columns") }
  if row.at(record-type) == "ESTADO" {
    if row.at(bank) == "" or row.at(statement).match(regex("^[0-9]{6}$")) == none {
      panic("Invalid bank statement key")
    }
    if row.at(currency) != "MN" and row.at(currency) != "US" {
      panic("Invalid statement currency " + row.at(currency))
    }
    for value in (row.at(start), row.at(end), row.at(balance-date)) {
      if value.match(date-pattern) == none { panic("Invalid statement date " + value) }
    }
    if row.at(balance-date) != row.at(end) { panic("Balance date must equal end date") }
    for value in (row.at(opening-balance), row.at(charges), row.at(credits)) {
      if value != "" and value.match(amount-pattern) == none { panic("Invalid amount " + value) }
    }
  } else if row.at(record-type) == "MOVIMIENTO" {
    if row.at(bank) == "" or row.at(statement).match(regex("^[0-9]{6}$")) == none {
      panic("Invalid bank statement key")
    }
    if row.at(currency) != "MN" and row.at(currency) != "US" {
      panic("Invalid statement currency " + row.at(currency))
    }
    if row.at(item).match(regex("^[1-9][0-9]*$")) == none {
      panic("Invalid statement item " + row.at(item))
    }
    if row.at(movement-date).match(date-pattern) == none {
      panic("Invalid movement date " + row.at(movement-date))
    }
    if row.at(side) != "D" and row.at(side) != "H" { panic("Invalid movement side") }
    if row.at(amount).match(amount-pattern) == none { panic("Invalid amount " + row.at(amount)) }
    if row.at(situation) != "P" and row.at(situation) != "R" {
      panic("Invalid movement situation " + row.at(situation))
    }
  } else {
    panic("Invalid record type " + row.at(record-type))
  }
  row
})
#let selection-label = if selection == "numero" { "Número de estado" } else { "Banco" }
#let movement-side(row) = if row.at(side) == "D" { "Debe" } else { "Haber" }
#set document(title: "Impresión de estados de cuenta")
#set page(paper: "a4", numbering: "1", flipped: true, margin: (x: 1.2cm, y: 1.3cm))
#set text(size: 8pt)
#align(center)[#text(size: 15pt, weight: "bold")[Impresión de estados de cuenta]]
#align(center)[#selection-label: #range-start – #range-end]
#align(center)[Fecha saldo: #date-start – #date-end]
#v(8pt)
#if entries.len() == 0 {
  align(center)[No hay estados de cuenta para los filtros indicados.]
} else {
  table(
    columns: (0.9in, 1fr, 1.0in),
    align: (left, left, right),
    stroke: none,
    inset: (x: 4pt, y: 3pt),
    table.header(
      repeat: true,
      [*Registro*], [*Detalle*], [*Importe*],
    ),
    ..entries.map(row => (
      if row.at(record-type) == "ESTADO" { "Estado" } else { "Movimiento" },
      if row.at(record-type) == "ESTADO" {
        [
          *Banco #row.at(bank) · Estado #row.at(statement) · #row.at(currency)*
          #linebreak()
          Período: #row.at(start) – #row.at(end) · Saldo: #row.at(balance-date)
          #linebreak()
          #if row.at(opening-balance) != "" {
            [Saldo inicial: #row.at(opening-balance)]
          } else {
            [Cargos: #row.at(charges) · Abonos: #row.at(credits)]
          }
        ]
      } else {
        [Ítem #row.at(item) · #row.at(movement-date) · #row.at(reference) · #row.at(document-type) #row.at(document-number) · #movement-side(row) · #if row.at(situation) == "R" { "Para conciliación manual" } else { "Pendiente" }]
      },
      if row.at(record-type) == "MOVIMIENTO" { row.at(amount) } else { "" },
    )).flatten(),
  )
}
