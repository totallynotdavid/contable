#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=...") }
#let rows = csv(source)
#if rows.len() < 2 { panic("The CSV must contain criteria") }
#let headings = rows.first()
#let index(name) = {
  let positions = headings.enumerate().filter(((i, item)) => item == name)
  if positions.len() != 1 { panic("Expected one CSV column named " + name) }
  positions.first().first()
}
#let record-type = index("record_type")
#let parity-index = index("parity")
#let month-index = index("month")
#let order-index = index("order")
#let date-index = index("date")
#let subjournal-index = index("subjournal")
#let voucher-index = index("voucher")
#let sequence-index = index("sequence")
#let provider-index = index("provider")
#let provider-name-index = index("provider_name")
#let ruc-index = index("ruc")
#let document-type-index = index("document_type")
#let document-number-index = index("document_number")
#let document-date-index = index("document_date")
#let due-date-index = index("due_date")
#let currency-index = index("currency")
#let register-column-index = index("register_column")
#let taxable-base-index = index("taxable_base")
#let unaffected-base-index = index("unaffected_base")
#let subtotal-index = index("subtotal")
#let igv-index = index("igv")
#let perception-index = index("perception")
#let total-paid-index = index("total_paid")
#let records = rows.slice(1).map(row => {
  if row.len() != headings.len() { panic("CSV row has the wrong number of columns") }
  row
})
#let criteria = records.first()
#if criteria.at(record-type) != "criteria" or criteria.at(parity-index) != "partial" {
  panic("Expected partial cash-purchase report criteria")
}
#let month = criteria.at(month-index)
#let order = criteria.at(order-index)
#let month-pattern = regex("^[0-9]{4}-(0[1-9]|1[0-2])$")
#if month.match(month-pattern) == none { panic("Invalid month") }
#if order != "proveedor" and order != "documento" and order != "fecha" and order != "subdiario" {
  panic("Invalid order")
}
#let purchases = records.slice(1).filter(row => row.at(record-type) == "purchase")
#let totals = records.slice(1).filter(row => row.at(record-type) == "total")
#let date-pattern = regex("^[0-9]{4}-(0[1-9]|1[0-2])-(0[1-9]|[12][0-9]|3[01])$")
#let amount-pattern = regex("^[0-9]+\\.[0-9]{2}$")
#for row in purchases {
  if row.at(date-index).match(date-pattern) == none or row.at(document-date-index).match(date-pattern) == none {
    panic("Invalid purchase date")
  }
  if row.at(currency-index) != "MN" and row.at(currency-index) != "US" { panic("Invalid purchase currency") }
  if row.at(provider-index) == "" or row.at(document-type-index) == "" or row.at(document-number-index) == "" {
    panic("Purchase provider and document identity are required")
  }
  for index in (taxable-base-index, unaffected-base-index, subtotal-index, igv-index, perception-index, total-paid-index) {
    if row.at(index).match(amount-pattern) == none { panic("Invalid purchase amount") }
  }
}
#for row in totals {
  if row.at(currency-index) != "MN" and row.at(currency-index) != "US" { panic("Invalid total currency") }
  for index in (taxable-base-index, unaffected-base-index, subtotal-index, igv-index, perception-index, total-paid-index) {
    if row.at(index).match(amount-pattern) == none { panic("Invalid total amount") }
  }
}
#let order-label = if order == "proveedor" {
  "Código proveedor / tipo / número de documento"
} else if order == "documento" {
  "Tipo / número de documento"
} else if order == "fecha" {
  "Fecha / tipo / número de documento"
} else {
  "Subdiario / tipo / número de documento"
}
#let detail-table(lines) = table(
  columns: (1.55in, 0.58in, 0.58in, 1.05in, 0.95in, 0.34in, 0.34in, 0.34in, 0.75in, 0.75in, 0.65in, 0.72in, 0.8in),
  align: (left, center, center, left, left, center, center, center, right, right, right, right, right),
  stroke: none,
  inset: (x: 2pt, y: 2pt),
  table.header(repeat: true, [*Proveedor / RUC*], [*Emisión*], [*Venc.*], [*Documento*], [*Comprobante*], [*Sec.*], [*Col.*], [*Mon.*], [*Base imp.*], [*Inafecto*], [*IGV*], [*Percepción*], [*Total*]),
  ..lines.map(row => (
    [#row.at(provider-index) #linebreak() #row.at(provider-name-index) #linebreak() #row.at(ruc-index)],
    row.at(document-date-index),
    row.at(due-date-index),
    [#row.at(document-type-index)-#row.at(document-number-index)],
    [#row.at(subjournal-index)-#row.at(voucher-index)],
    row.at(sequence-index),
    row.at(register-column-index),
    row.at(currency-index),
    row.at(taxable-base-index),
    row.at(unaffected-base-index),
    row.at(igv-index),
    row.at(perception-index),
    row.at(total-paid-index),
  )).flatten(),
)
#let total-table(lines) = table(
  columns: (1fr, 0.35in, 0.75in, 0.75in, 0.72in, 0.72in, 0.72in, 0.82in),
  align: (left, center, right, right, right, right, right, right),
  stroke: none,
  inset: (x: 3pt, y: 2pt),
  table.header([*Totales por moneda*], [*Mon.*], [*Base imp.*], [*Inafecto*], [*Subtotal*], [*IGV*], [*Percepción*], [*Total*]),
  ..lines.map(row => (
    [Total],
    row.at(currency-index),
    row.at(taxable-base-index),
    row.at(unaffected-base-index),
    row.at(subtotal-index),
    row.at(igv-index),
    row.at(perception-index),
    row.at(total-paid-index),
  )).flatten(),
)
#set document(title: "Reporte de compras al contado")
#set page(paper: "a4", flipped: true, numbering: "1", margin: (x: 0.65cm, y: 0.7cm))
#set text(size: 6pt)
#align(center)[#text(size: 13pt, weight: "bold")[Reporte de Compras Contado]]
#align(center)[Mes: #month · Orden: #order-label]
#v(5pt)
#if purchases.len() == 0 {
  align(center)[No hay compras al contado registradas para el mes indicado.]
} else {
  detail-table(purchases)
  v(4pt)
  total-table(totals)
  v(4pt)
  text(size: 6pt)[Paridad parcial: el mes usa la fecha del comprobante. No se guarda tipo de cambio por documento y el formato heredado exacto no está verificado.]
}
