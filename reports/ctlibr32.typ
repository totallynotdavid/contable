#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/ctlibr32.csv") }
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
  "record_type", "parity", "period", "account", "account_name", "detail_code",
  "detail_description", "financial_entity", "bank_name", "account_number",
  "currency", "debit_balance", "credit_balance", "filter_account_start",
  "filter_account_end", "filter_currency", "filter_extended_name",
)
#if headings != expected { panic("CSV columns do not match the CTLIBR32 workpaper") }
#let index(name) = {
  let positions = headings.enumerate().filter(((i, value)) => value == name)
  if positions.len() != 1 { panic("Expected one CSV column named " + name) }
  positions.first().first()
}
#let record-type = index("record_type")
#let amount-pattern = regex("^[0-9]+[.][0-9]{2}$")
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
  } else if kind == "bank_detail" or kind == "account_total" {
    if criteria == none { panic("Report criteria must precede account rows") }
    if row.at(1) != "partial" or row.at(index("period")) != month {
      panic("CSV contains a different period or unmarked result")
    }
    if row.at(index("account")).match(account-pattern) == none
      or row.at(index("account_name")) == "" {
      panic("Account code and name are required")
    }
    if row.at(index("currency")) != currency { panic("CSV contains a different currency") }
    for field in ("debit_balance", "credit_balance") {
      if row.at(index(field)).match(amount-pattern) == none { panic("Invalid account balance") }
    }
    if kind == "bank_detail" and row.at(index("detail_code")) == "" {
      panic("Bank detail code is required")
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
#if criteria.at(index("period")) != month { panic("CSV contains a different selected month") }
#if criteria.at(index("filter_currency")) != currency {
  panic("CSV contains a different currency filter")
}
#if criteria.at(index("filter_extended_name")) != "S"
  and criteria.at(index("filter_extended_name")) != "N" {
  panic("Invalid extended-name selection")
}
#if general-total == none { panic("Missing general total") }
#for field in ("debit_balance", "credit_balance") {
  if general-total.at(index(field)).match(amount-pattern) == none {
    panic("Invalid general balance")
  }
}
#let company = sys.inputs.at("company", default: "")
#let company-extended = sys.inputs.at("company_extended", default: "")
#let title-name = if criteria.at(index("filter_extended_name")) == "S" and company-extended != "" {
  company-extended
} else {
  company
}
#let display-rows = entries.map(row => {
  if row.at(record-type) == "account_total" {
    (
      text(weight: "bold")[#row.at(index("account"))],
      text(weight: "bold")[#row.at(index("account_name"))],
      text(weight: "bold")[Total cuenta],
      "", "", "", "", row.at(index("currency")),
      text(weight: "bold")[#row.at(index("debit_balance"))],
      text(weight: "bold")[#row.at(index("credit_balance"))],
    )
  } else {
    (
      row.at(index("account")),
      row.at(index("account_name")),
      row.at(index("detail_code")),
      row.at(index("detail_description")),
      row.at(index("financial_entity")),
      row.at(index("bank_name")),
      row.at(index("account_number")),
      row.at(index("currency")),
      row.at(index("debit_balance")),
      row.at(index("credit_balance")),
    )
  }
})
#set document(title: "Formato 3.2 · Caja y Bancos")
#set page(paper: "a3", flipped: true, numbering: "1", margin: (x: 0.8cm, y: 1cm))
#set text(size: 8pt)
#if title-name != "" { align(center)[#text(size: 11pt, weight: "bold")[#title-name]] }
#align(center)[#text(size: 15pt, weight: "bold")[Formato 3.2 · Detalle del Saldo de la Cuenta 10-Caja y Bancos]]
#align(center)[CTLIBR32 · Período: #month · Moneda: #currency]
#align(center)[Cuentas: #criteria.at(index("filter_account_start")) a #criteria.at(index("filter_account_end"))]
#v(6pt)
#text(size: 8pt)[Paridad con CONCAR y con el formato oficial SUNAT no verificada.]
#v(8pt)
#if entries.len() == 0 {
  align(center)[No hay cuentas en el rango seleccionado.]
} else {
  table(
    columns: (0.7in, 1.2fr, 0.55in, 1.25fr, 1.2fr, 1fr, 1.2fr, 0.5in, 0.8in, 0.8in),
    align: (left, left, left, left, left, left, left, center, right, right),
    stroke: none,
    inset: (x: 2pt, y: 3pt),
    table.header(
      repeat: true,
      [*Cuenta*], [*Descripción*], [*Código*], [*Descripción bancaria*],
      [*Entidad financiera*], [*Banco*], [*Número de cuenta*], [*Moneda*],
      [*Deudor*], [*Acreedor*],
    ),
    ..display-rows.map(row => row).flatten(),
    table.hline(),
    "", text(weight: "bold")[Total general], "", "", "", "", "", currency,
    text(weight: "bold")[#general-total.at(index("debit_balance"))],
    text(weight: "bold")[#general-total.at(index("credit_balance"))],
  )
}
