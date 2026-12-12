#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/document-report.csv") }
#let rows = csv(source)
#if rows.len() < 2 { panic("document report CSV needs a header and criteria row") }
#let expected = (
  "record_type", "parity", "cutoff_date", "document_selection",
  "include_reference_annex", "account", "account_name", "annex_type", "annex",
  "annex_name", "reference_annex", "document_type", "document_number",
  "document_date", "due_date", "reference_2_type", "reference_2_number",
  "reference_2_date", "mn_debit", "mn_credit", "mn_balance", "us_debit",
  "us_credit", "us_balance", "status", "mn_provision_date",
  "mn_cancellation_date", "us_provision_date", "us_cancellation_date",
  "report_code", "annex_type_filter", "annex_start", "annex_end",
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
#let report_code = criteria.at(29)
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
#if totals.filter(row => row.at(0) == "grand_total").len() != 1 {
  panic("document report needs one MN/US grand total")
}
#for row in records {
  if row.len() != expected.len() or row.at(1) != "partial" {
    panic("document report row is malformed or missing its partial marker")
  }
  if row.at(0) == "detail" or row.at(0) in ("annex_total", "account_total", "grand_total") {
    for index in range(18, 24) {
      if row.at(index).match(amount_pattern) == none {
        panic("Invalid document report amount " + row.at(index))
      }
    }
  } else if row.at(0) != "criteria" {
    panic("Invalid document report record type " + row.at(0))
  }
  if row.at(0) == "detail" and row.at(24) not in ("pending", "cancelled") {
    panic("Invalid document report status")
  }
}
#let selection-label = (
  "pendientes-contable": "Pendientes contables",
  "pendientes-regularizar": "Pendientes por regularizar",
  "pendientes": "Pendientes",
  "pendientes-y-cancelados": "Pendientes y cancelados",
).at(selection)
#set document(title: "Reporte Documentos Analítico · " + report_code)
#set page(paper: "a4", flipped: true, numbering: "1", margin: (x: 1cm, y: 1cm))
#set text(size: 7pt)
#align(center)[#text(size: 14pt, weight: "bold")[Reporte Documentos Analítico · #report_code]]
#align(center)[Saldo al #cutoff · #selection-label]
#if report_code == "CTDOCU03" {
  let annex-type = criteria.at(30)
  let annex-start = criteria.at(31)
  let annex-end = criteria.at(32)
  align(center)[Tipo de anexo: #annex-type · Rango de anexos: #if annex-start == "" { "inicio" } else { annex-start }–#if annex-end == "" { "fin" } else { annex-end }]
}
#v(5pt)
#if entries.len() == 0 {
  align(center)[No hay documentos para los filtros indicados.]
} else if include_reference {
  table(
    columns: (0.78in, 0.9in, 0.52in, 0.62in, 0.58in, 0.5in, 0.5in, 0.5in, 0.52in, 0.52in, 0.52in, 0.52in, 0.52in, 0.52in, 0.68in),
    align: (left, left, center, left, left, center, center, center, right, right, right, right, right, right, center),
    stroke: none,
    inset: (x: 2pt, y: 2pt),
    table.header(repeat: true, [*Cuenta*], [*Anexo*], [*Anexo ref.*], [*Documento*], [*Ref. 2*], [*Fecha*], [*Vence*], [*Fecha ref. 2*], [*MN Debe*], [*MN Haber*], [*MN Saldo*], [*US Debe*], [*US Haber*], [*US Saldo*], [*Estado*]),
    ..entries.map(row => (
      [#text(weight: "bold")[#row.at(5)]\ #text(size: 5.5pt)[#row.at(6)]],
      [#row.at(7)/#row.at(8)\ #text(size: 5.5pt)[#row.at(9)]],
      row.at(10),
      [#row.at(11) #row.at(12)],
      [#row.at(15) #row.at(16)],
      row.at(13),
      row.at(14),
      row.at(17),
      row.at(18), row.at(19), row.at(20),
      row.at(21), row.at(22), row.at(23),
      if row.at(24) == "pending" { "Pendiente" } else { "Cancelado" },
    )).flatten(),
  )
} else {
  table(
    columns: (0.85in, 1.05in, 0.68in, 0.68in, 0.56in, 0.56in, 0.55in, 0.55in, 0.55in, 0.55in, 0.55in, 0.55in, 0.75in),
    align: (left, left, left, left, center, center, right, right, right, right, right, right, center),
    stroke: none,
    inset: (x: 2pt, y: 2pt),
    table.header(repeat: true, [*Cuenta*], [*Anexo*], [*Documento*], [*Ref. 2*], [*Fecha*], [*Vence*], [*MN Debe*], [*MN Haber*], [*MN Saldo*], [*US Debe*], [*US Haber*], [*US Saldo*], [*Estado*]),
    ..entries.map(row => (
      [#text(weight: "bold")[#row.at(5)]\ #text(size: 5.5pt)[#row.at(6)]],
      [#row.at(7)/#row.at(8)\ #text(size: 5.5pt)[#row.at(9)]],
      [#row.at(11) #row.at(12)],
      [#row.at(15) #row.at(16)],
      row.at(13),
      row.at(14),
      row.at(18), row.at(19), row.at(20),
      row.at(21), row.at(22), row.at(23),
      if row.at(24) == "pending" { "Pendiente" } else { "Cancelado" },
    )).flatten(),
  )
}
#v(7pt)
#align(left)[*Saldos por anexo y cuenta*]
#table(
  columns: (1.1in, 1.35in, 0.72in, 0.68in, 0.68in, 0.68in, 0.68in, 0.68in, 0.68in),
  align: (left, left, left, right, right, right, right, right, right),
  stroke: none,
  inset: (x: 2pt, y: 2pt),
  table.header(repeat: true, [*Tipo*], [*Cuenta*], [*Anexo*], [*MN Debe*], [*MN Haber*], [*MN Saldo*], [*US Debe*], [*US Haber*], [*US Saldo*]),
  ..totals.map(row => (
    if row.at(0) == "annex_total" { "Subtotal anexo" } else if row.at(0) == "account_total" { "Subtotal cuenta" } else { "Total general" },
    [#row.at(5) #text(size: 5.5pt)[#row.at(6)]],
    [#row.at(7)/#row.at(8)\ #row.at(9)],
    row.at(18), row.at(19), row.at(20),
    row.at(21), row.at(22), row.at(23),
  )).flatten(),
)
#v(5pt)
#text(size: 6pt)[Paridad parcial: MN y US se suman por separado a partir de los importes guardados; este reporte no convierte entre monedas. El CSV conserva las fechas de provisión y cancelación por moneda. La fecha de corte, los criterios exactos y la presentación no se compararon con un reporte CONCAR poblado.]
