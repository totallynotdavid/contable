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
#let currency-index = index("currency")
#let selected-currency-index = index("selected_currency")
#let sort-order-index = index("sort_order")
#let sort-name-index = index("sort_name")
#let break-index = index("subjournal_break")
#let reclassification-index = index("reclassification_amount")
#let reclassification-status-index = index("reclassification_status")
#let voucher-date-index = index("voucher_date")
#let subjournal-index = index("subjournal")
#let voucher-index = index("voucher")
#let purchase-column-index = index("purchase_column")
#let provider-index = index("provider")
#let ruc-index = index("ruc")
#let provider-name-index = index("provider_name")
#let document-type-index = index("document_type")
#let document-number-index = index("document_number")
#let document-date-index = index("document_date")
#let due-date-index = index("due_date")
#let taxable-base-index = index("taxable_base")
#let unaffected-base-index = index("unaffected_base")
#let igv-index = index("igv_amount")
#let isc-index = index("isc_amount")
#let perception-index = index("perception_amount")
#let other-tax-index = index("other_taxes_amount")
#let total-index = index("total_amount")
#let records = rows.slice(1).map(row => {
  if row.len() != headings.len() { panic("CSV row has the wrong number of columns") }
  row
})
#let criteria = records.filter(row => row.at(record-type) == "criteria")
#if criteria.len() != 1 { panic("Expected one criteria row") }
#let criteria = criteria.first()
#if criteria.at(parity-index) != "partial" { panic("Expected partial report criteria") }
#let month = criteria.at(month-index)
#let currency = criteria.at(selected-currency-index)
#let order = criteria.at(sort-order-index)
#let order-name = criteria.at(sort-name-index)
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
  if row.at(currency-index) != currency { panic("Purchase currency differs from the selection") }
  if row.at(voucher-date-index).match(date-pattern) == none or row.at(document-date-index).match(date-pattern) == none {
    panic("Invalid purchase date")
  }
  if row.at(due-date-index) != "" and row.at(due-date-index).match(date-pattern) == none { panic("Invalid due date") }
  if row.at(provider-index) == "" or row.at(document-type-index) == "" or row.at(document-number-index) == "" {
    panic("Purchase provider and document identity are required")
  }
  for index in (taxable-base-index, unaffected-base-index, igv-index, isc-index, perception-index, other-tax-index, total-index) {
    if row.at(index).match(amount-pattern) == none { panic("Invalid purchase amount") }
  }
  if row.at(reclassification-status-index) == "ingresado" {
    if row.at(reclassification-index).match(amount-pattern) == none { panic("Invalid reclassification amount") }
  } else if row.at(reclassification-status-index) != "sin-dato" or row.at(reclassification-index) != "" {
    panic("Invalid reclassification status")
  }
}
#set document(title: "Registro de Compras DUA · vista parcial")
#set page(paper: "a4", flipped: true, numbering: "1", margin: (x: 0.7cm, y: 0.65cm))
#set text(size: 6pt)
#align(center)[#text(size: 13pt, weight: "bold")[Registro de Compras DUA · Formato 8.1]]
#align(center)[Mes: #month · Moneda: #currency · Orden: #order-name]
#align(center)[*Vista parcial. No constituye el Libro Oficial ni verifica paridad SUNAT.*]
#v(5pt)
#if purchases.len() == 0 {
  align(center)[No hay compras registradas para el mes y moneda seleccionados.]
} else {
  table(
    columns: (0.82in, 0.57in, 0.57in, 0.32in, 0.77in, 0.72in, 1.35fr, 0.72in, 0.29in, 0.72in, 0.72in, 0.58in, 0.52in, 0.62in, 0.62in, 0.72in, 0.82in),
    align: (left, center, center, center, left, left, left, left, center, right, right, right, right, right, right, right, right),
    stroke: none,
    inset: (x: 2pt, y: 2pt),
    table.header(repeat: true,
      [*Grupo*], [*Emisión*], [*Vence*], [*TD*], [*Documento*], [*RUC*], [*Proveedor*],
      [*Subd./Comp.*], [*Col.*], [*Base gravada*], [*Inafecto*], [*IGV*], [*ISC*], [*Percepción*], [*Otros*], [*Total*], [*Reclasif.*],
    ),
    ..purchases.map(row => (
      if (order == "1" or order == "6") and row.at(break-index) == "S" {
        [Subdiario #row.at(subjournal-index)]
      } else { [] },
      row.at(document-date-index),
      row.at(due-date-index),
      row.at(document-type-index),
      row.at(document-number-index),
      row.at(ruc-index),
      row.at(provider-name-index),
      row.at(subjournal-index) + "/" + row.at(voucher-index),
      row.at(purchase-column-index),
      row.at(taxable-base-index),
      row.at(unaffected-base-index),
      row.at(igv-index),
      row.at(isc-index),
      row.at(perception-index),
      row.at(other-tax-index),
      row.at(total-index),
      if row.at(reclassification-status-index) == "ingresado" { row.at(reclassification-index) } else { [—] },
    )).flatten(),
    table.hline(stroke: 0.8pt),
    [*Total*], [], [], [], [], [], [], [], [],
    total.at(taxable-base-index),
    total.at(unaffected-base-index),
    total.at(igv-index),
    total.at(isc-index),
    total.at(perception-index),
    total.at(other-tax-index),
    total.at(total-index),
    if total.at(reclassification-index) == "" { [—] } else { total.at(reclassification-index) },
  )
  v(4pt)
  let supplied = purchases.filter(row => row.at(reclassification-status-index) == "ingresado").len()
  text(size: 6pt)[Reclasificación registrada en #supplied de #purchases.len() compras. Los campos vacíos no equivalen a cero; el total es un subtotal de importes ingresados. La fuente mensual no conserva las categorías completas del formato oficial.]
}
