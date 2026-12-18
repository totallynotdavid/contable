#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/ledger-bimoneda.csv") }
#let rows = csv(source)
#if rows.len() < 2 { panic("The CSV needs a header and criteria row") }
#let headings = rows.first()
#let expected = (
  "record_type", "scope", "account_start", "account_end", "glosa", "print_date",
  "report_date", "account", "account_name", "date", "currency", "exchange_rate",
  "subjournal", "voucher",
  "memo", "mn_debit", "mn_credit", "mn_balance", "us_debit", "us_credit", "us_balance",
)
#if headings != expected { panic("CSV columns do not match the bimonetary ledger") }
#let index(name) = {
  let positions = headings.enumerate().filter(((i, value)) => value == name)
  if positions.len() != 1 { panic("Expected one CSV column named " + name) }
  positions.first().first()
}
#let date-pattern = regex("^[0-9]{4}-[0-9]{2}-[0-9]{2}$")
#let amount-pattern = regex("^-?[0-9]+[.][0-9]{2}$")
#let criteria = none
#let entries = ()
#let account-totals = (:)
#let general-total = none
#for row in rows.slice(1) {
  if row.len() != headings.len() { panic("CSV row has the wrong number of columns") }
  if row.at(index("scope")) != "partial" { panic("Expected partial legacy scope") }
  let kind = row.at(index("record_type"))
  if kind == "criteria" {
    if criteria != none { panic("Duplicate report criteria") }
    criteria = row
  } else if kind == "movement" {
    if (
      row.at(index("account")) == ""
      or row.at(index("account_name")) == ""
      or row.at(index("date")).match(date-pattern) == none
      or row.at(index("subjournal")) == ""
      or row.at(index("voucher")) == ""
    ) {
      panic("Invalid movement identity")
    }
    for field in ("mn_debit", "mn_credit", "mn_balance", "us_debit", "us_credit", "us_balance") {
      if row.at(index(field)).match(amount-pattern) == none { panic("Invalid amount in " + field) }
    }
    entries.push(row)
  } else if kind == "account_total" {
    let code = row.at(index("account"))
    if code == "" or code in account-totals { panic("Invalid or duplicate account total") }
    account-totals.insert(code, row)
  } else if kind == "general_total" {
    if general-total != none { panic("Duplicate general total") }
    general-total = row
  } else {
    panic("Invalid record type " + kind)
  }
}
#if criteria == none { panic("Missing report criteria") }
#if (
  criteria.at(index("account_start")) == ""
  or criteria.at(index("account_end")) == ""
  or criteria.at(index("account_start")) > criteria.at(index("account_end"))
  or (criteria.at(index("glosa")) != "principal" and criteria.at(index("glosa")) != "movimientos")
  ) {
  panic("Invalid report selection")
}
#if criteria.at(index("print_date")) != "S" and criteria.at(index("print_date")) != "N" {
  panic("Invalid print-date option")
}
#if criteria.at(index("print_date")) == "S" and criteria.at(index("report_date")).match(date-pattern) == none {
  panic("Invalid report date")
}
#if general-total == none { panic("Missing general total") }
#for row in rows.slice(1) {
  if row.at(index("record_type")) == "account_total" or row.at(index("record_type")) == "general_total" {
    for field in ("mn_debit", "mn_credit", "mn_balance", "us_debit", "us_credit", "us_balance") {
      if row.at(index(field)).match(amount-pattern) == none { panic("Invalid total in " + field) }
    }
  }
}
#let company = sys.inputs.at("company", default: "")
#let display-rows = rows.slice(1).filter(row => row.at(index("record_type")) != "criteria").map(row => (
  if row.at(index("record_type")) == "movement" { "Movimiento" }
    else if row.at(index("record_type")) == "account_total" { "Total cuenta" }
    else { "Total general" },
  row.at(index("account")),
  row.at(index("account_name")),
  row.at(index("date")),
  row.at(index("currency")),
  row.at(index("exchange_rate")),
  row.at(index("subjournal")),
  row.at(index("voucher")),
  row.at(index("memo")),
  row.at(index("mn_debit")),
  row.at(index("mn_credit")),
  row.at(index("mn_balance")),
  row.at(index("us_debit")),
  row.at(index("us_credit")),
  row.at(index("us_balance")),
))
#set document(title: "Libro Mayor Bimoneda")
#set page(paper: "a3", flipped: true, numbering: "1", margin: (x: 1cm, y: 1cm))
#set text(size: 8pt)
#if company != "" { align(center)[#text(size: 11pt, weight: "bold")[#company]] }
#align(center)[#text(size: 15pt, weight: "bold")[Libro Mayor Bimoneda]]
#align(center)[Cuentas: #criteria.at(index("account_start")) a #criteria.at(index("account_end")) · Glosa: #criteria.at(index("glosa"))]
#if criteria.at(index("print_date")) == "S" { align(right)[Fecha: #criteria.at(index("report_date"))] }
#v(6pt)
#text(fill: red)[Paridad parcial: saldos, orden y presentación requieren comparación con CONCAR.]
#v(8pt)
#if entries.len() == 0 {
  align(center)[No hay movimientos para las cuentas seleccionadas.]
} else {
  table(
    columns: (0.7fr, 0.7fr, 1.2fr, 0.75fr, 0.4fr, 0.55fr, 0.45fr, 0.55fr, 1.4fr, 0.7fr, 0.7fr, 0.75fr, 0.7fr, 0.7fr, 0.75fr),
    align: (left, left, left, left, center, right, center, center, left, right, right, right, right, right, right),
    stroke: none,
    inset: (x: 2pt, y: 3pt),
    table.header(repeat: true,
      [*Tipo*], [*Cuenta*], [*Descripción*], [*Fecha*], [*Moneda*], [*Cambio*], [*Sub.*], [*Comp.*], [*Glosa*],
      [*Debe MN*], [*Haber MN*], [*Saldo MN*], [*Debe US*], [*Haber US*], [*Saldo US*],
    ),
    ..display-rows.map(row => row).flatten(),
  )
}
