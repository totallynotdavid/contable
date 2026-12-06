#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/ctdiar04.csv") }
#let rows = csv(source)
#if rows.len() < 2 { panic("The CSV needs a header and criteria row") }
#let headings = rows.first()
#let expected = (
  "record_type", "currency", "subjournal_start", "subjournal_end", "digits", "print_date", "report_date",
  "subjournal", "subjournal_name", "account", "account_name", "debit", "credit", "scope",
)
#if headings.len() != expected.len() or headings.zip(expected).any(((actual, expected)) => actual != expected) {
  panic("CSV columns do not match the CTDIAR04 report")
}
#let currency = 1
#let subjournal-start = 2
#let subjournal-end = 3
#let digits = 4
#let print-date = 5
#let report-date = 6
#let subjournal = 7
#let subjournal-name = 8
#let account = 9
#let account-name = 10
#let debit = 11
#let credit = 12
#let scope = 13
#let criteria = rows.at(1)
#if criteria.len() != headings.len() or criteria.at(0) != "criteria" { panic("The CTDIAR04 criteria row is missing") }
#if criteria.at(currency) != "MN" and criteria.at(currency) != "US" { panic("Invalid CTDIAR04 currency") }
#if criteria.at(digits) != "2" and criteria.at(digits) != "3" and criteria.at(digits) != "8" { panic("Invalid CTDIAR04 account level") }
#if criteria.at(print-date) != "S" and criteria.at(print-date) != "N" { panic("Invalid CTDIAR04 print-date option") }
#if criteria.at(print-date) == "S" and criteria.at(report-date).match(regex("^[0-9]{4}-[0-9]{2}-[0-9]{2}$")) == none {
  panic("CTDIAR04 report date must be YYYY-MM-DD")
}
#if criteria.at(print-date) == "N" and criteria.at(report-date) != "" { panic("CTDIAR04 date must be blank when disabled") }
#let amount-pattern = regex("^-?[0-9]+[.][0-9]{2}$")
#let sections = ()
#let current = none
#let general-total = none
#for row in rows.slice(2) {
  if row.len() != headings.len() or row.at(scope) != "partial" { panic("CTDIAR04 row has invalid shape or scope") }
  if row.at(currency) != criteria.at(currency) or row.at(digits) != criteria.at(digits) {
    panic("CTDIAR04 row differs from its criteria")
  }
  if row.slice(subjournal-start, subjournal-end + 1) != criteria.slice(subjournal-start, subjournal-end + 1) or row.at(print-date) != criteria.at(print-date) or row.at(report-date) != criteria.at(report-date) {
    panic("CTDIAR04 row differs from its report options")
  }
  for value in (row.at(debit), row.at(credit)) {
    if value.match(amount-pattern) == none { panic("Invalid CTDIAR04 amount " + value) }
  }
  if row.at(0) == "account" {
    if row.at(subjournal) == "" or row.at(account) == "" { panic("Account row needs subjournal and account") }
    if current == none or current.code != row.at(subjournal) {
      current = (code: row.at(subjournal), name: row.at(subjournal-name), rows: ())
      sections.push(current)
    }
    current.rows.push(row)
  } else if row.at(0) == "subjournal_total" {
    if current == none or current.code != row.at(subjournal) { panic("Subjournal total without matching account rows") }
    current.total = row
  } else if row.at(0) == "general_total" {
    if general-total != none { panic("Duplicate CTDIAR04 general total") }
    general-total = row
  } else {
    panic("Invalid CTDIAR04 record type " + row.at(0))
  }
}
#if general-total == none { panic("Missing CTDIAR04 general total") }
#let company = sys.inputs.at("company", default: "")
#set document(title: "CTDIAR04 · Resumen diario por subdiario y cuenta")
#set page(paper: "a4", numbering: "1", margin: (x: 1cm, y: 1.2cm))
#set text(size: 9pt)
#if company != "" { align(center)[#text(size: 11pt, weight: "bold")[#company]] }
#align(center)[#text(size: 14pt, weight: "bold")[Resumen del diario por subdiario y cuenta]]
#align(center)[CTDIAR04 · Moneda: #criteria.at(currency) · Subdiarios: #criteria.at(subjournal-start)–#criteria.at(subjournal-end) · Cuenta a #criteria.at(digits) dígitos]
#if criteria.at(print-date) == "S" { align(right)[Fecha: #criteria.at(report-date)] }
#v(8pt)
#if sections.len() == 0 {
  align(center)[No hay movimientos para los filtros seleccionados.]
} else {
  for section in sections {
    v(6pt)
    text(weight: "bold")[Subdiario #section.code#if section.name != "" [ · #section.name]]
    table(
      columns: (0.8in, 1fr, 1in, 1in),
      align: (left, left, right, right),
      stroke: none,
      inset: (x: 3pt, y: 2pt),
      table.header(repeat: true, [*Cuenta*], [*Descripción*], [*Debe*], [*Haber*]),
      ..section.rows.map(row => (row.at(account), row.at(account-name), row.at(debit), row.at(credit))).flatten(),
      table.hline(),
      [*Total subdiario*], [], [*#section.total.at(debit)*], [*#section.total.at(credit)*],
    )
  }
  v(8pt)
  align(right)[*Total general* · Debe #general-total.at(debit) · Haber #general-total.at(credit)]
}
#v(6pt)
#text(size: 7pt)[Trabajo parcial: se agrupa por subdiario y prefijo de cuenta y se mantienen debe y haber separados. La conversión monetaria, los nombres de agrupación, el orden exacto y la presentación de CONCAR siguen sin verificarse.]
