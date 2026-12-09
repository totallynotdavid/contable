#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/ctarea07.csv") }
#let rows = csv(source)
#if rows.len() < 2 { panic("CTAREA07 CSV needs a header and criteria row") }
#let expected = (
  "record_type", "scope", "filter_date_start", "filter_date_end", "filter_currency",
  "filter_area_start", "filter_area_end", "filter_subtotal", "filter_glosa",
  "area", "area_name", "account", "account_name", "annex_type", "annex", "annex_name",
  "document_type", "document_number", "document_date", "due_date", "date", "subjournal",
  "voucher", "principal_glosa", "movement_glosa", "debit", "credit", "open_balance",
  "filter_annex_type", "filter_account_start", "filter_account_end", "filter_exercise",
)
#let headings = rows.first()
#if headings.len() != expected.len() or headings.zip(expected).any(((actual, expected)) => actual != expected) {
  panic("CSV columns do not match CTAREA07")
}
#let records = rows.slice(1)
#let criteria-rows = records.filter(row => row.at(0) == "criteria")
#if criteria-rows.len() != 1 { panic("CTAREA07 needs one criteria row") }
#let criteria = criteria-rows.first()
#if criteria.len() != expected.len() or criteria.at(1) != "partial" { panic("CTAREA07 criteria row is invalid") }
#let date-pattern = regex("^[0-9]{4}-[0-9]{2}-[0-9]{2}$")
#let amount-pattern = regex("^-?[0-9]+\\.[0-9]{2}$")
#let date-start = criteria.at(2)
#let date-end = criteria.at(3)
#let currency = criteria.at(4)
#let area-start = criteria.at(5)
#let area-end = criteria.at(6)
#let subtotal-kind = criteria.at(7)
#let glosa-kind = criteria.at(8)
#let annex-filter = criteria.at(28)
#let account-start = criteria.at(29)
#let account-end = criteria.at(30)
#let exercise = criteria.at(31)
#if date-start.match(date-pattern) == none or date-end.match(date-pattern) == none or date-start > date-end {
  panic("Invalid CTAREA07 date range")
}
#if currency != "MN" and currency != "US" { panic("Currency must be MN or US") }
#if area-start == "" or area-end == "" or area-start > area-end { panic("Invalid CTAREA07 area range") }
#if annex-filter == "" { panic("Invalid CTAREA07 annex type") }
#if account-start == "" or account-end == "" or ((account-start == "-") != (account-end == "-")) or account-start > account-end {
  panic("Invalid CTAREA07 account range")
}
#if exercise != "-" and (exercise.match(regex("^[0-9]{4}$")) == none or date-start.match(regex("^" + exercise + "-")) == none or date-end.match(regex("^" + exercise + "-")) == none) {
  panic("Invalid CTAREA07 exercise or date range")
}
#if not (subtotal-kind in ("area-cuenta-anexo", "area-cuenta", "area-anexo")) {
  panic("Invalid CTAREA07 subtotal")
}
#if not (glosa-kind in ("principal", "movimientos", "ambas")) { panic("Invalid CTAREA07 glosa") }
#let details = records.filter(row => row.at(0) == "movement" or row.at(0) == "opening_balance")
#let subtotal-rows = records.filter(row => row.at(0) == "subtotal")
#let grand-rows = records.filter(row => row.at(0) == "grand_total")
#if grand-rows.len() != 1 { panic("CTAREA07 needs one grand total") }
#for row in records {
  if row.len() != expected.len() or row.at(1) != "partial" {
    panic("CTAREA07 row is malformed or missing its partial marker")
  }
  if row.at(0) == "movement" or row.at(0) == "opening_balance" or row.at(0) == "subtotal" or row.at(0) == "grand_total" {
    if row.at(25).match(amount-pattern) == none or row.at(26).match(amount-pattern) == none {
      panic("Invalid CTAREA07 debit or credit")
    }
    if row.at(0) == "movement" or row.at(0) == "opening_balance" {
      if row.at(27).match(amount-pattern) == none { panic("Invalid CTAREA07 open balance") }
    }
  } else if row.at(0) != "criteria" {
    panic("Invalid CTAREA07 record type")
  }
}
#set document(title: "Pendientes por área · CTAREA07")
#set page(paper: "a4", flipped: true, numbering: "1", margin: (x: 1.2cm, y: 1.1cm))
#set text(size: 7pt)
#align(center)[#text(size: 14pt, weight: "bold")[Pendientes por área · CTAREA07]]
#align(center)[Fechas: #date-start–#date-end · Áreas: #area-start–#area-end · Moneda: #currency]
#align(center)[Cuenta: #account-start–#account-end · Tipo de anexo: #annex-filter · Ejercicio: #exercise]
#align(center)[Subtotal: #subtotal-kind · Glosa: #glosa-kind · Saldo al #date-end]
#v(5pt)
#if details.len() == 0 {
  align(center)[No hay documentos pendientes para los filtros seleccionados.]
} else {
  table(
    columns: (0.85in, 1.2in, 0.55in, 1.35in, 0.62in, 0.72in, 2fr, 0.68in, 0.68in, 0.72in),
    align: (left, left, left, left, center, left, left, right, right, right),
    stroke: none,
    inset: (x: 2pt, y: 2pt),
    table.header(repeat: true, [*Área*], [*Cuenta*], [*Anexo*], [*Documento*], [*Fecha*], [*Comprobante*], [*Glosa*], [*Debe*], [*Haber*], [*Saldo*]),
    ..details.map(row => (
      [#row.at(9) #text(size: 5.5pt)[#row.at(10)]],
      [#text(weight: "bold")[#row.at(11)] #text(size: 5.5pt)[#row.at(12)]],
      row.at(14),
      [#row.at(16) #row.at(17) #text(size: 5.5pt)[#row.at(19)]],
      row.at(20),
      [#row.at(21) #row.at(22)],
      [#row.at(23) #if row.at(24) != "" { linebreak(); row.at(24) }],
      row.at(25),
      row.at(26),
      row.at(27),
    )).flatten(),
  )
}
#if subtotal-rows.len() > 0 {
  v(6pt)
  text(weight: "bold")[Subtotales]
  table(
    columns: (0.8in, 0.9in, 1.6in, 1.2in, 0.8in, 0.8in),
    align: (left, left, left, left, right, right),
    stroke: none,
    inset: (x: 2pt, y: 2pt),
    table.header(repeat: true, [*Área*], [*Cuenta*], [*Tipo anexo*], [*Anexo*], [*Debe*], [*Haber*]),
    ..subtotal-rows.map(row => (
      row.at(9),
      row.at(11),
      row.at(13),
      [#row.at(14) #text(size: 5.5pt)[#row.at(15)]],
      row.at(25),
      row.at(26),
    )).flatten(),
  )
}
#let grand = grand-rows.first()
#v(5pt)
#align(right)[*Total: #grand.at(25) debe · #grand.at(26) haber*]
#v(4pt)
#text(size: 6pt)[Paridad parcial: el ejercicio limita las fechas seleccionadas al año indicado y conserva movimientos previos para el saldo inicial; esta interpretación del campo recuperado no está verificada contra CONCAR. El saldo filtra fechas de comprobante; el mapeo de documentos y la presentación no se compararon con una salida CONCAR poblada.]
