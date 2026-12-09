#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/ctlibr35.csv") }
#let month = sys.inputs.at("month", default: none)
#if month == none or month.match(regex("^[0-9]{4}-(0[1-9]|1[0-2])$")) == none {
  panic("Invalid month; expected YYYY-MM")
}
#let currency = sys.inputs.at("currency", default: none)
#if currency != "MN" and currency != "US" { panic("Currency must be MN or US") }
#let mode = sys.inputs.at("mode", default: none)
#if mode != "RESUMEN" and mode != "DETALLADO" { panic("Mode must be RESUMEN or DETALLADO") }
#let rows = csv(source)
#if rows.len() == 0 { panic("The CSV is empty") }
#let headings = rows.first()
#let expected = (
  "record_type", "parity", "period", "mode", "account", "account_name",
  "client_code", "document_type", "document_number", "client_name", "currency",
  "debit_balance", "credit_balance", "signed_balance", "filter_account_start",
  "filter_account_end", "filter_currency", "filter_extended_name", "filter_mode",
)
#if headings != expected { panic("CSV columns do not match the CTLIBR35 workpaper") }
#let index(name) = {
  let positions = headings.enumerate().filter(((i, value)) => value == name)
  if positions.len() != 1 { panic("Expected one CSV column named " + name) }
  positions.first().first()
}
#let record-type = index("record_type")
#let amount-pattern = regex("^-?[0-9]+[.][0-9]{2}$")
#let criteria = none
#let entries = ()
#let general-total = none
#for row in rows.slice(1) {
  if row.len() != headings.len() { panic("CSV row has the wrong number of columns") }
  let kind = row.at(record-type)
  if kind == "criteria" {
    if criteria != none { panic("Duplicate report criteria") }
    criteria = row
  } else if kind == "annex_summary" or kind == "client_balance" {
    if criteria == none { panic("Report criteria must precede balance rows") }
    if row.at(index("parity")) != "partial"
      or row.at(index("period")) != month
      or row.at(index("mode")) != mode
      or row.at(index("currency")) != currency {
      panic("CSV contains a different filter or unmarked result")
    }
    if (kind == "annex_summary" and mode != "RESUMEN")
      or (kind == "client_balance" and mode != "DETALLADO") {
      panic("CSV row type does not match the selected mode")
    }
    if row.at(index("client_name")) == "" {
      panic("Invalid third-party balance row")
    }
    if row.at(index("signed_balance")).match(amount-pattern) == none {
      panic("Invalid balance amount")
    }
    entries.push(row)
  } else if kind == "general_total" {
    if general-total != none { panic("Duplicate general total") }
    general-total = row
  } else {
    panic("Invalid record type " + kind)
  }
}
#if criteria == none { panic("Missing report criteria") }
#if criteria.at(index("period")) != month
  or criteria.at(index("filter_currency")) != currency
  or criteria.at(index("filter_mode")) != mode {
  panic("CSV contains different report criteria")
}
#if criteria.at(index("filter_extended_name")) != "S"
  and criteria.at(index("filter_extended_name")) != "N" {
  panic("Invalid extended-name selection")
}
#if general-total == none { panic("Missing general total") }
#if general-total.at(index("signed_balance")).match(amount-pattern) == none {
  panic("Invalid general balance")
}
#let company = sys.inputs.at("company", default: "")
#let company-extended = sys.inputs.at("company_extended", default: "")
#let title-name = if criteria.at(index("filter_extended_name")) == "S" and company-extended != "" {
  company-extended
} else {
  company
}
#let display-rows = entries.map(row => {
  (
    row.at(index("document_type")),
    row.at(index("document_number")),
    row.at(index("client_name")),
    row.at(index("signed_balance")),
    "",
  )
})
#set document(title: "Formato 3.5 · Cuentas por cobrar diversas")
#set page(paper: "a4", numbering: "1", margin: (x: 1.5cm, y: 1.5cm))
#set text(size: 9pt)
#if title-name != "" { align(center)[#text(size: 11pt, weight: "bold")[#title-name]] }
#align(center)[#text(size: 15pt, weight: "bold")[Formato 3.5 · Detalle del Saldo de la Cuenta 16-Cuentas por cobrar diversas]]
#align(center)[CTLIBR35 · Período: #month · Moneda: #currency · #mode]
#align(center)[Cuentas: #criteria.at(index("filter_account_start")) a #criteria.at(index("filter_account_end"))]
#align(center)[INFORMACIÓN DE TERCEROS]
#v(6pt)
#text(size: 8pt)[Paridad parcial: Detallado agrupa saldos por tercero. La fecha del comprobante de pago no está disponible; el mapeo de identidad y la agrupación exacta no se compararon con CONCAR.]
#v(8pt)
#if entries.len() == 0 {
  align(center)[No hay saldos en el rango seleccionado.]
} else {
  table(
    columns: (0.5fr, 1fr, 2fr, 1fr, 1fr),
    align: (left, left, left, right, center),
    stroke: none,
    inset: (x: 3pt, y: 3pt),
    table.header(
      repeat: true,
      [*Tipo*], [*Número*], [*Apellidos y nombres, denominación o razón social*],
      [*Monto cuenta por cobrar*], [*Fecha comp. pago*],
    ),
    ..display-rows.map(row => row).flatten(),
    table.hline(),
    "", "", text(weight: "bold")[TOTAL GENERAL],
    text(weight: "bold")[#general-total.at(index("signed_balance"))], "",
  )
}
