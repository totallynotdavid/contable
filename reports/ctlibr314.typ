#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/ctlibr314.csv") }
#let month = sys.inputs.at("month", default: none)
#if month == none or month.match(regex("^[0-9]{4}-(0[1-9]|1[0-2])$")) == none {
  panic("Invalid month; expected YYYY-MM")
}
#let currency = sys.inputs.at("currency", default: none)
#if currency != "MN" and currency != "US" { panic("Currency must be MN or US") }
#let rows = csv(source)
#if rows.len() == 0 { panic("The CSV is empty") }
#let headings = rows.first()
#let expected = (
  "record_type", "parity", "period", "account", "account_name", "worker_code",
  "document_type", "document_number", "worker_name", "currency", "signed_balance",
  "filter_account_start", "filter_account_end", "filter_currency",
  "filter_extended_name",
)
#if headings != expected { panic("CSV columns do not match the CTLIBR314 workpaper") }
#let index(name) = {
  let positions = headings.enumerate().filter(((i, value)) => value == name)
  if positions.len() != 1 { panic("Expected one CSV column named " + name) }
  positions.first().first()
}
#let record-type = index("record_type")
#let amount-pattern = regex("^-?[0-9]+[.][0-9]{2}$")
#let account-pattern = regex("^[0-9]{1,8}$")
#let criteria = none
#let entries = ()
#let general-total = none
#for row in rows.slice(1) {
  if row.len() != headings.len() { panic("CSV row has the wrong number of columns") }
  let kind = row.at(record-type)
  if kind == "criteria" {
    if criteria != none { panic("Duplicate report criteria") }
    criteria = row
  } else if kind == "worker_benefit" or kind == "account_total" {
    if criteria == none { panic("Report criteria must precede balance rows") }
    if row.at(index("parity")) != "partial"
      or row.at(index("period")) != month
      or row.at(index("currency")) != currency {
      panic("CSV contains a different period, currency, or unmarked result")
    }
    if row.at(index("account")).match(account-pattern) == none
      or row.at(index("account_name")) == "" {
      panic("Account code and name are required")
    }
    if kind == "worker_benefit" and row.at(index("worker_name")) == "" {
      panic("Worker name is required")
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
  or criteria.at(index("filter_extended_name")) != "N" {
  panic("CSV contains different report criteria")
}
#if general-total == none { panic("Missing general total") }
#if general-total.at(index("signed_balance")).match(amount-pattern) == none {
  panic("Invalid general balance")
}
#let company = sys.inputs.at("company", default: "")
#let display-rows = entries.map(row => {
  if row.at(record-type) == "account_total" {
    (
      row.at(index("account")) + "  " + row.at(index("account_name")),
      "",
      row.at(index("worker_name")),
      "",
      "",
      row.at(index("signed_balance")),
    )
  } else {
    (
      row.at(index("account")) + "  " + row.at(index("account_name")),
      row.at(index("worker_code")),
      row.at(index("worker_name")),
      row.at(index("document_type")),
      row.at(index("document_number")),
      row.at(index("signed_balance")),
    )
  }
})
#set document(title: "Formato 3.14 · Beneficios sociales")
#set page(paper: "a4", flipped: true, numbering: "1", margin: (x: 0.8cm, y: 1cm))
#set text(size: 8pt)
#if company != "" { align(center)[#text(size: 11pt, weight: "bold")[#company]] }
#align(center)[#text(size: 14pt, weight: "bold")[Formato 3.14 · Detalle del Saldo de la Cuenta 47-Beneficios Sociales de los Trabajadores]]
#align(center)[CTLIBR314 · Período: #month · Moneda: #currency]
#align(center)[Cuentas: #criteria.at(index("filter_account_start")) a #criteria.at(index("filter_account_end"))]
#v(6pt)
#text(size: 8pt)[Paridad parcial: cuenta de anexo, identidad, orden, signos y presentación requieren comparación con CONCAR.]
#v(8pt)
#if entries.len() == 0 {
  align(center)[No hay saldos en el rango seleccionado.]
} else {
  table(
    columns: (1.7fr, 0.7fr, 1.4fr, 0.55fr, 1fr, 0.9fr),
    align: (left, left, left, center, left, right),
    stroke: none,
    inset: (x: 3pt, y: 3pt),
    table.header(
      repeat: true,
      [*Cuenta y subcuenta*], [*Código trabajador*], [*Apellidos y nombres*],
      [*Tipo documento*], [*Número*], [*Saldo final*],
    ),
    ..display-rows.map(row => row).flatten(),
    table.hline(),
    "", "", text(weight: "bold")[TOTAL GENERAL], "", "",
    text(weight: "bold")[#general-total.at(index("signed_balance"))],
  )
}
