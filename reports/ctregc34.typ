#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=...") }
#let rows = csv(source)
#if rows.len() < 2 { panic("The CSV must contain report criteria") }
#let headings = rows.first()
#let index(name) = {
  let positions = headings.enumerate().filter(((i, item)) => item == name)
  if positions.len() != 1 { panic("Expected one CSV column named " + name) }
  positions.first().first()
}
#let record-type = index("record_type")
#let parity-index = index("parity")
#let month-index = index("month")
#let currency-index = index("selected_currency")
#let order-index = index("sort_order")
#let break-index = index("subjournal_break")
#let document-date-index = index("document_date")
#let due-date-index = index("due_date")
#let type-index = index("document_type")
#let number-index = index("document_number")
#let provider-index = index("provider_name")
#let column-index = index("purchase_column")
#let taxable-index = index("taxable_base")
#let unaffected-index = index("unaffected_base")
#let total-index = index("total_amount")
#let subjournal-index = index("subjournal")
#let voucher-index = index("voucher")
#let rate-index = index("exchange_rate")
#let records = rows.slice(1).map(row => {
  if row.len() != headings.len() { panic("CSV row has the wrong number of columns") }
  row
})
#let criteria = records.filter(row => row.at(record-type) == "criteria")
#if criteria.len() != 1 { panic("Expected one criteria row") }
#let criteria = criteria.first()
#if criteria.at(parity-index) != "partial" { panic("Expected a partial report") }
#let month = criteria.at(month-index)
#let currency = criteria.at(currency-index)
#let order = criteria.at(order-index)
#let order-name = if order == "1" {
  "Subdiario y comprobante con quiebre"
} else if order == "2" {
  "Fecha de documento"
} else if order == "3" {
  "Fecha de comprobante"
} else if order == "4" {
  "Proveedor"
} else if order == "5" {
  "Subdiario y comprobante sin quiebre"
} else {
  "Subdiario y fecha de documento con quiebre"
}
#if month.match(regex("^[0-9]{4}-(0[1-9]|1[0-2])$")) == none { panic("Invalid month") }
#if currency != "MN" and currency != "US" { panic("Invalid currency") }
#if order != "1" and order != "2" and order != "3" and order != "4" and order != "5" and order != "6" {
  panic("Invalid order")
}
#let purchases = records.filter(row => row.at(record-type) == "purchase")
#let totals = records.filter(row => row.at(record-type) == "total")
#if totals.len() != 1 { panic("Expected one total row") }
#let total = totals.first()
#let date-pattern = regex("^[0-9]{4}-(0[1-9]|1[0-2])-(0[1-9]|[12][0-9]|3[01])$")
#let amount-pattern = regex("^-?[0-9]+\\.[0-9]{2}$")
#for row in purchases {
  if row.at(document-date-index).match(date-pattern) == none {
    panic("Invalid document date")
  }
  if row.at(due-date-index) != "" and row.at(due-date-index).match(date-pattern) == none {
    panic("Invalid due date")
  }
  if row.at(type-index) == "" or row.at(number-index) == "" {
    panic("Purchase document identity is required")
  }
  for amount-index in (taxable-index, unaffected-index, total-index) {
    if row.at(amount-index) != "" and row.at(amount-index).match(amount-pattern) == none {
      panic("Invalid purchase amount")
    }
  }
}
#set document(title: "Registro de Compras · Formato Chico")
#set page(paper: "a4", flipped: true, numbering: "1", margin: (x: 0.7cm, y: 0.65cm))
#set text(size: 7pt)
#align(center)[#text(size: 13pt, weight: "bold")[Registro de Compras · Formato Chico]]
#align(center)[Mes: #month · Moneda: #currency · Orden: #order-name]
#align(center)[*Vista parcial para uso interno; no es el formato oficial.*]
#v(5pt)
#if purchases.len() == 0 {
  align(center)[No hay compras registradas para el mes y moneda seleccionados.]
} else {
  table(
    columns: (0.45in, 0.75in, 0.65in, 0.32in, 0.88in, 1.6fr, 0.34in, 0.78in, 0.78in, 0.78in, 0.72in, 0.55in),
    align: (left, center, center, center, left, left, center, right, right, right, left, right),
    stroke: none,
    inset: (x: 2pt, y: 2pt),
    table.header(repeat: true,
      [*Grupo*], [*Emisión*], [*Vence*], [*TD*], [*Documento*], [*Nombre o razón social*], [*Col.*],
      [*Base imponible*], [*Adquisiciones no gravadas*], [*Total*], [*Comprobante contable*], [*Cambio*],
    ),
    ..purchases.map(row => (
      if (order == "1" or order == "6") and row.at(break-index) == "S" {
        [Subdiario #row.at(subjournal-index)]
      } else { [] },
      row.at(document-date-index),
      if row.at(due-date-index) == "" { "" } else { row.at(due-date-index) },
      row.at(type-index),
      row.at(number-index),
      row.at(provider-index),
      row.at(column-index),
      row.at(taxable-index),
      row.at(unaffected-index),
      row.at(total-index),
      row.at(subjournal-index) + "/" + row.at(voucher-index),
      row.at(rate-index),
    )).flatten(),
    table.hline(stroke: 0.8pt),
    [*Total*], [], [], [], [], [], [],
    total.at(taxable-index),
    total.at(unaffected-index),
    total.at(total-index),
    [], [],
  )
  v(4pt)
  text(size: 7pt)[El archivo mensual no conserva el tipo de cambio; la columna queda vacía. El total suma los importes almacenados. La selección y la presentación no se han comparado con un resultado legado poblado.]
}
