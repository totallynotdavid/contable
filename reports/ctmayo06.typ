#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/ctmayo06.csv") }
#let rows = csv(source)
#if rows.len() < 2 { panic("The CSV needs a header and criteria row") }
#let headings = rows.first()
#let expected = (
  "record_type", "parity", "currency", "month", "account_start",
  "account_end", "split_by_class", "heading_mode", "line_spacing",
  "account_class", "account", "account_name", "debit", "credit", "net",
)
#if headings != expected { panic("CSV columns do not match CTMAYO06 workpaper") }
#let index(name) = {
  let positions = headings.enumerate().filter(((i, value)) => value == name)
  if positions.len() != 1 { panic("Expected one CSV column named " + name) }
  positions.first().first()
}
#let criteria = rows.at(1)
#if criteria.len() != headings.len() or criteria.at(index("record_type")) != "criteria" {
  panic("CTMAYO06 criteria row must follow the header")
}
#let month-pattern = regex("^[0-9]{4}-(0[1-9]|1[0-2])$")
#if (
  criteria.at(index("parity")) != "partial"
  or not (criteria.at(index("currency")) == "MN" or criteria.at(index("currency")) == "US")
  or criteria.at(index("month")).match(month-pattern) == none
  or not (criteria.at(index("split_by_class")) == "S" or criteria.at(index("split_by_class")) == "N")
  or not (criteria.at(index("heading_mode")) == "standard" or criteria.at(index("heading_mode")) == "6.1")
  or not (criteria.at(index("line_spacing")) == "1" or criteria.at(index("line_spacing")) == "2")
) { panic("Invalid CTMAYO06 criteria") }

#let report-rows = rows.slice(2)
#let class-sections = ()
#let current-class = none
#let current-accounts = ()
#let current-total = none
#let accounts = ()
#let grand-total = none
#let seen-grand-total = false
#for row in report-rows {
  if row.len() != headings.len() { panic("CTMAYO06 row has the wrong number of columns") }
  if row.at(index("parity")) != "partial" { panic("CTMAYO06 row has an invalid parity value") }
  let record-type = row.at(index("record_type"))
  if record-type == "class_header" {
    if criteria.at(index("split_by_class")) != "S" or row.at(index("account_class")) == "" {
      panic("Unexpected CTMAYO06 class header")
    }
    if current-class != none {
      if current-total == none { panic("CTMAYO06 class is missing its subtotal") }
      class-sections.push((current-class, current-accounts, current-total))
    }
    current-class = row.at(index("account_class"))
    current-accounts = ()
    current-total = none
  } else if record-type == "account" {
    if row.at(index("account")) == "" or row.at(index("account_name")) == "" {
      panic("CTMAYO06 account row needs an account and name")
    }
    if criteria.at(index("split_by_class")) == "S" {
      if current-class == none or row.at(index("account_class")) != current-class {
        panic("CTMAYO06 account row does not match its class")
      }
      current-accounts.push(row)
    } else {
      accounts.push(row)
    }
  } else if record-type == "class_total" {
    if current-class == none or row.at(index("account_class")) != current-class or current-total != none {
      panic("Unexpected CTMAYO06 class subtotal")
    }
    current-total = row
  } else if record-type == "grand_total" {
    if seen-grand-total or row != report-rows.last() { panic("CTMAYO06 grand total must be final and unique") }
    seen-grand-total = true
    grand-total = row
  } else {
    panic("Unknown CTMAYO06 row type")
  }
}
#if current-class != none {
  if current-total == none { panic("CTMAYO06 class is missing its subtotal") }
  class-sections.push((current-class, current-accounts, current-total))
}
#if grand-total == none { panic("CTMAYO06 grand total is required") }

#let currency = criteria.at(index("currency"))
#let month = criteria.at(index("month"))
#let heading-mode = criteria.at(index("heading_mode"))
#let line-spacing = criteria.at(index("line_spacing"))
#let inset-y = if line-spacing == "1" { 2pt } else { 4pt }
#let display(value) = if value == "" { "—" } else { value }
#let account-table(account-rows) = table(
  columns: (1fr, 3fr, 1fr, 1fr, 1fr),
  stroke: 0.4pt,
  inset: (x: 3pt, y: inset-y),
  table.header(
    repeat: true,
    [*Cuenta*], [*Nombre*], [*Debe*], [*Haber*], [*Saldo neto*],
  ),
  ..account-rows.map(row => (
    row.at(index("account")),
    row.at(index("account_name")),
    row.at(index("debit")),
    row.at(index("credit")),
    row.at(index("net")),
  )).flatten(),
)

#set document(title: "Reporte Mayor Resumen")
#set page(paper: "a4", margin: (x: 1.4cm, y: 1.3cm))
#set text(size: 9pt)
#align(center)[
  #text(size: 14pt, weight: "bold")[
    Reporte Mayor Resumen#if heading-mode == "6.1" [ · Formato 6.1]
  ]
]
#align(center)[Acumulado del ejercicio hasta #month · Moneda: #currency]
#align(center)[Cuentas: #criteria.at(index("account_start")) a #criteria.at(index("account_end"))]
#v(7pt)
#text(size: 7pt, fill: gray)[
  Paridad parcial: no se recuperó la consulta SQL ni la correspondencia exacta
  de sus encabezados, agrupación y diseño impreso.
]
#v(5pt)
#if criteria.at(index("split_by_class")) == "S" {
  if class-sections.len() == 0 {
    align(center)[No hay movimientos hasta el mes seleccionado.]
  } else {
    for (section-index, section) in class-sections.enumerate() {
      if section-index > 0 { pagebreak() }
      align(left)[*Clase de cuenta: #section.first()*]
      v(4pt)
      account-table(section.at(1))
      v(4pt)
      align(right)[
        *Total clase:* Debe #section.at(2).at(index("debit")) ·
        Haber #section.at(2).at(index("credit")) ·
        Saldo #section.at(2).at(index("net"))
      ]
    }
  }
} else {
  if accounts.len() == 0 {
    align(center)[No hay movimientos hasta el mes seleccionado.]
  } else {
    account-table(accounts)
  }
}
#v(8pt)
#align(right)[
  *Total general:* Debe #grand-total.at(index("debit")) ·
  Haber #grand-total.at(index("credit")) ·
  Saldo #grand-total.at(index("net"))
]
