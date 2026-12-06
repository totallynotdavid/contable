#let source = sys.inputs.at("data", default: none)
#if source == none { panic("Provide --input data=/path/to/ctdiar06.csv") }
#let rows = csv(source)
#if rows.len() == 0 { panic("The CSV is empty") }
#let headings = rows.first()
#let expected = (
  "record_type", "range_type", "range_start", "range_end", "level", "subjournal", "subjournal_name",
  "account", "account_name", "annex", "cost_center", "debit_us", "credit_us", "debit_mn", "credit_mn", "scope",
)
#if headings.len() != expected.len() or headings.zip(expected).any(((actual, expected)) => actual != expected) {
  panic("CSV columns do not match the CTDIAR06 workpaper")
}
#let column(name) = {
  let positions = headings.enumerate().filter(((index, value)) => value == name)
  if positions.len() != 1 { panic("Expected one CSV column named " + name) }
  positions.first().first()
}
#let kind = column("record_type")
#let range-type = column("range_type")
#let range-start = column("range_start")
#let range-end = column("range_end")
#let level = column("level")
#let subjournal = column("subjournal")
#let subjournal-name = column("subjournal_name")
#let account = column("account")
#let account-name = column("account_name")
#let annex = column("annex")
#let cost-center = column("cost_center")
#let debit-us = column("debit_us")
#let credit-us = column("credit_us")
#let debit-mn = column("debit_mn")
#let credit-mn = column("credit_mn")
#let scope = column("scope")
#let criteria = none
#let entries = ()
#let date-pattern = regex("^[0-9]{4}-[0-9]{2}-[0-9]{2}$")
#let amount-pattern = regex("^-?[0-9]+\\.[0-9]{2}$")
#for row in rows.slice(1) {
  if row.len() != headings.len() { panic("CSV row has the wrong number of columns") }
  if row.at(kind) == "criteria" {
    if criteria != none { panic("Duplicate CTDIAR06 criteria") }
    criteria = row
  } else if row.at(kind) == "summary" {
    entries.push(row)
  } else {
    panic("Invalid CTDIAR06 record type " + row.at(kind))
  }
}
#if criteria == none { panic("Missing CTDIAR06 criteria") }
#if criteria.at(range-type) != "comprobante" and criteria.at(range-type) != "fecha" { panic("Invalid range type") }
#if criteria.at(level) != "cuenta" and criteria.at(level) != "cuenta-anexo" and criteria.at(level) != "cuenta-anexo-centro" { panic("Invalid total level") }
#if criteria.at(subjournal) == "" { panic("Missing subjournal") }
#if criteria.at(range-type) == "fecha" and (criteria.at(range-start).match(date-pattern) == none or criteria.at(range-end).match(date-pattern) == none) { panic("Invalid date range") }
#let range-label = if criteria.at(range-type) == "fecha" { "Fechas" } else { "Comprobantes" }
#for row in entries {
  if row.at(range-type) != criteria.at(range-type) or row.at(range-start) != criteria.at(range-start) or row.at(range-end) != criteria.at(range-end) or row.at(level) != criteria.at(level) or row.at(subjournal) != criteria.at(subjournal) {
    panic("Summary does not match the selected filters")
  }
  if row.at(account) == "" or row.at(account-name) == "" { panic("Summary is missing its account") }
  if row.at(scope) != "partial" { panic("CTDIAR06 scope must be partial") }
  for value in (row.at(debit-us), row.at(credit-us), row.at(debit-mn), row.at(credit-mn)) {
    if value.match(amount-pattern) == none { panic("Invalid summary amount " + value) }
  }
}
#set document(title: "Resumen por subdiario, cuenta y anexo")
#set page(paper: "a4", flipped: true, numbering: "1", margin: (x: 0.8cm, y: 1cm))
#set text(size: 8pt)
#align(center)[#text(size: 14pt, weight: "bold")[Resumen por Subdiario · Cuenta · Anexo]]
#align(center)[Subdiario #criteria.at(subjournal)#if criteria.at(subjournal-name) != "" [ · #criteria.at(subjournal-name)] · #range-label: #criteria.at(range-start) a #criteria.at(range-end) · Nivel: #criteria.at(level)]
#v(8pt)
#if entries.len() == 0 {
  align(center)[No hay movimientos para los filtros seleccionados.]
} else {
  table(
    columns: (0.7in, 1.1fr, 0.6in, 0.6in, 0.85in, 0.85in, 0.85in, 0.85in),
    align: (left, left, left, left, right, right, right, right),
    inset: (x: 2pt, y: 2pt),
    stroke: none,
    table.header(repeat: true,
      [*Cuenta*], [*Nombre*], [*Anexo*], [*Centro*], [*Debe US*], [*Haber US*], [*Debe MN*], [*Haber MN*],
    ),
    ..entries.map(row => (
      row.at(account), row.at(account-name), row.at(annex), row.at(cost-center),
      row.at(debit-us), row.at(credit-us), row.at(debit-mn), row.at(credit-mn),
    )).flatten(),
  )
}
#v(6pt)
#text(size: 7pt)[Trabajo parcial: se agrupa según el nivel seleccionado y se conservan debe y haber por moneda. Se omiten los netos y se ordenan los grupos por código; la fórmula del neto, el orden heredado y la presentación no están verificados.]
