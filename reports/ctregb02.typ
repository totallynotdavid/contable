#let source = sys.inputs.at("data", default: none)
#if source == none { panic("Provide --input data=/path/to/ctregb02.csv") }
#let rows = csv(source)
#if rows.len() < 2 { panic("CTREGB02 CSV needs a header and criteria row") }
#let headings = rows.first()
#let expected = (
  "record_type", "month", "account_start", "account_end", "currency", "account",
  "account_name", "annex", "annex_name", "glosa_mode", "spacing", "print_date",
  "report_date", "date", "document_type", "document_number", "document_date",
  "subjournal", "voucher", "glosa", "principal_glosa", "movement_glosa",
  "mn_debit", "mn_credit", "us_debit", "us_credit", "mn_opening_balance",
  "mn_running_balance", "us_opening_balance", "us_running_balance", "scope",
)
#if headings != expected { panic("CSV columns do not match the CTREGB02 workpaper") }
#let index(name) = {
  let positions = headings.enumerate().filter(((i, value)) => value == name)
  if positions.len() != 1 { panic("Expected one CSV column named " + name) }
  positions.first().first()
}
#let kind-column = index("record_type")
#let amount-pattern = regex("^-?[0-9]+[.][0-9]{2}$")
#let date-pattern = regex("^[0-9]{4}-[0-9]{2}-[0-9]{2}$")
#let criteria = none
#let detail-rows = ()
#for row in rows.slice(1) {
  if row.len() != headings.len() { panic("CSV row has the wrong number of columns") }
  if row.at(index("scope")) != "partial" { panic("Expected partial legacy scope") }
  let kind = row.at(kind-column)
  if kind == "criteria" {
    if criteria != none { panic("Duplicate report criteria") }
    criteria = row
  } else if kind in ("opening_balance", "movement", "account_annex_total") {
    if criteria == none { panic("Report criteria must precede ledger rows") }
    if row.at(index("account")) == "" or row.at(index("account_name")) == "" {
      panic("A named account is required")
    }
    if kind == "movement" and row.at(index("date")).match(date-pattern) == none {
      panic("Invalid voucher date")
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
    detail-rows.push(row)
  } else {
    panic("Invalid record type " + kind)
  }
}
#if criteria == none { panic("Missing report criteria") }
#if detail-rows.len() == 0 { panic("Missing account and annex rows") }
#if criteria.at(index("month")).match(regex("^[0-9]{4}-(0[1-9]|1[0-2])$")) == none {
  panic("Invalid report month")
}
#if criteria.at(index("currency")) not in ("MN", "US", "XX") { panic("Invalid currency") }
#if criteria.at(index("glosa_mode")) not in ("principal", "movimientos", "ambas") {
  panic("Invalid glosa mode")
}
#if criteria.at(index("spacing")) not in ("1", "2") { panic("Invalid line spacing") }
#if criteria.at(index("print_date")) not in ("S", "N") { panic("Invalid print-date option") }
#if criteria.at(index("print_date")) == "S" and criteria.at(index("report_date")).match(date-pattern) == none {
  panic("Invalid report date")
}
#let currencies = if criteria.at(index("currency")) == "XX" { ("MN", "US") } else { (criteria.at(index("currency")),) }
#let company = sys.inputs.at("company", default: "")
#let row-cells(row) = {
  let kind = row.at(kind-column)
  if kind == "opening_balance" {
    (
      [#row.at(index("account"))], [#row.at(index("account_name"))],
      [#row.at(index("annex"))], [#row.at(index("annex_name"))],
      [], [], [], [], [], [SALDO ANTERIOR],
      ..currencies.map(currency => if currency == "MN" {
        ([], [], [#row.at(index("mn_opening_balance"))])
      } else {
        ([], [], [#row.at(index("us_opening_balance"))])
      }).flatten(),
    )
  } else if kind == "account_annex_total" {
    (
      [#row.at(index("account"))], [#row.at(index("account_name"))],
      [#row.at(index("annex"))], [#row.at(index("annex_name"))],
      [], [], [], [], [], [TOTAL CUENTA-ANEXO],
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
      [#row.at(index("account"))], [#row.at(index("account_name"))],
      [#row.at(index("annex"))], [#row.at(index("annex_name"))],
      [#row.at(index("date"))],
      [#row.at(index("document_type")) #row.at(index("document_number"))],
      [#row.at(index("document_date"))], [#row.at(index("subjournal"))],
      [#row.at(index("voucher"))], [#row.at(index("glosa"))],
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
#set document(title: "Libro Bancos por Cuenta-Anexo")
#set page(paper: "a3", flipped: true, numbering: "1", margin: (x: 0.8cm, y: 0.8cm))
#set text(size: 7pt)
#if company != "" { align(center)[#text(size: 11pt, weight: "bold")[#company]] }
#align(center)[#text(size: 14pt, weight: "bold")[LIBRO BANCOS POR CUENTA-ANEXO · CTREGB02]]
#align(center)[Mes: #criteria.at(index("month")) · Cuentas: #criteria.at(index("account_start"))–#criteria.at(index("account_end")) · Moneda: #criteria.at(index("currency"))]
#align(center)[Glosa: #criteria.at(index("glosa_mode"))]
#if criteria.at(index("print_date")) == "S" { align(right)[Fecha del sistema (UTC): #criteria.at(index("report_date"))] }
#v(5pt)
#text(fill: red)[Paridad parcial. El manual y el ejecutable recuperado confirman filtros y columnas; las fórmulas de saldo y la disposición impresa heredada no están verificadas.]
#v(6pt)
#let amount-columns = currencies.len() * 3
#let row-gap = if criteria.at(index("spacing")) == "2" { 5pt } else { 2pt }
#table(
  columns: (0.45in, 1.1in, 0.45in, 1.1in, 0.7in, 0.8in, 0.7in, 0.45in, 0.55in, 2fr, ..range(0, amount-columns).map(_ => 0.75in)),
  align: (left, left, left, left, left, left, left, left, left, left, ..range(0, amount-columns).map(_ => right)),
  stroke: none,
  inset: (x: 2pt, y: row-gap),
  table.header(repeat: true,
    [*Cuenta*], [*Nombre cuenta*], [*Anexo*], [*Nombre anexo*], [*Fecha comp.*],
    [*Documento*], [*Fecha doc.*], [*SD*], [*Comprobante*], [*Glosa*],
    ..currencies.map(currency => ([*Debe #currency*], [*Haber #currency*], [*Saldo #currency*])).flatten(),
  ),
  ..detail-rows.map(row => row-cells(row)).flatten(),
)
