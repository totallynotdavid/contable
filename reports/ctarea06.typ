#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/ctarea06.csv") }
#let rows = csv(source)
#if rows.len() < 2 { panic("CTAREA06 CSV needs a header and criteria row") }
#let expected = (
  "record_type", "parity", "filter_date_start", "filter_date_end", "filter_currency",
  "filter_area_start", "filter_area_end", "filter_subtotal", "filter_glosa",
  "area", "area_name", "account", "account_name", "annex_type", "annex", "annex_name",
  "date", "subjournal", "voucher", "document_type", "document_number", "document_date",
  "principal_glosa", "movement_glosa", "debit", "credit", "range_balance",
)
#let headings = rows.first()
#if headings.len() != expected.len() or headings.zip(expected).any(((actual, expected)) => actual != expected) {
  panic("CSV columns do not match CTAREA06")
}
#let records = rows.slice(1)
#let criteria-rows = records.filter(row => row.at(0) == "criteria")
#if criteria-rows.len() != 1 { panic("CTAREA06 needs one criteria row") }
#let criteria = criteria-rows.first()
#if criteria.len() != expected.len() or criteria.at(1) != "partial" { panic("CTAREA06 criteria row is invalid") }
#let date-pattern = regex("^[0-9]{4}-[0-9]{2}-[0-9]{2}$")
#let amount-pattern = regex("^-?[0-9]+\\.[0-9]{2}$")
#let date-start = criteria.at(2)
#let date-end = criteria.at(3)
#let currency = criteria.at(4)
#let area-start = criteria.at(5)
#let area-end = criteria.at(6)
#let subtotal-kind = criteria.at(7)
#let glosa-kind = criteria.at(8)
#if date-start.match(date-pattern) == none or date-end.match(date-pattern) == none or date-start > date-end {
  panic("Invalid CTAREA06 date range")
}
#if currency != "MN" and currency != "US" { panic("Currency must be MN or US") }
#if area-start == "" or area-end == "" or area-start > area-end { panic("Invalid CTAREA06 area range") }
#if not (subtotal-kind in ("area-cuenta-anexo", "area-cuenta", "area-anexo")) {
  panic("Invalid CTAREA06 subtotal")
}
#if not (glosa-kind in ("principal", "movimientos", "ambas")) { panic("Invalid CTAREA06 glosa") }
#let movements = records.filter(row => row.at(0) == "movement")
#let subtotal-rows = records.filter(row => row.at(0) == "subtotal")
#let grand-rows = records.filter(row => row.at(0) == "grand_total")
#if grand-rows.len() != 1 { panic("CTAREA06 needs one grand total") }
#for row in records {
  if row.len() != expected.len() or row.at(1) != "partial" {
    panic("CTAREA06 row is malformed or missing its partial marker")
  }
  if row.at(0) == "movement" or row.at(0) == "subtotal" or row.at(0) == "grand_total" {
    if row.at(24).match(amount-pattern) == none or row.at(25).match(amount-pattern) == none {
      panic("Invalid CTAREA06 debit or credit")
    }
    if row.at(0) == "movement" and row.at(26).match(amount-pattern) == none {
      panic("Invalid CTAREA06 range balance")
    }
  } else if row.at(0) != "criteria" {
    panic("Invalid CTAREA06 record type")
  }
}
#let subtotal-label = if subtotal-kind == "area-cuenta-anexo" {
  "Área / Cuenta / Anexo"
} else if subtotal-kind == "area-cuenta" {
  "Área / Cuenta"
} else {
  "Área / Anexo"
}
#set document(title: "Estado de Cuenta por Área-Cuenta · CTAREA06")
#set page(paper: "a4", flipped: true, numbering: "1", margin: (x: 1.2cm, y: 1.1cm))
#set text(size: 7pt)
#align(center)[#text(size: 14pt, weight: "bold")[Estado de Cuenta por Área-Cuenta · CTAREA06]]
#align(center)[Fechas: #date-start–#date-end · Áreas: #area-start–#area-end · Moneda: #currency]
#align(center)[Subtotal: #subtotal-label · Glosa: #glosa-kind]
#v(5pt)
#if movements.len() == 0 {
  align(center)[No hay movimientos para los filtros seleccionados.]
} else {
  table(
    columns: (0.65in, 1.3in, 0.58in, 1.35in, 0.62in, 0.58in, 0.75in, 2fr, 0.72in, 0.72in, 0.78in),
    align: (left, left, left, left, center, left, left, left, right, right, right),
    stroke: none,
    inset: (x: 2pt, y: 2pt),
    table.header(repeat: true, [*Área*], [*Cuenta*], [*Anexo*], [*Documento*], [*Fecha*], [*Subdiario*], [*Comprobante*], [*Glosa*], [*Debe*], [*Haber*], [*Saldo del rango*]),
    ..movements.map(row => (
      [#row.at(9) #text(size: 5.5pt)[#row.at(10)]],
      [#text(weight: "bold")[#row.at(11)] #text(size: 5.5pt)[#row.at(12)]],
      row.at(14),
      [#row.at(19) #row.at(20) #text(size: 5.5pt)[#row.at(21)]],
      row.at(16),
      row.at(17),
      row.at(18),
      [#row.at(22) #if row.at(23) != "" { linebreak(); row.at(23) }],
      row.at(24),
      row.at(25),
      row.at(26),
    )).flatten(),
  )
}
#if subtotal-rows.len() > 0 {
  v(6pt)
  text(weight: "bold")[Subtotales · #subtotal-label]
  table(
    columns: (0.9in, 1.1in, 1fr, 0.75in, 0.75in),
    align: (left, left, left, right, right),
    stroke: none,
    inset: (x: 2pt, y: 2pt),
    table.header(repeat: true, [*Área*], [*Cuenta*], [*Anexo*], [*Debe*], [*Haber*]),
    ..subtotal-rows.map(row => (
      row.at(9),
      row.at(11),
      [#row.at(14) #text(size: 5.5pt)[#row.at(15)]],
      row.at(24),
      row.at(25),
    )).flatten(),
  )
}
#let grand = grand-rows.first()
#v(5pt)
#align(right)[*Total: #grand.at(24) debe · #grand.at(25) haber*]
#v(4pt)
#text(size: 6pt)[Paridad parcial: el saldo acumulado inicia en cero al comienzo del rango. El manual no precisa saldo inicial, signos, orden, subtotal exacto ni filtros de estado; no se comparó la presentación con una salida CONCAR poblada.]
