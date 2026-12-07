#let source = sys.inputs.at("data", default: none)
#if source == none { panic("Provide --input data=/path/to/aging.csv") }
#let cutoff = sys.inputs.at("cutoff", default: none)
#if cutoff == none { panic("Provide --input cutoff=YYYY-MM-DD") }
#if cutoff.match(regex("^[0-9]{4}-[0-9]{2}-[0-9]{2}$")) == none {
  panic("Invalid cutoff date; expected YYYY-MM-DD")
}
#let rows = csv(source)
#if rows.len() < 2 { panic("The CSV has no aging criteria row") }
#let headings = rows.first()
#let index(name) = {
  let positions = headings.enumerate().filter(((i, value)) => value == name)
  if positions.len() != 1 { panic("Expected one CSV column named " + name) }
  positions.first().first()
}
#let kind = index("record_type")
#let parity = index("parity")
#let portfolio = index("portfolio")
#let currency = index("currency")
#let cutoff-column = index("cutoff_date")
#let annex-type = index("annex_type")
#let annex = index("annex")
#let annex-name = index("annex_name")
#let account = index("account")
#let account-name = index("account_name")
#let document-type = index("document_type")
#let document-number = index("document_number")
#let document-date = index("document_date")
#let due-date = index("due_date")
#let aging = index("aging")
#let due-days = index("due_days")
#let bucket = index("bucket")
#let debit = index("debit")
#let credit = index("credit")
#let balance = index("balance")
#let data = rows.slice(1)
#let criteria = data.filter(row => row.at(kind) == "criteria")
#if criteria.len() != 1 { panic("Expected one aging criteria row") }
#let criteria = criteria.first()
#if criteria.at(parity) != "partial" { panic("Expected partial parity marker") }
#if criteria.at(cutoff-column) != cutoff { panic("Cutoff does not match the CSV criteria") }
#let details = data.filter(row => row.at(kind) == "detail")
#let summaries = data.filter(row => row.at(kind) == "summary")
#let amount-pattern = regex("^-?[0-9]+\\.[0-9]{2}$")
#for row in data {
  if row.len() != headings.len() { panic("CSV row has the wrong number of columns") }
  if row.at(parity) != "partial" { panic("Expected partial parity marker") }
  if row.at(kind) == "detail" or row.at(kind) == "summary" {
    for value in (row.at(debit), row.at(credit), row.at(balance)) {
      if value.match(amount-pattern) == none { panic("Invalid amount " + value) }
    }
  } else if row.at(kind) != "criteria" {
    panic("Invalid aging record type " + row.at(kind))
  }
}
#set document(title: "Antigüedad de deuda")
#set page(paper: "a4", numbering: "1", flipped: true, margin: (x: 1.2cm, y: 1.4cm))
#set text(size: 8pt)
#align(center)[#text(size: 14pt, weight: "bold")[Reporte de antigüedad de deuda]]
#align(center)[
  #if criteria.at(portfolio) == "cobrar" { "Cuentas por cobrar" } else { "Cuentas por pagar" }
  · #criteria.at(currency) · Fecha: #cutoff
]
#v(5pt)
#if details.len() == 0 {
  align(center)[No hay documentos para los filtros indicados.]
} else {
  table(
    columns: (1.2in, 0.65in, 1.05in, 0.72in, 0.72in, 1.05in, 0.8in, 0.68in, 0.68in, 0.72in),
    align: (left, left, left, center, center, left, center, right, right, right),
    stroke: none,
    inset: (x: 2pt, y: 3pt),
    table.header(
      repeat: true,
      [*Cuenta*], [*Anexo*], [*Documento*], [*Fecha*], [*Vence*], [*Rango*], [*Días*], [*Debe*], [*Haber*], [*Saldo*],
    ),
    ..details.map(row => (
      [#text(weight: "bold")[#row.at(account)] #text(size: 5.5pt)[#row.at(account-name)]],
      [#row.at(annex-type)/#row.at(annex) #text(size: 5.5pt)[#row.at(annex-name)]],
      [#row.at(document-type) #row.at(document-number)],
      row.at(document-date),
      row.at(due-date),
      row.at(bucket),
      row.at(due-days),
      row.at(debit),
      row.at(credit),
      row.at(balance),
    )).flatten(),
  )
}
#if summaries.len() > 0 {
  v(6pt)
  text(weight: "bold")[Resumen por anexo]
  table(
    columns: (1.2in, 0.8in, 1.7in, 1.2in, 0.8in, 0.8in, 0.8in),
    align: (left, left, left, left, right, right, right),
    stroke: none,
    inset: (x: 2pt, y: 3pt),
    table.header(repeat: true, [*Tipo*], [*Anexo*], [*Nombre*], [*Rango*], [*Debe*], [*Haber*], [*Saldo*]),
    ..summaries.map(row => (
      row.at(annex-type),
      row.at(annex),
      row.at(annex-name),
      row.at(bucket),
      row.at(debit),
      row.at(credit),
      row.at(balance),
    )).flatten(),
  )
}
#v(4pt)
#text(size: 6pt)[Paridad parcial: el corte se deriva de los comprobantes finalizados por fecha de vencimiento. La fecha y los importes no se compararon con una salida CONCAR poblada.]
