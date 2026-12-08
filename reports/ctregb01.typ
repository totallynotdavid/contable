#let source = sys.inputs.at("data", default: none)
#if source == none { panic("Provide --input data=/path/to/ctregb01.csv") }
#let rows = csv(source)
#if rows.len() == 0 { panic("The CSV is empty") }
#let headings = rows.first()
#let expected = (
  "record_type", "month", "currency", "account", "account_name", "glosa_mode",
  "print_date", "report_date", "date", "subjournal", "voucher", "glosa",
  "principal_glosa", "movement_glosa", "debit", "credit", "opening_balance",
  "running_balance", "scope",
)
#if headings != expected { panic("CSV columns do not match the CTREGB01 workpaper") }
#let index(name) = {
  let positions = headings.enumerate().filter(((i, value)) => value == name)
  if positions.len() != 1 { panic("Expected one CSV column named " + name) }
  positions.first().first()
}
#let record-type = index("record_type")
#let amount-pattern = regex("^-?[0-9]+[.][0-9]{2}$")
#let account-pattern = regex("^10[0-9]{0,6}$")
#let date-pattern = regex("^[0-9]{4}-[0-9]{2}-[0-9]{2}$")
#let criteria = none
#let ledger-rows = ()
#for row in rows.slice(1) {
  if row.len() != headings.len() { panic("CSV row has the wrong number of columns") }
  let kind = row.at(record-type)
  if row.at(index("scope")) != "partial" { panic("Expected partial legacy scope") }
  if kind == "criteria" {
    if criteria != none { panic("Duplicate report criteria") }
    criteria = row
  } else if kind == "opening_balance" or kind == "movement" or kind == "account_total" {
    if criteria == none { panic("Report criteria must precede ledger rows") }
    if row.at(index("account")).match(account-pattern) == none or row.at(index("account_name")) == "" {
      panic("A named class-10 account is required")
    }
    if kind == "movement" {
      if row.at(index("date")).match(date-pattern) == none { panic("Invalid movement date") }
      for name in ("debit", "credit", "running_balance") {
        if row.at(index(name)).match(amount-pattern) == none { panic("Invalid movement amount") }
      }
    } else if kind == "opening_balance" {
      if row.at(index("opening_balance")).match(amount-pattern) == none {
        panic("Invalid opening balance")
      }
    } else {
      for name in ("debit", "credit", "opening_balance", "running_balance") {
        if row.at(index(name)).match(amount-pattern) == none { panic("Invalid account total") }
      }
    }
    ledger-rows.push(row)
  } else {
    panic("Invalid record type " + kind)
  }
}
#if criteria == none { panic("Missing report criteria") }
#if ledger-rows.len() < 2 { panic("Missing opening balance or account total") }
#if criteria.at(index("month")).match(regex("^[0-9]{4}-(0[1-9]|1[0-2])$")) == none {
  panic("Invalid report month")
}
#if criteria.at(index("currency")) != "MN" and criteria.at(index("currency")) != "US" {
  panic("Invalid currency")
}
#if criteria.at(index("glosa_mode")) != "principal" and criteria.at(index("glosa_mode")) != "movimientos" and criteria.at(index("glosa_mode")) != "ambas" {
  panic("Invalid glosa mode")
}
#if criteria.at(index("print_date")) != "S" and criteria.at(index("print_date")) != "N" {
  panic("Invalid print-date option")
}
#if criteria.at(index("print_date")) == "S" and criteria.at(index("report_date")).match(date-pattern) == none {
  panic("Invalid report date")
}
#let company = sys.inputs.at("company", default: "")
#set document(title: "Libro Caja")
#set page(paper: "a4", flipped: true, numbering: "1", margin: (x: 1cm, y: 1cm))
#set text(size: 9pt)
#if company != "" { align(center)[#text(size: 11pt, weight: "bold")[#company]] }
#align(center)[#text(size: 14pt, weight: "bold")[LIBRO CAJA]]
#align(center)[CTREGB01 · Mes: #criteria.at(index("month")) · Cuenta: #criteria.at(index("account")) · #criteria.at(index("account_name")) · Moneda: #criteria.at(index("currency"))]
#align(center)[Glosa: #criteria.at(index("glosa_mode"))]
#if criteria.at(index("print_date")) == "S" { align(right)[Fecha del sistema (UTC): #criteria.at(index("report_date"))] }
#v(5pt)
#text(fill: red)[Paridad parcial. Se emite un informe CSV/Typst; la disposición impresa heredada no está verificada.]
#v(8pt)
#let display-rows = ledger-rows.map(row => {
  let kind = row.at(record-type)
  if kind == "opening_balance" {
    ("", "", "", "SALDO ANTERIOR", "", "", row.at(index("opening_balance")))
  } else if kind == "account_total" {
    ("", "", "", "SALDO FINAL", row.at(index("debit")), row.at(index("credit")), row.at(index("running_balance")))
  } else {
    (
      row.at(index("date")), row.at(index("subjournal")), row.at(index("voucher")),
      row.at(index("glosa")), row.at(index("debit")), row.at(index("credit")),
      row.at(index("running_balance")),
    )
  }
})
#table(
  columns: (0.85in, 0.6in, 0.75in, 2fr, 0.85in, 0.85in, 0.9in),
  align: (left, left, left, left, right, right, right),
  stroke: none,
  inset: (x: 4pt, y: 3pt),
  table.header(repeat: true, [*Fecha*], [*Subdiario*], [*Comprobante*], [*Concepto*], [*Debe*], [*Haber*], [*Saldo*]),
  ..display-rows.map(row => row).flatten(),
)
