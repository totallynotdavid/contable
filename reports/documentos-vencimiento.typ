#let source = sys.inputs.at("data", default: none)
#if source == none { panic("Provide --input data=/path/to/due-dates.csv") }
#let rows = csv(source)
#if rows.len() < 2 { panic("The CSV has no due-date criteria row") }
#let headings = rows.first()
#let index(name) = {
  let positions = headings.enumerate().filter(((i, value)) => value == name)
  if positions.len() != 1 { panic("Expected one CSV column named " + name) }
  positions.first().first()
}
#let kind = index("record_type")
#let parity = index("parity")
#let as-of = index("as_of_date")
#let portfolio = index("portfolio")
#let annex-type-filter = index("annex_type_filter")
#let annex-start = index("annex_start")
#let annex-end = index("annex_end")
#let due-start = index("due_date_start")
#let due-end = index("due_date_end")
#let annex-type = index("annex_type")
#let annex = index("annex")
#let annex-name = index("annex_name")
#let account = index("account")
#let account-name = index("account_name")
#let document-type = index("document_type")
#let document-number = index("document_number")
#let document-date = index("document_date")
#let due-date = index("due_date")
#let currency = index("currency")
#let debit = index("debit")
#let credit = index("credit")
#let balance = index("balance")
#let data = rows.slice(1)
#let criteria = data.filter(row => row.at(kind) == "criteria")
#if criteria.len() != 1 { panic("Expected one due-date criteria row") }
#let criteria = criteria.first()
#if criteria.at(parity) != "partial" { panic("Expected partial parity marker") }
#let details = data.filter(row => row.at(kind) == "detail")
#let amount-pattern = regex("^-?[0-9]+\\.[0-9]{2}$")
#for row in data {
  if row.len() != headings.len() { panic("CSV row has the wrong number of columns") }
  if row.at(parity) != "partial" { panic("Expected partial parity marker") }
  if row.at(kind) == "detail" {
    for value in (row.at(debit), row.at(credit), row.at(balance)) {
      if value.match(amount-pattern) == none { panic("Invalid amount " + value) }
    }
  } else if row.at(kind) != "criteria" {
    panic("Invalid due-date record type " + row.at(kind))
  }
}
#set document(title: "Pendientes por vencimiento")
#set page(paper: "a4", numbering: "1", flipped: true, margin: (x: 1.2cm, y: 1.4cm))
#set text(size: 8pt)
#align(center)[#text(size: 14pt, weight: "bold")[Pendientes por vencimiento]]
#align(center)[
  #if criteria.at(portfolio) == "cobrar" { "Cuentas por cobrar" } else { "Cuentas por pagar" }
  · Anexo: #if criteria.at(annex-type-filter) == "" { "Todos" } else { criteria.at(annex-type-filter) }
  · Vencimiento: #criteria.at(due-start) a #criteria.at(due-end)
]
#align(center)[
  Anexos: #if criteria.at(annex-start) == "" { "Inicial" } else { criteria.at(annex-start) }
  – #if criteria.at(annex-end) == "" { "Final" } else { criteria.at(annex-end) }
  · Saldos al #criteria.at(as-of)
]
#v(5pt)
#if details.len() == 0 {
  align(center)[No hay documentos para los filtros indicados.]
} else {
  table(
    columns: (0.7in, 0.75in, 1.55in, 0.75in, 1.35in, 0.85in, 0.7in, 0.65in, 0.75in, 0.75in, 0.8in),
    align: (left, left, left, left, left, center, right, center, right, right, right),
    stroke: none,
    inset: (x: 2pt, y: 3pt),
    table.header(
      repeat: true,
      [*Tipo*], [*Anexo*], [*Nombre*], [*Cuenta*], [*Documento*], [*Fecha*], [*Vence*], [*Moneda*], [*Debe*], [*Haber*], [*Saldo*],
    ),
    ..details.map(row => (
      row.at(annex-type),
      row.at(annex),
      row.at(annex-name),
      [#text(weight: "bold")[#row.at(account)] #text(size: 5.5pt)[#row.at(account-name)]],
      [#row.at(document-type) #row.at(document-number)],
      row.at(document-date),
      row.at(due-date),
      row.at(currency),
      row.at(debit),
      row.at(credit),
      row.at(balance),
    )).flatten(),
  )
}
#v(4pt)
#text(size: 6pt)[Paridad parcial: el rango de fechas se aplica a la fecha de vencimiento; Tabla 94 selecciona las cuentas de cartera y la fecha de corte limita los comprobantes. Estas reglas y los importes no se compararon con una salida CONCAR poblada.]
