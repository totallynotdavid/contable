#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/document-report.csv") }
#let rows = csv(source)
#if rows.len() < 2 { panic("document report CSV needs a header and criteria row") }
#let expected = (
  "record_type", "parity", "cutoff_date", "document_selection",
  "include_reference_annex", "account", "account_name", "annex_type", "annex",
  "annex_name", "reference_annex", "document_type", "document_number",
  "document_date", "due_date", "reference_2_type", "reference_2_number",
  "reference_2_date", "currency", "debit", "credit", "balance", "status",
  "provision_date", "cancellation_date", "report_code", "annex_type_filter",
  "annex_start", "annex_end",
)
#let headings = rows.first()
#if headings.len() != expected.len() or headings.zip(expected).any(((actual, expected)) => actual != expected) {
  panic("CSV columns do not match the document report contract")
}
#let records = rows.slice(1)
#let criteria_rows = records.filter(row => row.at(0) == "criteria")
#if criteria_rows.len() != 1 { panic("document report needs one criteria row") }
#let criteria = criteria_rows.first()
#if criteria.at(1) != "partial" { panic("document report criteria row is missing its partial marker") }
#let report_code = criteria.at(25)
#if report_code not in ("CTDOCU02", "CTDOCU03", "CTDOCU16") { panic("Invalid document report code") }
#if criteria.at(4) not in ("true", "false") { panic("Invalid reference annex option") }
#let cutoff = criteria.at(2)
#let selection = criteria.at(3)
#let include_reference = criteria.at(4) == "true"
#let date_pattern = regex("^[0-9]{4}-[0-9]{2}-[0-9]{2}$")
#let amount_pattern = regex("^-?[0-9]+\\.[0-9]{2}$")
#if cutoff.match(date_pattern) == none { panic("Invalid document report cutoff date") }
#if selection not in ("pendientes-contable", "pendientes-regularizar", "pendientes", "pendientes-y-cancelados") {
  panic("Invalid document report selection")
}
#let entries = records.filter(row => row.at(0) == "detail")
#let totals = records.filter(row => row.at(0) in ("annex_total", "account_total", "grand_total"))
#if totals.filter(row => row.at(0) == "grand_total").len() != 2 {
  panic("document report needs MN and US grand totals")
}
#for row in records {
  if row.len() != expected.len() or row.at(1) != "partial" {
    panic("document report row is malformed or missing its partial marker")
  }
  if row.at(0) == "detail" or row.at(0) in ("annex_total", "account_total", "grand_total") {
    if row.at(18) not in ("", "MN", "US") { panic("Invalid document report currency") }
    for value in (row.at(19), row.at(20), row.at(21)) {
      if value.match(amount_pattern) == none { panic("Invalid document report amount " + value) }
    }
  } else if row.at(0) != "criteria" {
    panic("Invalid document report record type " + row.at(0))
  }
  if row.at(0) == "detail" and row.at(22) not in ("pending", "cancelled") {
    panic("Invalid document report status")
  }
}
#let selection-label = (
  "pendientes-contable": "Pendientes contables",
  "pendientes-regularizar": "Pendientes por regularizar",
  "pendientes": "Pendientes",
  "pendientes-y-cancelados": "Pendientes y cancelados",
).at(selection)
#let report-title = "Reporte Documentos Analítico · " + report_code
#set document(title: report-title)
#set page(paper: "a4", flipped: true, numbering: "1", margin: (x: 1cm, y: 1cm))
#set text(size: 7pt)
#align(center)[#text(size: 14pt, weight: "bold")[#report-title]]
#align(center)[Saldo al #cutoff · #selection-label]
#if report_code == "CTDOCU03" {
  let annex-type = criteria.at(26)
  let annex-start = criteria.at(27)
  let annex-end = criteria.at(28)
  align(center)[Tipo de anexo: #annex-type · Rango de anexos: #if annex-start == "" { "inicio" } else { annex-start }–#if annex-end == "" { "fin" } else { annex-end }]
}
#v(5pt)
#if entries.len() == 0 {
  align(center)[No hay documentos para los filtros indicados.]
} else if include_reference {
  table(
    columns: (0.72in, 1.05in, 0.55in, 0.7in, 0.7in, 0.62in, 0.92in, 0.62in, 0.4in, 0.72in, 0.72in, 0.72in, 0.62in),
    align: (left, left, center, left, left, center, left, center, center, right, right, right, center),
    stroke: none,
    inset: (x: 2pt, y: 2pt),
    table.header(repeat: true, [*Cuenta*], [*Anexo*], [*Anexo ref.*], [*Documento*], [*Ref. 2*], [*Fecha*], [*Vence*], [*Fecha ref. 2*], [*Moneda*], [*Debe*], [*Haber*], [*Saldo*], [*Estado*]),
    ..entries.map(row => (
      [#text(weight: "bold")[#row.at(5)]\ #text(size: 5.5pt)[#row.at(6)]],
      [#row.at(7)/#row.at(8)\ #text(size: 5.5pt)[#row.at(9)]],
      row.at(10),
      [#row.at(11) #row.at(12)],
      [#row.at(15) #row.at(16)],
      row.at(13),
      row.at(14),
      row.at(17),
      row.at(18),
      row.at(19),
      row.at(20),
      row.at(21),
      if row.at(22) == "pending" { "Pendiente" } else { "Cancelado" },
    )).flatten(),
  )
} else {
  table(
    columns: (0.82in, 1.2in, 0.9in, 0.8in, 0.8in, 0.65in, 0.48in, 0.72in, 0.72in, 0.72in, 0.65in),
    align: (left, left, left, left, left, center, center, right, right, right, center),
    stroke: none,
    inset: (x: 2pt, y: 2pt),
    table.header(repeat: true, [*Cuenta*], [*Anexo*], [*Documento*], [*Ref. 2*], [*Fecha*], [*Vence*], [*Moneda*], [*Debe*], [*Haber*], [*Saldo*], [*Estado*]),
    ..entries.map(row => (
      [#text(weight: "bold")[#row.at(5)]\ #text(size: 5.5pt)[#row.at(6)]],
      [#row.at(7)/#row.at(8)\ #text(size: 5.5pt)[#row.at(9)]],
      [#row.at(11) #row.at(12)],
      [#row.at(15) #row.at(16)],
      row.at(13),
      row.at(14),
      row.at(18),
      row.at(19),
      row.at(20),
      row.at(21),
      if row.at(22) == "pending" { "Pendiente" } else { "Cancelado" },
    )).flatten(),
  )
}
#v(7pt)
#align(left)[*Saldos por anexo, cuenta y moneda*]
#table(
  columns: (1.25in, 1.2in, 0.6in, 0.65in, 0.75in, 0.75in, 0.75in),
  align: (left, left, center, center, right, right, right),
  stroke: none,
  inset: (x: 2pt, y: 2pt),
  table.header(repeat: true, [*Tipo*], [*Cuenta / anexo*], [*Moneda*], [*Código*], [*Debe*], [*Haber*], [*Saldo*]),
  ..totals.map(row => (
    if row.at(0) == "annex_total" { "Subtotal anexo" } else if row.at(0) == "account_total" { "Subtotal cuenta" } else { "Total" },
    [#row.at(5) #row.at(7)/#row.at(8)],
    row.at(18),
    row.at(8),
    row.at(19),
    row.at(20),
    row.at(21),
  )).flatten(),
)
#v(5pt)
#text(size: 6pt)[Paridad parcial: el cierre se infiere cuando el saldo del documento vuelve a cero; se compara la fecha del primer asiento que abre saldo con la del asiento que lo cancela. Los saldos MN y US se muestran por separado, sin conversión. La selección exacta y la salida no se compararon con un reporte CONCAR poblado.]
