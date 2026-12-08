#let source = sys.inputs.at("data", default: none)
#if source == none { panic("Provide --input data=/path/to/ctregb04.csv") }
#let rows = csv(source)
#if rows.len() < 2 { panic("CTREGB04 CSV needs a header and report rows") }
#let headings = rows.first()
#let expected = (
  "record_type", "month", "account_start", "account_end", "report_currency",
  "glosa_mode", "spacing", "print_date", "report_date", "account", "account_name",
  "date", "document_type", "document_number", "document_date", "subjournal", "voucher",
  "currency_code", "glosa", "principal_glosa", "movement_glosa", "reference_subjournal",
  "reference_voucher", "exchange_rate", "mn_debit", "mn_credit", "us_debit", "us_credit",
  "mn_opening_balance", "mn_running_balance", "us_opening_balance", "us_running_balance",
  "scope",
)
#if headings != expected { panic("CSV columns do not match the CTREGB04 workpaper") }
#let index(name) = {
  let positions = headings.enumerate().filter(((i, value)) => value == name)
  if positions.len() != 1 { panic("Expected one CSV column named " + name) }
  positions.first().first()
}
#let kind-column = index("record_type")
#let amount-pattern = regex("^-?[0-9]+[.][0-9]{2}$")
#let date-pattern = regex("^[0-9]{4}-[0-9]{2}-[0-9]{2}$")
#let criteria = none
#let ledger-rows = ()
#for row in rows.slice(1) {
  if row.len() != headings.len() { panic("CSV row has the wrong number of columns") }
  if row.at(index("scope")) != "partial" { panic("Expected partial legacy scope") }
  let kind = row.at(kind-column)
  if kind == "criteria" {
    if criteria != none { panic("Duplicate report criteria") }
    criteria = row
  } else if kind in ("opening_balance", "movement", "account_total") {
    if criteria == none { panic("Report criteria must precede ledger rows") }
    if row.at(index("account")) == "" or row.at(index("account_name")) == "" {
      panic("A named account is required")
    }
    if kind == "movement" {
      if row.at(index("date")).match(date-pattern) == none { panic("Invalid voucher date") }
      if row.at(index("currency_code")) not in ("MN", "US") { panic("Invalid line currency") }
    }
    for name in (
      "mn_debit", "mn_credit", "us_debit", "us_credit", "mn_opening_balance",
      "mn_running_balance", "us_opening_balance", "us_running_balance",
    ) {
      let value = row.at(index(name))
      if value != "" and value.match(amount-pattern) == none {
        panic("Invalid amount in " + name)
      }
    }
    ledger-rows.push(row)
  } else {
    panic("Invalid record type " + kind)
  }
}
#if criteria == none { panic("Missing report criteria") }
#if ledger-rows.len() == 0 { panic("Missing account ledger rows") }
#if criteria.at(index("month")).match(regex("^[0-9]{4}-(0[1-9]|1[0-2])$")) == none {
  panic("Invalid report month")
}
#if criteria.at(index("report_currency")) not in ("MN", "US", "XX") {
  panic("Invalid report currency")
}
#if criteria.at(index("glosa_mode")) not in ("principal", "movimientos", "ambas") {
  panic("Invalid glosa mode")
}
#if criteria.at(index("spacing")) not in ("1", "2") { panic("Invalid line spacing") }
#if criteria.at(index("print_date")) not in ("S", "N") { panic("Invalid print-date option") }
#if criteria.at(index("print_date")) == "S" and criteria.at(index("report_date")).match(date-pattern) == none {
  panic("Invalid report date")
}
#let currencies = if criteria.at(index("report_currency")) == "XX" { ("MN", "US") } else { (criteria.at(index("report_currency")),) }
#let company = sys.inputs.at("company", default: "")
#let row-cells(row) = {
  let kind = row.at(kind-column)
  let account = row.at(index("account")) + " · " + row.at(index("account_name"))
  if kind == "opening_balance" {
    (
      [], [#account], [], [], [], [], [SALDO ANTERIOR], [], [],
      ..currencies.map(currency => if currency == "MN" {
        ([], [], [#row.at(index("mn_opening_balance"))])
      } else {
        ([], [], [#row.at(index("us_opening_balance"))])
      }).flatten(),
    )
  } else if kind == "account_total" {
    (
      [], [#account], [], [], [], [], [TOTAL CUENTA], [], [],
      ..currencies.map(currency => if currency == "MN" {
        (
          [#row.at(index("mn_debit"))], [#row.at(index("mn_credit"))],
          [#row.at(index("mn_running_balance"))],
        )
      } else {
        (
          [#row.at(index("us_debit"))], [#row.at(index("us_credit"))],
          [#row.at(index("us_running_balance"))],
        )
      }).flatten(),
    )
  } else {
    (
      [#row.at(index("date"))], [#account],
      [#row.at(index("document_type")) #row.at(index("document_number"))],
      [#row.at(index("document_date"))],
      [#row.at(index("subjournal")) / #row.at(index("voucher"))],
      [#row.at(index("currency_code"))], [#row.at(index("glosa"))],
      [#row.at(index("reference_subjournal")) / #row.at(index("reference_voucher"))],
      [#row.at(index("exchange_rate"))],
      ..currencies.map(currency => if currency == "MN" {
        (
          [#row.at(index("mn_debit"))], [#row.at(index("mn_credit"))],
          [#row.at(index("mn_running_balance"))],
        )
      } else {
        (
          [#row.at(index("us_debit"))], [#row.at(index("us_credit"))],
          [#row.at(index("us_running_balance"))],
        )
      }).flatten(),
    )
  }
}
#set document(title: "Libro Bancos con Voucher Referencial")
#set page(paper: "a3", flipped: true, numbering: "1", margin: (x: 0.8cm, y: 0.8cm))
#set text(size: 7pt)
#if company != "" { align(center)[#text(size: 11pt, weight: "bold")[#company]] }
#align(center)[#text(size: 14pt, weight: "bold")[LIBRO BANCOS CON VOUCHER REFERENCIAL · CTREGB04]]
#align(center)[Mes: #criteria.at(index("month")) · Cuentas: #criteria.at(index("account_start"))–#criteria.at(index("account_end")) · Moneda: #criteria.at(index("report_currency"))]
#align(center)[Glosa: #criteria.at(index("glosa_mode"))]
#if criteria.at(index("print_date")) == "S" { align(right)[Fecha del sistema (UTC): #criteria.at(index("report_date"))] }
#v(5pt)
#text(fill: red)[Paridad parcial. El formulario confirma filtros, monedas, espaciado y columnas de referencia; el cálculo de saldos, el vínculo del voucher referencial y la disposición impresa no están verificados.]
#v(6pt)
#let row-gap = if criteria.at(index("spacing")) == "2" { 4pt } else { 2pt }
#table(
  columns: (0.65in, 1.2in, 0.9in, 0.65in, 0.7in, 0.35in, 2fr, 0.7in, 0.65in, ..range(0, currencies.len() * 3).map(_ => 0.75in)),
  align: (left, left, left, left, left, left, left, left, left, ..range(0, currencies.len() * 3).map(_ => right)),
  stroke: none,
  inset: (x: 2pt, y: row-gap),
  table.header(repeat: true,
    [*Fecha*], [*Cuenta*], [*Documento*], [*Fecha doc.*], [*Subdiario / comp.*], [*MO*],
    [*Glosa*], [*Comp. referencial*], [*T. cambio*],
    ..currencies.map(currency => ([*Debe #currency*], [*Haber #currency*], [*Saldo #currency*])).flatten(),
  ),
  ..ledger-rows.map(row => row-cells(row)).flatten(),
)
