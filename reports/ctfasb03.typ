#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=...") }
#let rows = csv(source)
#if rows.len() < 3 { panic("CTFASB03 CSV needs a header, criteria, and report rows") }
#let headings = rows.first()
#let index(name) = {
  let positions = headings.enumerate().filter(((i, item)) => item == name)
  if positions.len() != 1 { panic("Expected one CSV column named " + name) }
  positions.first().first()
}
#let record-type = index("record_type")
#let month = index("month")
#let account-start = index("account_start")
#let account-end = index("account_end")
#let spacing = index("spacing")
#let account = index("account")
#let account-name = index("account_name")
#let annex-type = index("annex_type")
#let annex = index("annex")
#let document-type = index("document_type")
#let document-number = index("document_number")
#let reference-currency = index("reference_currency")
#let us-balance = index("us_balance")
#let mn-balance = index("mn_balance")
#let rate-type = index("rate_type")
#let closing-rate = index("closing_rate")
#let us-adjusted = index("us_adjusted_balance")
#let us-adjustment = index("us_adjustment")
#let mn-adjusted = index("mn_adjusted_balance")
#let mn-adjustment = index("mn_adjustment")
#let criteria-rows = rows.slice(1).filter(row => row.at(record-type) == "criteria")
#if criteria-rows.len() != 1 { panic("CTFASB03 needs one criteria row") }
#let criteria = criteria-rows.first()
#if criteria.len() != headings.len() { panic("Invalid CTFASB03 criteria width") }
#if criteria.at(month).match(regex("^[0-9]{4}-(0[1-9]|1[0-2])$")) == none { panic("Invalid CTFASB03 month") }
#let account-pattern = regex("^[0-9]{1,8}$")
#if criteria.at(account-start).match(account-pattern) == none or criteria.at(account-end).match(account-pattern) == none or criteria.at(account-start) > criteria.at(account-end) {
  panic("Invalid CTFASB03 account range")
}
#if criteria.at(spacing) != "1" and criteria.at(spacing) != "2" { panic("CTFASB03 spacing must be 1 or 2") }
#let report-rows = rows.slice(1).filter(row => row.at(record-type) != "criteria")
#let detail-rows = report-rows.filter(row => row.at(record-type) == "detail")
#let subtotal-rows = report-rows.filter(row => row.at(record-type) == "subtotal")
#let grand-total-rows = report-rows.filter(row => row.at(record-type) == "grand_total")
#if grand-total-rows.len() != 1 or report-rows.last().at(record-type) != "grand_total" {
  panic("CTFASB03 needs one final grand total")
}
#if report-rows.len() != detail-rows.len() + subtotal-rows.len() + grand-total-rows.len() {
  panic("Invalid CTFASB03 record type")
}
#let amount-pattern = regex("^-?[0-9]+[.][0-9]{2}$")
#for row in report-rows {
  if row.len() != headings.len() { panic("CTFASB03 row has the wrong number of columns") }
  for column in (us-balance, mn-balance, us-adjusted, us-adjustment, mn-adjusted, mn-adjustment) {
    if row.at(column).match(amount-pattern) == none { panic("Invalid CTFASB03 amount") }
  }
  if row.at(record-type) == "detail" and row.at(account).match(account-pattern) == none {
    panic("Invalid CTFASB03 account")
  }
}
#let line-padding = if criteria.at(spacing) == "1" { 2pt } else { 5pt }
#let description(row) = {
  let annex-value = if row.at(annex) == "" { "" } else { "Anexo " + row.at(annex-type) + " " + row.at(annex) }
  let document-value = if row.at(document-number) == "" { "" } else { "Doc. " + row.at(document-type) + " " + row.at(document-number) }
  (annex-value, document-value).filter(value => value != "").join(" · ")
}
#let format-row(row) = {
  let label = if row.at(record-type) == "grand_total" { "TOTAL GENERAL" } else { row.at(account) + " · " + row.at(account-name) }
  let detail = if row.at(record-type) == "detail" { description(row) } else if row.at(annex) == "" { "" } else { "Anexo " + row.at(annex-type) + " " + row.at(annex) }
  let currency = if row.at(reference-currency) == "" { "" } else { row.at(reference-currency) }
  let rate = if row.at(rate-type) == "" { "" } else { row.at(rate-type) + " / " + row.at(closing-rate) }
  if row.at(record-type) == "detail" {
    ([#text(weight: "bold")[#label] #linebreak() #text(size: 5.5pt)[#detail]], currency, row.at(us-balance), row.at(mn-balance), rate, row.at(us-adjusted), row.at(us-adjustment), row.at(mn-adjusted), row.at(mn-adjustment))
  } else {
    ([#text(weight: "bold")[#label] #linebreak() #text(size: 5.5pt)[#detail]], "", row.at(us-balance), row.at(mn-balance), "", row.at(us-adjusted), row.at(us-adjustment), row.at(mn-adjusted), row.at(mn-adjustment))
  }
}
#set document(title: "Ajustes por diferencia de cambio FASB 52")
#set page(paper: "a4", flipped: true, numbering: "1", margin: (x: 0.8cm, y: 1cm))
#set text(size: 6pt)
#align(center)[#text(size: 12pt, weight: "bold")[Ajustes por diferencia de cambio — FASB 52]]
#align(center)[Mes #criteria.at(month) · Cuentas #criteria.at(account-start) a #criteria.at(account-end)]
#align(center)[Aviso: la paridad de cálculo y presentación con CONCAR no está verificada.]
#v(6pt)
#if detail-rows.len() == 0 {
  align(center)[No hay ajustes para el rango seleccionado.]
} else {
  table(
    columns: (2.5fr, 0.45fr, 0.9fr, 0.9fr, 0.7fr, 0.9fr, 0.8fr, 0.9fr, 0.8fr),
    align: (left, center, right, right, center, right, right, right, right),
    stroke: none,
    inset: (x: 3pt, y: line-padding),
    table.header(
      repeat: true,
      [*Cuenta, anexo y documento*], [*Moneda ref.*], [*Saldo USD*], [*Saldo MN*], [*Tipo / cambio*],
      [*Saldo ajustado USD*], [*Ajuste USD*], [*Saldo ajustado MN*], [*Ajuste MN*],
    ),
    ..report-rows.map(row => format-row(row)).flatten(),
  )
}
