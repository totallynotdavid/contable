#let source = sys.inputs.at("data", default: none)
#if source == none { panic("Provide --input data=/path/to/ctregb03.csv") }
#let rows = csv(source)
#if rows.len() < 2 { panic("CTREGB03 CSV needs a header and report rows") }
#let headings = rows.first()
#let expected = (
  "record_type", "month", "account_start", "account_end", "currency", "glosa_mode",
  "contra_summary", "print_date", "extended_company", "report_date", "account",
  "account_name", "date", "document_type", "document_number", "document_date",
  "subjournal", "voucher", "glosa", "principal_glosa", "movement_glosa",
  "contra_accounts", "mn_debit", "mn_credit", "us_debit", "us_credit",
  "mn_opening_balance", "mn_running_balance", "us_opening_balance",
  "us_running_balance", "contra_account", "contra_account_name", "contra_mn_debit",
  "contra_mn_credit", "contra_us_debit", "contra_us_credit", "contra_mn_balance",
  "contra_us_balance", "scope",
)
#if headings != expected { panic("CSV columns do not match the CTREGB03 workpaper") }
#let index(name) = {
  let positions = headings.enumerate().filter(((i, value)) => value == name)
  if positions.len() != 1 { panic("Expected one CSV column named " + name) }
  positions.first().first()
}
#let kind-column = index("record_type")
#let amount-pattern = regex("^-?[0-9]+[.][0-9]{2}$")
#let date-pattern = regex("^[0-9]{4}-[0-9]{2}-[0-9]{2}$")
#let criteria = none
#let data-rows = ()
#for row in rows.slice(1) {
  if row.len() != headings.len() { panic("CSV row has the wrong number of columns") }
  if row.at(index("scope")) != "partial" { panic("Expected partial legacy scope") }
  let kind = row.at(kind-column)
  if kind == "criteria" {
    if criteria != none { panic("Duplicate report criteria") }
    criteria = row
  } else if kind in ("opening_balance", "movement", "account_total", "contra_summary") {
    if criteria == none { panic("Report criteria must precede ledger rows") }
    if row.at(index("account")) != "" and row.at(index("account_name")) == "" {
      panic("A named account is required")
    }
    if kind == "movement" and row.at(index("date")).match(date-pattern) == none {
      panic("Invalid voucher date")
    }
    for name in (
      "mn_debit", "mn_credit", "us_debit", "us_credit", "mn_opening_balance",
      "mn_running_balance", "us_opening_balance", "us_running_balance",
      "contra_mn_debit", "contra_mn_credit", "contra_us_debit", "contra_us_credit",
      "contra_mn_balance", "contra_us_balance",
    ) {
      let value = row.at(index(name))
      if value != "" and value.match(amount-pattern) == none {
        panic("Invalid amount in " + name)
      }
    }
    data-rows.push(row)
  } else {
    panic("Invalid record type " + kind)
  }
}
#if criteria == none { panic("Missing report criteria") }
#if criteria.at(index("month")).match(regex("^[0-9]{4}-(0[1-9]|1[0-2])$")) == none {
  panic("Invalid report month")
}
#if criteria.at(index("currency")) not in ("MN", "US", "XX") { panic("Invalid currency") }
#if criteria.at(index("glosa_mode")) not in ("principal", "movimientos", "ambas") {
  panic("Invalid glosa mode")
}
#if criteria.at(index("contra_summary")) not in ("S", "N") { panic("Invalid contra summary option") }
#if criteria.at(index("print_date")) not in ("S", "N") { panic("Invalid print-date option") }
#if criteria.at(index("extended_company")) not in ("S", "N") { panic("Invalid extended-company option") }
#if criteria.at(index("print_date")) == "S" and criteria.at(index("report_date")).match(date-pattern) == none {
  panic("Invalid report date")
}
#let currencies = if criteria.at(index("currency")) == "XX" { ("MN", "US") } else { (criteria.at(index("currency")),) }
#let company = sys.inputs.at("company", default: "")
#let extended-company = sys.inputs.at("company_extended", default: company)
#let company-name = if criteria.at(index("extended_company")) == "S" { extended-company } else { company }
#let ledger-rows = data-rows.filter(row => row.at(kind-column) != "contra_summary")
#let summary-rows = data-rows.filter(row => row.at(kind-column) == "contra_summary")
#if ledger-rows.len() == 0 { panic("Missing account ledger rows") }
#set document(title: "Libro Caja General")
#set page(paper: "a3", flipped: true, numbering: "1", margin: (x: 0.8cm, y: 0.8cm))
#set text(size: 7pt)
#if company-name != "" { align(center)[#text(size: 11pt, weight: "bold")[#company-name]] }
#align(center)[#text(size: 14pt, weight: "bold")[LIBRO CAJA GENERAL · CTREGB03]]
#align(center)[Mes: #criteria.at(index("month")) · Cuentas: #criteria.at(index("account_start"))–#criteria.at(index("account_end")) · Moneda: #criteria.at(index("currency"))]
#align(center)[Glosa: #criteria.at(index("glosa_mode")) · Resumen contra cuenta: #criteria.at(index("contra_summary"))]
#if criteria.at(index("print_date")) == "S" { align(right)[Fecha del sistema (UTC): #criteria.at(index("report_date"))] }
#v(5pt)
#text(fill: red)[Paridad parcial. El formulario recuperado confirma filtros y opciones; los cálculos de saldo, la vinculación de contracuentas y la disposición impresa heredada no están verificados.]
#v(6pt)
#let row-cells(row) = {
  let kind = row.at(kind-column)
  let account = if row.at(index("account")) == "" { "" } else {
    row.at(index("account")) + " · " + row.at(index("account_name"))
  }
  if kind == "opening_balance" {
    (
      [], [], [], [], [#account], [SALDO ANTERIOR], [],
      ..currencies.map(currency => if currency == "MN" {
        ([], [], [#row.at(index("mn_opening_balance"))])
      } else {
        ([], [], [#row.at(index("us_opening_balance"))])
      }).flatten(),
    )
  } else if kind == "account_total" {
    (
      [], [], [], [], [#account], [TOTAL CUENTA], [],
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
      [#row.at(index("date"))],
      [#row.at(index("subjournal")) / #row.at(index("voucher"))],
      [#row.at(index("document_type")) #row.at(index("document_number"))],
      [#row.at(index("document_date"))], [#account], [#row.at(index("glosa"))],
      [#row.at(index("contra_accounts"))],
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
#table(
  columns: (0.7in, 0.65in, 0.85in, 0.7in, 1.3in, 2fr, 1.0in, ..range(0, currencies.len() * 3).map(_ => 0.75in)),
  align: (left, left, left, left, left, left, left, ..range(0, currencies.len() * 3).map(_ => right)),
  stroke: none,
  inset: (x: 2pt, y: 2pt),
  table.header(repeat: true,
    [*Fecha*], [*Subdiario / comp.*], [*Documento*], [*Fecha doc.*], [*Cuenta*],
    [*Concepto*], [*Contra cuenta*],
    ..currencies.map(currency => ([*Debe #currency*], [*Haber #currency*], [*Saldo #currency*])).flatten(),
  ),
  ..ledger-rows.map(row => row-cells(row)).flatten(),
)
#if criteria.at(index("contra_summary")) == "S" {
  [
  #pagebreak()
  #align(center)[#text(size: 12pt, weight: "bold")[RESUMEN POR CONTRA CUENTA]]
  #table(
    columns: (0.9in, 2fr, ..range(0, currencies.len() * 3).map(_ => 0.8in)),
    align: (left, left, ..range(0, currencies.len() * 3).map(_ => right)),
    stroke: none,
    inset: (x: 3pt, y: 3pt),
    table.header(repeat: true,
      [*Cuenta contra*], [*Descripción*],
      ..currencies.map(currency => ([*Debe #currency*], [*Haber #currency*], [*Saldo #currency*])).flatten(),
    ),
    ..summary-rows.map(row => (
      [#row.at(index("contra_account"))], [#row.at(index("contra_account_name"))],
      ..currencies.map(currency => if currency == "MN" {
        (
          [#row.at(index("contra_mn_debit"))], [#row.at(index("contra_mn_credit"))],
          [#row.at(index("contra_mn_balance"))],
        )
      } else {
        (
          [#row.at(index("contra_us_debit"))], [#row.at(index("contra_us_credit"))],
          [#row.at(index("contra_us_balance"))],
        )
      }).flatten(),
    )).flatten(),
  )]
}
