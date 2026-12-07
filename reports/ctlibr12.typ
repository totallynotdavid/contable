#let source = sys.inputs.at("data", default: none)
#if source == none { panic("Provide --input data=/path/to/ctlibr12.csv") }
#let rows = csv(source)
#if rows.len() == 0 { panic("The CSV is empty") }
#let headings = rows.first()
#let expected = (
  "record_type", "period", "bank_code", "bank_name", "financial_entity",
  "account_number", "ledger_account", "currency", "glosa", "extended_name",
  "print_date", "report_date", "date", "subjournal", "voucher", "payment_method",
  "bank_reference", "memo", "related_accounts", "counterparty_name", "counterparty_ruc",
  "debit", "credit", "opening_balance", "running_balance", "closing_balance", "scope",
)
#if headings != expected { panic("CSV columns do not match the CTLIBR12 workpaper") }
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
#let general-total = none
#for row in rows.slice(1) {
  if row.len() != headings.len() { panic("CSV row has the wrong number of columns") }
  let kind = row.at(record-type)
  if row.at(index("scope")) != "partial" { panic("Expected partial legacy scope") }
  if kind == "criteria" {
    if criteria != none { panic("Duplicate report criteria") }
    criteria = row
  } else if kind == "opening_balance" or kind == "movement" or kind == "account_total" {
    if criteria == none { panic("Report criteria must precede ledger rows") }
    if row.at(index("ledger_account")).match(account-pattern) == none {
      panic("A class-10 ledger account is required")
    }
    if kind == "movement" {
      if row.at(index("date")).match(date-pattern) == none { panic("Invalid movement date") }
      for name in ("debit", "credit", "running_balance") {
        if row.at(index(name)).match(amount-pattern) == none { panic("Invalid amount") }
      }
    } else if kind == "opening_balance" {
      if row.at(index("opening_balance")).match(amount-pattern) == none {
        panic("Invalid opening balance")
      }
    } else {
      for name in ("debit", "credit", "opening_balance", "closing_balance") {
        if row.at(index(name)).match(amount-pattern) == none { panic("Invalid account total") }
      }
    }
    ledger-rows.push(row)
  } else if kind == "general_total" {
    if general-total != none { panic("Duplicate general total") }
    for name in ("debit", "credit", "opening_balance", "closing_balance") {
      if row.at(index(name)).match(amount-pattern) == none { panic("Invalid general total") }
    }
    general-total = row
  } else {
    panic("Invalid record type " + kind)
  }
}
#if criteria == none { panic("Missing report criteria") }
#if general-total == none { panic("Missing general total") }
#if criteria.at(index("period")).match(regex("^[0-9]{4}-(0[1-9]|1[0-2])$")) == none {
  panic("Invalid report month")
}
#if criteria.at(index("currency")) != "MN" and criteria.at(index("currency")) != "US" {
  panic("Invalid currency")
}
#if criteria.at(index("glosa")) != "principal" and criteria.at(index("glosa")) != "movimientos" {
  panic("Invalid glosa")
}
#for name in ("extended_name", "print_date") {
  if criteria.at(index(name)) != "S" and criteria.at(index(name)) != "N" {
    panic("Invalid report option " + name)
  }
}
#if criteria.at(index("print_date")) == "S" and criteria.at(index("report_date")).match(date-pattern) == none {
  panic("Invalid report date")
}
#if criteria.at(index("bank_code")) == "" or criteria.at(index("bank_name")) == "" or criteria.at(index("account_number")) == "" {
  panic("Bank account header data is required")
}
#let company = sys.inputs.at("company", default: "")
#let company-extended = sys.inputs.at("company_extended", default: "")
#let title-name = if criteria.at(index("extended_name")) == "S" and company-extended != "" {
  company-extended
} else {
  company
}
#let display-rows = ledger-rows.map(row => {
  let kind = row.at(record-type)
  if kind == "opening_balance" {
    (
      "",
      "",
      "",
      "SALDO INICIAL",
      "",
      "",
      "",
      "",
      "",
      "",
      row.at(index("opening_balance")),
    )
  } else if kind == "account_total" {
    (
      "",
      "",
      "",
      "TOTAL CUENTA",
      "",
      "",
      "",
      "",
      row.at(index("debit")),
      row.at(index("credit")),
      row.at(index("closing_balance")),
    )
  } else {
    (
      row.at(index("date")),
      row.at(index("voucher")),
      row.at(index("payment_method")),
      row.at(index("memo")),
      row.at(index("counterparty_name")),
      row.at(index("counterparty_ruc")),
      row.at(index("bank_reference")),
      row.at(index("related_accounts")),
      row.at(index("debit")),
      row.at(index("credit")),
      row.at(index("running_balance")),
    )
  }
})
#set document(title: "Formato 1.2 · Libro Caja y Bancos")
#set page(paper: "a4", flipped: true, numbering: "1", margin: (x: 0.8cm, y: 1cm))
#set text(size: 8pt)
#if title-name != "" { align(center)[#text(size: 11pt, weight: "bold")[#title-name]] }
#align(center)[#text(size: 14pt, weight: "bold")[Formato 1.2 · Libro Caja y Bancos — Cuenta corriente]]
#align(center)[CTLIBR12 · Período: #criteria.at(index("period")) · Moneda: #criteria.at(index("currency"))]
#align(center)[Banco: #criteria.at(index("bank_name")) · Entidad: #criteria.at(index("financial_entity")) · Cuenta: #criteria.at(index("account_number"))]
#align(center)[Cuenta contable: #criteria.at(index("ledger_account")) · Glosa: #criteria.at(index("glosa"))]
#if criteria.at(index("print_date")) == "S" { align(right)[Fecha: #criteria.at(index("report_date"))] }
#v(5pt)
#text(fill: red)[Paridad parcial. Este informe legible no genera el archivo PLE SUNAT ni valida los códigos de sus tablas.]
#v(8pt)
#if ledger-rows.len() == 0 {
  align(center)[No hay saldos ni movimientos de cuenta corriente en el período seleccionado.]
} else {
  table(
    columns: (0.7in, 0.65in, 0.4in, 1.2fr, 0.9fr, 0.75in, 0.65in, 0.9fr, 0.55in, 0.55in, 0.65in),
    align: (left, left, left, left, left, left, left, left, right, right, right),
    stroke: none,
    inset: (x: 3pt, y: 2.5pt),
    table.header(
      repeat: true,
      [*Fecha*], [*Comprobante*], [*Medio*], [*Descripción*], [*Girador o beneficiario*],
      [*RUC/ID*], [*Doc. banco*], [*Cta. relacionada*], [*Debe*], [*Haber*], [*Saldo*],
    ),
    ..display-rows.map(row => row).flatten(),
  )
}
#v(10pt)
#table(
  columns: (1fr, 0.8fr, 0.8fr, 0.8fr, 0.8fr),
  align: (left, right, right, right, right),
  stroke: none,
  inset: (x: 3pt, y: 2.5pt),
  table.header(
    [*Total general*], [*Saldo inicial*], [*Debe*], [*Haber*], [*Saldo final*],
  ),
  table.hline(),
  [*Cuenta corriente*],
  [*#general-total.at(index("opening_balance"))*],
  [*#general-total.at(index("debit"))*],
  [*#general-total.at(index("credit"))*],
  [*#general-total.at(index("closing_balance"))*],
)
