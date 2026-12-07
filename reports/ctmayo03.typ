#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/ctmayo03.csv") }
#let month = sys.inputs.at("month", default: none)
#if month == none or month.match(regex("^[0-9]{4}-12$")) == none {
  panic("CTMAYO03 month must be December in YYYY-12 format")
}
#let rows = csv(source)
#if rows.len() < 2 { panic("The CSV needs a header and criteria row") }
#let headings = rows.first()
#let expected = (
  "record_type", "parity", "month", "account_start", "account_end", "account",
  "account_name", "annex_type", "annex", "annex_name", "date", "subjournal",
  "voucher", "document_type", "document_number", "document_date", "cost_center",
  "memo", "mn_debit", "mn_credit", "mn_balance", "us_debit", "us_credit", "us_balance",
)
#if headings != expected { panic("CSV columns do not match CTMAYO03 workpaper") }
#let index(name) = {
  let positions = headings.enumerate().filter(((i, value)) => value == name)
  if positions.len() != 1 { panic("Expected one CSV column named " + name) }
  positions.first().first()
}
#let date-pattern = regex("^[0-9]{4}-[0-9]{2}-[0-9]{2}$")
#let amount-pattern = regex("^-?[0-9]+[.][0-9]{2}$")
#let criteria = none
#let entries = ()
#let totals = ()
#for row in rows.slice(1) {
  if row.len() != headings.len() { panic("CSV row has the wrong number of columns") }
  let kind = row.at(index("record_type"))
  if kind == "criteria" {
    if criteria != none { panic("Duplicate CTMAYO03 criteria") }
    if (
      row.at(index("parity")) != "partial"
      or row.at(index("month")) != month
      or row.at(index("account_start")) == ""
      or row.at(index("account_end")) == ""
      or row.at(index("account_start")) > row.at(index("account_end"))
    ) { panic("Invalid or mismatched CTMAYO03 criteria") }
    criteria = row
  } else if kind == "movement" {
    if criteria == none { panic("CTMAYO03 criteria must precede movements") }
    if (
      row.at(index("parity")) != "partial"
      or row.at(index("month")) != month
      or row.at(index("account")) == ""
      or row.at(index("account_name")) == ""
      or row.at(index("annex_type")) == ""
      or row.at(index("annex")) == ""
      or row.at(index("annex_name")) == ""
      or row.at(index("date")).match(date-pattern) == none
      or row.at(index("subjournal")) == ""
      or row.at(index("voucher")) == ""
    ) { panic("Invalid CTMAYO03 movement identity") }
    for field in ("mn_debit", "mn_credit", "mn_balance", "us_debit", "us_credit", "us_balance") {
      if row.at(index(field)).match(amount-pattern) == none {
        panic("Invalid amount in " + field)
      }
    }
    entries.push(row)
  } else if kind == "annex_total" {
    if criteria == none { panic("CTMAYO03 criteria must precede totals") }
    if (
      row.at(index("parity")) != "partial"
      or row.at(index("month")) != month
      or row.at(index("account")) == ""
      or row.at(index("annex_type")) == ""
      or row.at(index("annex")) == ""
      or row.at(index("annex_name")) == ""
    ) { panic("Invalid CTMAYO03 annex total") }
    for field in ("mn_debit", "mn_credit", "mn_balance", "us_debit", "us_credit", "us_balance") {
      if row.at(index(field)).match(amount-pattern) == none {
        panic("Invalid total in " + field)
      }
    }
    totals.push(row)
  } else {
    panic("Invalid CTMAYO03 record type " + kind)
  }
}
#if criteria == none { panic("Missing CTMAYO03 criteria") }
#let company = sys.inputs.at("company", default: "")
#let display-rows = rows.slice(1).filter(row => row.at(index("record_type")) != "criteria").map(row => (
  if row.at(index("record_type")) == "movement" { "Movimiento" } else { "Total anexo" },
  row.at(index("account")),
  row.at(index("account_name")),
  row.at(index("annex")),
  row.at(index("annex_name")),
  row.at(index("date")),
  row.at(index("subjournal")),
  row.at(index("voucher")),
  row.at(index("document_type")),
  row.at(index("document_number")),
  row.at(index("document_date")),
  row.at(index("cost_center")),
  row.at(index("mn_debit")),
  row.at(index("mn_credit")),
  row.at(index("mn_balance")),
  row.at(index("us_debit")),
  row.at(index("us_credit")),
  row.at(index("us_balance")),
))
#set document(title: "Movimiento por cuenta-anexo bimoneda")
#set page(paper: "a3", flipped: true, numbering: "1", margin: (x: 1cm, y: 1cm))
#set text(size: 8pt)
#if company != "" { align(center)[#text(size: 11pt, weight: "bold")[#company]] }
#align(center)[#text(size: 15pt, weight: "bold")[Movimiento por cuenta-anexo bimoneda]]
#align(center)[Diciembre #month.slice(0, 4) · Cuentas: #criteria.at(index("account_start")) a #criteria.at(index("account_end"))]
#v(6pt)
#text(fill: red)[Paridad parcial: saldos de apertura, estados de contabilización, signos y distribución requieren comparación con CONCAR.]
#v(8pt)
#if entries.len() == 0 {
  align(center)[No hay movimientos con anexo para las cuentas seleccionadas.]
} else {
  table(
    columns: (0.75fr, 0.65fr, 1.1fr, 0.55fr, 1.1fr, 0.65fr, 0.35fr, 0.5fr, 0.35fr, 0.7fr, 0.65fr, 0.45fr, 0.65fr, 0.65fr, 0.7fr, 0.65fr, 0.65fr, 0.7fr),
    align: (left, left, left, left, left, center, center, center, center, left, center, center, right, right, right, right, right, right),
    stroke: none,
    inset: (x: 2pt, y: 3pt),
    table.header(repeat: true,
      [*Tipo*], [*Cuenta*], [*Descripción cuenta*], [*Anexo*], [*Descripción anexo*],
      [*Fecha*], [*Sub.*], [*Comp.*], [*Tipo doc.*], [*Documento*], [*F. doc.*], [*CC.*],
      [*Debe MN*], [*Haber MN*], [*Saldo MN*], [*Debe US*], [*Haber US*], [*Saldo US*],
    ),
    ..display-rows.map(row => row).flatten(),
  )
}
