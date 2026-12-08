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
#let record-index = index("record_type")
#let parity-index = index("parity")
#let month-index = index("month")
#let currency-index = index("selected_currency")
#let date-index = index("voucher_date")
#let document-date-index = index("document_date")
#let document-type-index = index("document_type")
#let document-number-index = index("document_number")
#let provider-index = index("provider_name")
#let subjournal-index = index("subjournal")
#let voucher-index = index("voucher")
#let base-index = index("taxable_base")
#let igv-index = index("igv_amount")
#let purchase-total-index = index("total_amount")
#let reintegro-index = index("manual_reintegro_amount")
#let status-index = index("reintegro_status")
#let total-base-index = index("taxable_base_total")
#let total-igv-index = index("igv_total")
#let total-purchase-index = index("purchase_total")
#let total-reintegro-index = index("manual_reintegro_total")
#let notes-index = index("notes")
#let records = rows.slice(1).map(row => {
  if row.len() != headings.len() { panic("CSV row has the wrong number of columns") }
  row
})
#let criteria = records.filter(row => row.at(record-index) == "criteria")
#if criteria.len() != 1 { panic("Expected one criteria row") }
#let criteria = criteria.first()
#if criteria.at(parity-index) != "partial" { panic("Expected a partial report") }
#let month = criteria.at(month-index)
#let currency = criteria.at(currency-index)
#let details = records.filter(row => row.at(record-index) == "purchase")
#let totals = records.filter(row => row.at(record-index) == "total")
#let month-pattern = regex("^[0-9]{4}-(0[1-9]|1[0-2])$")
#let date-pattern = regex("^[0-9]{4}-(0[1-9]|1[0-2])-(0[1-9]|[12][0-9]|3[01])$")
#let amount-pattern = regex("^-?[0-9]+\\.[0-9]{2}$")
#if month.match(month-pattern) == none { panic("Invalid month") }
#if currency != "MN" and currency != "US" { panic("Invalid currency") }
#for row in details {
  if row.at(date-index).match(date-pattern) == none { panic("Invalid voucher date") }
  if row.at(document-date-index) != "" and row.at(document-date-index).match(date-pattern) == none {
    panic("Invalid document date")
  }
  if row.at(document-type-index) == "" or row.at(document-number-index) == "" {
    panic("Purchase document identity is required")
  }
  for column-index in (base-index, igv-index, purchase-total-index) {
    if row.at(column-index) != "" and row.at(column-index).match(amount-pattern) == none {
      panic("Invalid purchase amount")
    }
  }
  if row.at(reintegro-index) != "" and row.at(reintegro-index).match(amount-pattern) == none {
    panic("Invalid manual reintegro amount")
  }
  if row.at(status-index) != "ingresado" and row.at(status-index) != "sin-dato" {
    panic("Invalid reintegro status")
  }
}
#for row in totals {
  for column-index in (total-base-index, total-igv-index, total-purchase-index) {
    if row.at(column-index) != "" and row.at(column-index).match(amount-pattern) == none {
      panic("Invalid purchase total")
    }
  }
  if row.at(total-reintegro-index) != "" and row.at(total-reintegro-index).match(amount-pattern) == none {
    panic("Invalid manual reintegro subtotal")
  }
}
#set document(title: "Registro de Compras por Reintegro Tributario · parcial")
#set page(paper: "a4", flipped: true, numbering: "1", margin: (x: 0.7cm, y: 0.6cm))
#set text(size: 7pt)
#align(center)[#text(size: 13pt, weight: "bold")[Registro de Compras por Reintegro Tributario]]
#align(center)[Mes: #month · Moneda: #currency]
#align(center)[*Vista parcial. El importe de reintegro es ingresado por el usuario; no se calcula elegibilidad ni devolución.*]
#v(6pt)
#if details.len() == 0 {
  align(center)[No hay compras para el período y moneda seleccionados.]
} else {
  table(
    columns: (0.65in, 1.1in, 1fr, 0.6in, 0.6in, 0.7in, 0.7in, 0.7in, 0.65in),
    align: (left, left, left, center, right, right, right, right, center),
    stroke: none,
    inset: (x: 2pt, y: 2pt),
    table.header(repeat: true,
      [*Fecha*], [*Documento*], [*Proveedor*], [*Comp.*], [*Base*], [*IGV*],
      [*Total*], [*Reintegro ingresado*], [*Estado*],
    ),
    ..details.map(row => (
      row.at(date-index),
      row.at(document-type-index) + " " + row.at(document-number-index),
      row.at(provider-index),
      row.at(subjournal-index) + "/" + row.at(voucher-index),
      row.at(base-index),
      row.at(igv-index),
      row.at(purchase-total-index),
      row.at(reintegro-index),
      row.at(status-index),
    )).flatten(),
  )
  v(5pt)
  table(
    columns: (1fr, 0.9in, 0.9in, 0.9in, 1.1in),
    align: (left, right, right, right, right),
    stroke: none,
    inset: (x: 2pt, y: 2pt),
    table.header([*Resumen*], [*Base*], [*IGV*], [*Total compra*], [*Reintegro ingresado*]),
    ..totals.map(row => (
      row.at(notes-index),
      row.at(total-base-index),
      row.at(total-igv-index),
      row.at(total-purchase-index),
      row.at(total-reintegro-index),
    )).flatten(),
  )
  v(4pt)
  text(size: 6pt)[Los totales archivados se muestran solo si todas las filas seleccionadas tienen importe. El subtotal de reintegro incluye únicamente importes ingresados.]
}
