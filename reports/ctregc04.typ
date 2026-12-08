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
#let order-index = index("sort_name")
#let break-index = index("subjournal_break")
#let source-currency-index = index("currency")
#let date-index = index("voucher_date")
#let document-date-index = index("document_date")
#let document-type-index = index("document_type")
#let document-number-index = index("document_number")
#let provider-index = index("provider_name")
#let subjournal-index = index("subjournal")
#let voucher-index = index("voucher")
#let base-index = index("taxable_base")
#let igv-index = index("igv_amount")
#let total-index = index("total_amount")
#let usd-index = index("usd_total")
#let rate-index = index("exchange_rate")
#let status-index = index("usd_status")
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
#let order = criteria.at(order-index)
#let details = records.filter(row => row.at(record-index) == "purchase")
#let totals = records.filter(row => row.at(record-index) == "total")
#let cross-totals = records.filter(row => row.at(record-index) == "cross_currency_total")
#let month-pattern = regex("^[0-9]{4}-(0[1-9]|1[0-2])$")
#let date-pattern = regex("^[0-9]{4}-(0[1-9]|1[0-2])-(0[1-9]|[12][0-9]|3[01])$")
#let amount-pattern = regex("^-?[0-9]+\\.[0-9]{2}$")
#let rate-pattern = regex("^[0-9]+(\\.[0-9]{1,7})?$")
#if month.match(month-pattern) == none { panic("Invalid month") }
#if currency != "MN" and currency != "US" { panic("Invalid currency") }
#for row in details {
  if row.at(date-index).match(date-pattern) == none { panic("Invalid voucher date") }
  if row.at(document-date-index) != "" and row.at(document-date-index).match(date-pattern) == none {
    panic("Invalid document date")
  }
  if row.at(source-currency-index) != "MN" and row.at(source-currency-index) != "US" {
    panic("Invalid purchase currency")
  }
  for column-index in (base-index, igv-index, total-index, usd-index) {
    if row.at(column-index) != "" and row.at(column-index).match(amount-pattern) == none {
      panic("Invalid purchase amount")
    }
  }
  if row.at(rate-index) != "" and row.at(rate-index).match(rate-pattern) == none {
    panic("Invalid exchange rate")
  }
  if row.at(status-index) != "" and row.at(status-index) != "completo" and row.at(status-index) != "sin-total-usd" and row.at(status-index) != "sin-tipo-cambio" and row.at(status-index) != "sin-datos" {
    panic("Invalid USD conversion status")
  }
}
#for row in totals {
  for column-index in (base-index, igv-index, total-index) {
    if row.at(column-index) != "" and row.at(column-index).match(amount-pattern) == none {
      panic("Invalid purchase subtotal")
    }
  }
}
#if cross-totals.len() != 1 { panic("Expected one cross-currency total row") }
#let cross-total = cross-totals.first()
#if cross-total.at(usd-index) != "" and cross-total.at(usd-index).match(amount-pattern) == none {
  panic("Invalid cross-currency USD subtotal")
}
#set document(title: "Registro de Compras · formato chico bimoneda · parcial")
#set page(paper: "a4", flipped: true, numbering: "1", margin: (x: 0.7cm, y: 0.6cm))
#set text(size: 7pt)
#align(center)[#text(size: 13pt, weight: "bold")[Registro de Compras · formato chico bimoneda]]
#align(center)[Mes: #month · Moneda de consulta: #currency · Orden: #order]
#align(center)[*Vista parcial. El US\$ para compras MN y el tipo de cambio son entradas revisadas; el programa no calcula conversiones.*]
#align(center)[*El subtotal de boletas del sistema legado no se reproduce.*]
#v(5pt)
#if details.len() == 0 {
  align(center)[No hay compras para el mes seleccionado.]
} else {
  table(
    columns: (0.65in, 0.6in, 0.95in, 1fr, 0.42in, 0.62in, 0.62in, 0.62in, 0.67in, 0.65in, 0.7in, 0.8in),
    align: (left, left, left, left, center, right, right, right, right, right, right, left),
    stroke: none,
    inset: (x: 2pt, y: 2pt),
    table.header(repeat: true,
      [*Subdiario*], [*Fecha*], [*Comp.*], [*Documento*], [*Proveedor*], [*Mon.*],
      [*Base*], [*IGV*], [*Total*], [*Total US\$*], [*T/C*], [*Estado*],
    ),
    ..details.map(row => (
      if row.at(break-index) == "S" { "Subd. " + row.at(subjournal-index) } else { "" },
      row.at(date-index),
      row.at(subjournal-index) + "/" + row.at(voucher-index),
      row.at(document-type-index) + " " + row.at(document-number-index),
      row.at(provider-index),
      row.at(source-currency-index),
      row.at(base-index),
      row.at(igv-index),
      row.at(total-index),
      row.at(usd-index),
      row.at(rate-index),
      row.at(status-index),
    )).flatten(),
  )
  v(5pt)
  table(
    columns: (1fr, 0.65in, 0.9in, 0.9in, 0.9in, 0.9in),
    align: (left, center, right, right, right, right),
    stroke: none,
    inset: (x: 2pt, y: 2pt),
    table.header([*Totales por moneda de origen*], [*Mon.*], [*Base*], [*IGV*], [*Total*], [*Total US\$ cruzado*]),
    ..totals.map(row => (
      row.at(provider-index),
      row.at(source-currency-index),
      row.at(base-index),
      row.at(igv-index),
      row.at(total-index),
      "",
    )).flatten(),
    [*Subtotal USD de otra moneda*], [*US\$*], [], [], [], cross-total.at(usd-index),
  )
}
#v(4pt)
#text(size: 6pt)[#cross-total.at(notes-index)]
