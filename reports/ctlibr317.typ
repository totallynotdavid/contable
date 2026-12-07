#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/ctlibr317.csv") }
#let month = sys.inputs.at("month", default: none)
#if month == none or month.match(regex("^[0-9]{4}-(0[1-9]|1[0-2])$")) == none {
  panic("Invalid month; expected YYYY-MM")
}
#let currency = sys.inputs.at("currency", default: none)
#if currency != "MN" and currency != "US" { panic("Currency must be MN or US") }
#let include-order = sys.inputs.at("include_order", default: none)
#if include-order != "S" and include-order != "N" { panic("include_order must be S or N") }
#let rows = csv(source)
#if rows.len() == 0 { panic("The CSV is empty") }
#let headings = rows.first()
#let expected = (
  "record_type", "parity", "period", "account", "name", "type", "currency",
  "debit", "credit", "debit_balance", "credit_balance", "filter_include_order",
)
#if headings != expected { panic("CSV columns do not match the CTLIBR317 workpaper") }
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
#let grand-total = none
#for row in rows.slice(1) {
  if row.len() != headings.len() { panic("CSV row has the wrong number of columns") }
  let kind = row.at(record-type)
  if kind == "criteria" {
    if criteria != none { panic("Duplicate report criteria") }
    criteria = row
  } else if kind == "account" or kind == "total" {
    if criteria == none { panic("Report criteria must precede account rows") }
    if row.at(index("parity")) != "partial"
      or row.at(index("period")) != month
      or row.at(index("currency")) != currency
      or row.at(index("filter_include_order")) != include-order {
      panic("CSV contains different filters or unmarked results")
    }
    if kind == "account" and (row.at(index("account")).match(account-pattern) == none
      or row.at(index("name")) == "") {
      panic("Invalid account row")
    }
    for field in ("debit", "credit", "debit_balance", "credit_balance") {
      if row.at(index(field)).match(amount-pattern) == none {
        panic("Invalid amount in " + field)
      }
    }
    if kind == "total" {
      if grand-total != none { panic("Duplicate total row") }
      grand-total = row
    } else {
      entries.push(row)
    }
  } else {
    panic("Invalid record type " + kind)
  }
}
#if criteria == none { panic("Missing report criteria") }
#if criteria.at(index("period")) != month
  or criteria.at(index("currency")) != currency
  or criteria.at(index("filter_include_order")) != include-order {
  panic("CSV contains different report criteria")
}
#if grand-total == none { panic("Missing total row") }
#let company = sys.inputs.at("company", default: "")
#let display-rows = entries.map(row => (
  row.at(index("account")),
  row.at(index("name")),
  row.at(index("type")),
  row.at(index("debit")),
  row.at(index("credit")),
  row.at(index("debit_balance")),
  row.at(index("credit_balance")),
))
#set document(title: "Formato 3.17 · Balance de comprobación")
#set page(paper: "a4", flipped: true, numbering: "1", margin: (x: 1cm, y: 1cm))
#set text(size: 8pt)
#if company != "" { align(center)[#text(size: 11pt, weight: "bold")[#company]] }
#align(center)[#text(size: 14pt, weight: "bold")[Formato 3.17 · Balance de Comprobación]]
#align(center)[CTLIBR317 · Período: #month · Moneda: #currency · Cuentas de orden: #include-order]
#v(6pt)
#text(size: 8pt)[Paridad parcial: agrupación, alcance de saldos y presentación oficial requieren comparación con CONCAR.]
#v(8pt)
#if entries.len() == 0 {
  align(center)[No hay movimientos para el período seleccionado.]
} else {
  table(
    columns: (0.8fr, 2.1fr, 0.5fr, 0.9fr, 0.9fr, 0.9fr, 0.9fr),
    align: (left, left, center, right, right, right, right),
    stroke: none,
    inset: (x: 2.5pt, y: 3pt),
    table.header(
      repeat: true,
      [*Cuenta*], [*Descripción*], [*Tipo*], [*Debe*], [*Haber*],
      [*Saldo deudor*], [*Saldo acreedor*],
    ),
    ..display-rows.map(row => row).flatten(),
    table.hline(),
    "", text(weight: "bold")[TOTAL GENERAL], "",
    text(weight: "bold")[#grand-total.at(index("debit"))],
    text(weight: "bold")[#grand-total.at(index("credit"))],
    text(weight: "bold")[#grand-total.at(index("debit_balance"))],
    text(weight: "bold")[#grand-total.at(index("credit_balance"))],
  )
}
