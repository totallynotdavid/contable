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
#let area-from-index = index("area_from")
#let area-to-index = index("area_to")
#let area-index = index("area")
#let area-name-index = index("area_name")
#let voucher-date-index = index("voucher_date")
#let document-date-index = index("document_date")
#let document-type-index = index("document_type")
#let document-number-index = index("document_number")
#let provider-index = index("provider_name")
#let subjournal-index = index("subjournal")
#let voucher-index = index("voucher")
#let account-index = index("account")
#let side-index = index("side")
#let amount-index = index("area_amount")
#let igv-index = index("document_igv_amount")
#let rate-index = index("voucher_exchange_rate")
#let debit-index = index("area_debit_total")
#let credit-index = index("area_credit_total")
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
#let area-from = criteria.at(area-from-index)
#let area-to = criteria.at(area-to-index)
#let details = records.filter(row => row.at(record-index) == "detail")
#let totals = records.filter(row => row.at(record-index) == "area_total")
#let month-pattern = regex("^[0-9]{4}-(0[1-9]|1[0-2])$")
#let date-pattern = regex("^[0-9]{4}-(0[1-9]|1[0-2])-(0[1-9]|[12][0-9]|3[01])$")
#let amount-pattern = regex("^-?[0-9]+\\.[0-9]{2}$")
#if month.match(month-pattern) == none { panic("Invalid month") }
#if currency != "MN" and currency != "US" { panic("Invalid currency") }
#if area-from == "" or area-to == "" { panic("Area range is required") }
#for row in details {
  if row.at(voucher-date-index).match(date-pattern) == none { panic("Invalid voucher date") }
  if row.at(document-date-index) != "" and row.at(document-date-index).match(date-pattern) == none {
    panic("Invalid document date")
  }
  if row.at(document-type-index) == "" or row.at(document-number-index) == "" {
    panic("Purchase document identity is required")
  }
  if row.at(side-index) != "D" and row.at(side-index) != "H" { panic("Invalid movement side") }
  if row.at(amount-index).match(amount-pattern) == none { panic("Invalid area amount") }
  if row.at(igv-index) != "" and row.at(igv-index).match(amount-pattern) == none {
    panic("Invalid document IGV amount")
  }
}
#for row in totals {
  for column-index in (debit-index, credit-index) {
    if row.at(column-index).match(amount-pattern) == none { panic("Invalid area total") }
  }
}
#set document(title: "Registro de Compras por Categoría · parcial")
#set page(paper: "a4", flipped: true, numbering: "1", margin: (x: 0.6cm, y: 0.55cm))
#set text(size: 6pt)
#align(center)[#text(size: 13pt, weight: "bold")[Registro de Compras por Categoría]]
#align(center)[Mes: #month · Moneda: #currency · Áreas: #area-from–#area-to]
#align(center)[*Vista parcial. La asignación del IGV a cada área y la presentación legado siguen sin verificar.*]
#v(5pt)
#if details.len() == 0 {
  align(center)[No hay movimientos de compras con área para los filtros seleccionados.]
} else {
  table(
    columns: (0.55in, 0.65in, 1.1in, 1fr, 0.75in, 0.55in, 0.35in, 0.72in, 0.72in, 0.55in, 0.65in),
    align: (left, center, left, left, left, left, center, right, right, right, center),
    stroke: none,
    inset: (x: 2pt, y: 2pt),
    table.header(repeat: true,
      [*Área*], [*Fecha comprob.*], [*Documento*], [*Proveedor*], [*Comprobante*],
      [*Cuenta*], [*D/H*], [*Importe área*], [*IGV doc.*], [*Cambio*], [*Fecha doc.*],
    ),
    ..details.map(row => (
      row.at(area-index) + " " + row.at(area-name-index),
      row.at(voucher-date-index),
      row.at(document-type-index) + " " + row.at(document-number-index),
      row.at(provider-index),
      row.at(subjournal-index) + "/" + row.at(voucher-index),
      row.at(account-index),
      row.at(side-index),
      row.at(amount-index),
      row.at(igv-index),
      row.at(rate-index),
      row.at(document-date-index),
    )).flatten(),
  )
  v(5pt)
  table(
    columns: (0.8in, 2fr, 1fr, 1fr),
    align: (left, left, right, right),
    stroke: none,
    inset: (x: 2pt, y: 2pt),
    table.header(repeat: true, [*Área*], [*Nombre*], [*Debe*], [*Haber*]),
    ..totals.map(row => (
      row.at(area-index),
      row.at(area-name-index),
      row.at(debit-index),
      row.at(credit-index),
    )).flatten(),
  )
  v(5pt)
  text(size: 6pt)[El importe de área procede de los movimientos de cuentas A/G configuradas con área. El IGV mostrado pertenece al documento y se repite por cada línea de área; no se debe sumar entre filas. CONCAR genera un importe IGV por categoría, pero la regla de asignación no se recuperó.]
}
