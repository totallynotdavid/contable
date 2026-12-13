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
#let selected-currency-index = index("selected_currency")
#let sort-order-index = index("sort_order")
#let sort-name-index = index("sort_name")
#let break-index = index("subjournal_break")
#let currency-index = index("currency")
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
#let format81-fields = headings.enumerate().filter(((i, item)) => item == "format81_columns").map(((i, _)) => i)
#if format81-fields.len() > 1 { panic("Expected at most one Format 8.1 selection column") }
#let has-format81-selection = format81-fields.len() == 1
#let selected-format81-columns = if has-format81-selection {
  criteria.at(format81-fields.first()).split(",")
} else { () }
#let format81-enabled(name) = has-format81-selection and selected-format81-columns.contains(name)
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
  if row.at(index("icbper_amount")) != "" and row.at(index("icbper_amount")).match(amount-pattern) == none {
    panic("Invalid ICBPER amount")
  }
}
#set document(title: "Registro de Compras · vista parcial")
#set page(paper: "a4", flipped: true, numbering: "1", margin: (x: 0.7cm, y: 0.65cm))
#set text(size: 6pt)
#align(center)[#text(size: 13pt, weight: "bold")[Registro de Compras · Formato 8.1]]
#align(center)[Mes: #month · Moneda: #currency · Orden: #order-name]
#align(center)[*Vista parcial. No constituye el Libro Oficial ni verifica paridad SUNAT.*]
#v(5pt)
#let fixed-columns = (
  ("group", [*Grupo*], 0.82in, left),
  ("document_date", [*Emisión*], 0.57in, center),
  ("due_date", [*Vence*], 0.57in, center),
  ("document_type", [*TD*], 0.32in, center),
  ("document_number", [*Documento*], 0.77in, left),
  ("ruc", [*RUC*], 0.72in, left),
  ("provider_name", [*Proveedor*], 1.35fr, left),
  ("voucher_identity", [*Subd./Comp.*], 0.72in, left),
  ("purchase_column", [*Col.*], 0.29in, center),
  ("taxable_base", [*Base gravada*], 0.72in, right),
  ("unaffected_base", [*Inafecto*], 0.72in, right),
  ("igv_amount", [*IGV*], 0.58in, right),
  ("isc_amount", [*ISC*], 0.52in, right),
  ("perception_amount", [*Percepción*], 0.62in, right),
  ("other_taxes_amount", [*Otros*], 0.62in, right),
  ("total_amount", [*Total*], 0.72in, right),
)
#let detraction-columns = if format81-enabled("DETRAC") {
  (
    ("deduction_number", [*N.º detracción*], 0.62in, left),
    ("deduction_date", [*Fecha detracción*], 0.62in, center),
    ("deduction_amount", [*Detracción*], 0.62in, right),
  )
} else { () }
#let non-domiciled-columns = if format81-enabled("CPAGOND") {
  (("external_service_document_number", [*Comp. pago no dom.*], 0.88in, left),)
} else { () }
#let icbper-columns = if format81-enabled("ICBPER") {
  (("icbper_amount", [*ICBPER*], 0.62in, right),)
} else { () }
#let visible-columns = if has-format81-selection {
  let without-total = fixed-columns.filter(spec => spec.at(0) != "total_amount")
  let total-column = fixed-columns.filter(spec => spec.at(0) == "total_amount")
  let configured = without-total.filter(spec => {
    if spec.at(0) == "isc_amount" { format81-enabled("ISC") }
    else if spec.at(0) == "other_taxes_amount" { format81-enabled("OTROST") }
    else { true }
  }) + non-domiciled-columns + detraction-columns + icbper-columns
  configured + total-column
} else { fixed-columns }
#let cell(row, key) = {
  if key == "group" {
    if (order == "1" or order == "6") and row.at(break-index) == "S" {
      [Subdiario #row.at(subjournal-index)]
    } else { [] }
  } else if key == "voucher_identity" {
    row.at(subjournal-index) + "/" + row.at(voucher-index)
  } else {
    row.at(index(key))
  }
}
#let total-cell(key) = {
  if key == "group" { [*Total*] }
  else if key in ("taxable_base", "unaffected_base", "igv_amount", "isc_amount", "perception_amount", "total_amount", "deduction_amount", "other_taxes_amount", "icbper_amount") {
    total.at(index(key))
  } else { [] }
}
#if purchases.len() == 0 {
  align(center)[No hay compras registradas para el mes y moneda seleccionados.]
} else {
  table(
    columns: visible-columns.map(spec => spec.at(2)),
    align: visible-columns.map(spec => spec.at(3)),
    stroke: none,
    inset: (x: 2pt, y: 2pt),
    table.header(repeat: true, ..visible-columns.map(spec => spec.at(1))),
    ..purchases.map(row => visible-columns.map(spec => cell(row, spec.at(0)))).flatten(),
    table.hline(stroke: 0.8pt),
    ..visible-columns.map(spec => total-cell(spec.at(0))),
  )
  v(4pt)
  text(size: 6pt)[La fuente no conserva los campos completos de referencia, las bases por categoría tributaria ni la clasificación de importaciones del formato oficial. El reporte usa montos almacenados y marca su paridad como parcial.]
}
#if has-format81-selection and (format81-enabled("BASCOL1") or format81-enabled("BASCOL2") or format81-enabled("BASCOL3")) {
  v(3pt)
  text(size: 6pt)[La fuente guarda una sola base gravada. Las columnas BASCOL seleccionadas se representan en la columna agregada y no se separan por categoría.]
}
#if format81-enabled("CPAGOND") {
  v(3pt)
  text(size: 6pt)[CPAGOND usa el campo de comprobante del servicio no domiciliado; CTREGC27 lo inicia vacío y CTREGC22 permite completar el archivo revisado.]
}
#if format81-enabled("RETIR15") {
  v(3pt)
  text(size: 6pt)[No se imprime RETIR15 porque el archivo mensual no conserva un importe de retención separado.]
}
