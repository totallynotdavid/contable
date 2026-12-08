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
#let order-name-index = index("sort_name")
#let break-index = index("subjournal_break")
#let document-date-index = index("document_date")
#let due-date-index = index("due_date")
#let type-index = index("document_type")
#let number-index = index("document_number")
#let ruc-index = index("ruc")
#let provider-index = index("provider_name")
#let taxable-index = index("taxable_base")
#let igv-index = index("igv_amount")
#let unaffected-index = index("unaffected_base")
#let total-index = index("total_amount")
#let subjournal-index = index("subjournal")
#let voucher-index = index("voucher")
#let rate-index = index("exchange_rate")
#let deduction-number-index = index("deduction_number")
#let deduction-date-index = index("deduction_date")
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
#let order-name = criteria.at(order-name-index)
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
  if row.at(document-date-index).match(date-pattern) == none { panic("Invalid document date") }
  if row.at(due-date-index) != "" and row.at(due-date-index).match(date-pattern) == none {
    panic("Invalid due date")
  }
  if row.at(type-index) == "" or row.at(number-index) == "" {
    panic("Purchase document identity is required")
  }
  for amount-index in (taxable-index, igv-index, unaffected-index, total-index) {
    if row.at(amount-index) != "" and row.at(amount-index).match(amount-pattern) == none {
      panic("Invalid purchase amount")
    }
  }
}
#set document(title: "Registro de Compras con Detracción · parcial")
#set page(paper: "a4", flipped: true, numbering: "1", margin: (x: 0.65cm, y: 0.6cm))
#set text(size: 6pt)
#align(center)[#text(size: 13pt, weight: "bold")[Registro de Compras con Detracción]]
#align(center)[Mes: #month · Moneda: #currency · Orden: #order-name]
#align(center)[*Vista parcial. La selección y la presentación no verifican paridad con CONCAR.*]
#v(5pt)
#if purchases.len() == 0 {
  align(center)[No hay compras registradas para el mes y moneda seleccionados.]
} else {
  table(
    columns: (0.43in, 0.62in, 0.58in, 0.28in, 0.72in, 0.58in, 1fr, 0.63in, 0.48in, 0.65in, 0.63in, 0.6in, 0.42in, 0.62in, 0.55in),
    align: (left, center, center, center, left, left, left, right, right, right, right, left, right, left, center),
    stroke: none,
    inset: (x: 2pt, y: 2pt),
    table.header(repeat: true,
      [*Grupo*], [*Emisión*], [*Vence*], [*TD*], [*Documento*], [*RUC*], [*Proveedor*],
      [*Base*], [*IGV*], [*No gravada*], [*Total*], [*Comprobante*], [*Cambio*], [*Nro. detracción*], [*Fecha depósito*],
    ),
    ..purchases.map(row => (
      if (order == "1" or order == "6") and row.at(break-index) == "S" {
        [Subdiario #row.at(subjournal-index)]
      } else { [] },
      row.at(document-date-index),
      row.at(due-date-index),
      row.at(type-index),
      row.at(number-index),
      row.at(ruc-index),
      row.at(provider-index),
      row.at(taxable-index),
      row.at(igv-index),
      row.at(unaffected-index),
      row.at(total-index),
      row.at(subjournal-index) + "/" + row.at(voucher-index),
      row.at(rate-index),
      row.at(deduction-number-index),
      row.at(deduction-date-index),
    )).flatten(),
    table.hline(stroke: 0.8pt),
    [*Total*], [], [], [], [], [], [],
    total.at(taxable-index),
    total.at(igv-index),
    total.at(unaffected-index),
    total.at(total-index),
    [], [], [], [],
  )
  v(4pt)
  text(size: 6pt)[El archivo mensual conserva número, fecha e importe de detracción; este reporte muestra el número y la fecha visibles en CTREGC44. El archivo no conserva tipo de cambio ni tipo de anexo del proveedor, por lo que no reproduce conversión entre monedas ni el orden exacto por anexo. La salida COA-SUNAT no está implementada.]
}
