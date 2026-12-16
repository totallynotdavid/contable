#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/ctbalc01-detalle.csv") }
#let rows = csv(source)
#let expected = (
  "record_type", "parity", "month", "currency", "account", "account_name",
  "subjournal", "voucher", "date", "annex_type", "annex", "annex_name",
  "cost_center", "cost_center_name", "debit", "credit", "document_type",
  "document_number", "document_date", "due_date", "area", "area_name",
  "glosa", "reference_annex_type", "reference_annex", "reference_annex_name",
)
#if rows.len() < 2 { panic("CTBALC01 detail CSV needs a header and criteria row") }
#if rows.first().len() != expected.len() or rows.first().zip(expected).any(((actual, expected)) => actual != expected) {
  panic("CSV columns do not match the CTBALC01 detail contract")
}
#let data-rows = rows.slice(1)
#let criteria-rows = data-rows.filter(row => row.at(0) == "criteria")
#if criteria-rows.len() != 1 or data-rows.first().at(0) != "criteria" {
  panic("CTBALC01 detail needs one leading criteria row")
}
#let criteria = criteria-rows.first()
#if criteria.len() != expected.len() or criteria.at(1) != "partial" {
  panic("CTBALC01 detail criteria is malformed or lacks its partial marker")
}
#if criteria.at(2).match(regex("^[0-9]{4}-(0[1-9]|1[0-2])$")) == none or criteria.at(3) not in ("MN", "US") or criteria.at(4) == "" {
  panic("CTBALC01 detail criteria has an invalid month, currency, or account")
}
#let amount-pattern = regex("^-?[0-9]+[.][0-9]{2}$")
#let detail-rows = data-rows.slice(1)
#let totals = detail-rows.filter(row => row.at(0) == "total")
#if totals.len() != 1 { panic("CTBALC01 detail needs one total row") }
#for row in detail-rows {
  if row.len() != expected.len() or row.at(1) != "partial" {
    panic("CTBALC01 detail row is malformed or lacks its partial marker")
  }
  if row.at(0) not in ("movement", "total") or row.at(2) != criteria.at(2) or row.at(3) != criteria.at(3) or row.at(4) != criteria.at(4) {
    panic("CTBALC01 detail row does not match the selected criteria")
  }
  if row.at(14).match(amount-pattern) == none or row.at(15).match(amount-pattern) == none {
    panic("CTBALC01 detail row has an invalid amount")
  }
}
#let company = sys.inputs.at("company", default: "")
#let account = criteria.at(4)
#let account-name = criteria.at(5)
#let month = criteria.at(2)
#let currency = criteria.at(3)
#let report-rows = detail-rows
#let shown-annex(row, type-index, code-index, name-index) = {
  let kind = row.at(type-index)
  let code = row.at(code-index)
  let key = if kind == "" { code } else if code == "" { kind } else { kind + "-" + code }
  let name = row.at(name-index)
  if key == "" { name } else if name == "" { key } else { key + ": " + name }
}
#let cells(row) = (
  [#row.at(6)],
  [#row.at(7)],
  [#row.at(8)],
  [#if row.at(0) == "total" { "TOTAL" } else { shown-annex(row, 9, 10, 11) }],
  [#if row.at(13) == "" { row.at(12) } else { row.at(12) + ": " + row.at(13) }],
  [#row.at(14)],
  [#row.at(15)],
  [#row.at(16) #row.at(17)],
  [#row.at(18)],
  [#row.at(19)],
  [#if row.at(21) == "" { row.at(20) } else { row.at(20) + ": " + row.at(21) }],
  [#row.at(22)],
  [#shown-annex(row, 23, 24, 25)],
)
#let styled-cells(row) = if row.at(0) == "total" {
  cells(row).map(cell => strong(cell))
} else {
  cells(row)
}
#set document(title: "Detalle de cuenta · CTBALC01")
#set page(numbering: "1", flipped: true, margin: (x: 0.7cm, y: 0.8cm))
#set text(size: 6.5pt)
#if company != "" { align(center)[#text(size: 10pt, weight: "bold")[#company]] }
#align(center)[#text(size: 13pt, weight: "bold")[Consulta de Balance de Comprobación · CTBALC01]]
#align(center)[Periodo: #month · Moneda: #currency · Cuenta: #account · #account-name]
#v(4pt)
#text(fill: red)[Paridad parcial: el detalle cubre cuentas de nivel 1. Usa DFECCOM2 cuando el CSV incluye dfeccom2; date es la alternativa no verificada. Los niveles 2 y 3, el orden SQL y la presentación heredada no se han comparado.]
#v(6pt)
#table(
  columns: (0.6fr, 0.7fr, 0.8fr, 1.4fr, 1.4fr, 0.9fr, 0.9fr, 1.2fr, 0.8fr, 0.8fr, 1.2fr, 2fr, 1.3fr),
  align: (left, left, left, left, left, right, right, left, left, left, left, left, left),
  stroke: none,
  inset: (x: 2pt, y: 2.5pt),
  table.header(repeat: true,
    [*Subdiario*], [*Comprobante*], [*Fecha*], [*Anexo*], [*Centro costo*],
    [*Debe*], [*Haber*], [*Documento*], [*Fecha doc.*], [*Vencimiento*],
    [*Área*], [*Glosa*], [*Anexo ref.*],
  ),
  ..report-rows.map(row => styled-cells(row)).flatten(),
)
