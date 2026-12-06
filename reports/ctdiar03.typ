#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/ctdiar03.csv") }
#let rows = csv(source)
#if rows.len() < 2 { panic("The CSV needs a header and criteria row") }
#let headings = rows.first()
#let expected = ("record_type", "currency", "digits", "account", "account_name", "debit", "credit", "scope")
#if headings.len() != expected.len() or headings.zip(expected).any(((actual, expected)) => actual != expected) {
  panic("CSV columns do not match the CTDIAR03 report")
}
#let currency-index = 1
#let digits-index = 2
#let account-index = 3
#let name-index = 4
#let debit-index = 5
#let credit-index = 6
#let scope-index = 7
#let criteria = rows.at(1)
#if criteria.len() != headings.len() or criteria.at(0) != "criteria" {
  panic("The CTDIAR03 criteria row is missing")
}
#if criteria.at(currency-index) != "MN" and criteria.at(currency-index) != "US" {
  panic("Invalid CTDIAR03 currency")
}
#if criteria.at(digits-index) != "2" and criteria.at(digits-index) != "3" and criteria.at(digits-index) != "8" {
  panic("CTDIAR03 account digits must be 2, 3, or 8")
}
#let amount-pattern = regex("^-?[0-9]+[.][0-9]{2}$")
#let accounts = ()
#let general-total = none
#for row in rows.slice(2) {
  if row.len() != headings.len() or row.at(scope-index) != "partial" {
    panic("CTDIAR03 row has invalid shape or scope")
  }
  if row.at(currency-index) != criteria.at(currency-index) or row.at(digits-index) != criteria.at(digits-index) {
    panic("CTDIAR03 row differs from its criteria")
  }
  for amount in (row.at(debit-index), row.at(credit-index)) {
    if amount.match(amount-pattern) == none { panic("Invalid CTDIAR03 amount " + amount) }
  }
  if row.at(0) == "account" {
    if row.at(account-index) == "" { panic("Account summary has no account code") }
    accounts.push(row)
  } else if row.at(0) == "general_total" {
    if general-total != none { panic("Duplicate CTDIAR03 general total") }
    general-total = row
  } else {
    panic("Invalid CTDIAR03 record type " + row.at(0))
  }
}
#if general-total == none { panic("Missing CTDIAR03 general total") }
#let company = sys.inputs.at("company", default: "")
#set document(title: "CTDIAR03 · Libro diario por cuenta")
#set page(paper: "a4", numbering: "1", margin: (x: 1cm, y: 1.2cm))
#set text(size: 9pt)
#if company != "" { align(center)[#text(size: 11pt, weight: "bold")[#company]] }
#align(center)[#text(size: 15pt, weight: "bold")[Libro diario resumido por cuenta]]
#align(center)[CTDIAR03 · Moneda: #criteria.at(currency-index) · Cuenta a #criteria.at(digits-index) dígitos]
#v(8pt)
#if accounts.len() == 0 {
  align(center)[No hay movimientos para la moneda seleccionada.]
} else {
  table(
    columns: (0.85in, 1fr, 1in, 1in),
    align: (left, left, right, right),
    stroke: none,
    inset: (x: 3pt, y: 2pt),
    table.header(repeat: true, [*Cuenta*], [*Concepto*], [*Debe*], [*Haber*]),
    ..accounts.map(row => (
      row.at(account-index),
      row.at(name-index),
      row.at(debit-index),
      row.at(credit-index),
    )).flatten(),
    table.hline(),
    [*Total general*], [], [*#general-total.at(debit-index)*], [*#general-total.at(credit-index)*],
  )
}
#v(6pt)
#text(size: 7pt)[Trabajo parcial: agrupa los importes del diario por el prefijo de cuenta elegido. La paridad exacta de selección monetaria, nombres de cuenta, orden y presentación de CONCAR sigue sin verificarse.]
