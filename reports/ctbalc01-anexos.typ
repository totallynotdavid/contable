#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/ctbalc01-anexos.csv") }
#let rows = csv(source)
#let expected = (
  "record_type", "parity", "month", "currency", "include_movements",
  "account", "account_name", "balance_level", "annex_type", "annex",
  "annex_name", "opening_balance", "debit", "credit", "closing_balance",
)
#if rows.len() < 2 { panic("CTBALC01 annex CSV needs a header and criteria row") }
#if rows.first().len() != expected.len() or rows.first().zip(expected).any(((actual, expected)) => actual != expected) {
  panic("CSV columns do not match the CTBALC01 annex contract")
}
#let data-rows = rows.slice(1)
#let criteria-rows = data-rows.filter(row => row.at(0) == "criteria")
#if criteria-rows.len() != 1 or data-rows.first().at(0) != "criteria" {
  panic("CTBALC01 annex CSV needs one leading criteria row")
}
#let criteria = criteria-rows.first()
#if criteria.len() != expected.len() or criteria.at(1) != "partial" {
  panic("CTBALC01 annex criteria is malformed or lacks its partial marker")
}
#if criteria.at(2).match(regex("^[0-9]{4}-(0[1-9]|1[0-2])$")) == none or criteria.at(3) not in ("MN", "US") or criteria.at(4) not in ("true", "false") or criteria.at(7) not in ("2", "3") {
  panic("CTBALC01 annex criteria has an invalid selection")
}
#let amount-pattern = regex("^-?[0-9]+[.][0-9]{2}$")
#let report-rows = data-rows.slice(1)
#for row in report-rows {
  if row.len() != expected.len() or row.at(0) != "annex" or row.at(1) != "partial" {
    panic("CTBALC01 annex row is malformed or lacks its partial marker")
  }
  if row.at(2) != criteria.at(2) or row.at(3) != criteria.at(3) or row.at(4) != criteria.at(4) or row.at(5) != criteria.at(5) or row.at(7) != criteria.at(7) {
    panic("CTBALC01 annex row does not match the selected criteria")
  }
  for amount in row.slice(11, 15) {
    if amount.match(amount-pattern) == none { panic("Invalid CTBALC01 annex amount " + amount) }
  }
}
#let company = sys.inputs.at("company", default: "")
#let account = criteria.at(5)
#let account-name = criteria.at(6)
#let month = criteria.at(2)
#let currency = criteria.at(3)
#let include-movements = criteria.at(4) == "true"
#let annex-label(row) = {
  let code = if row.at(8) == "" { row.at(9) } else if row.at(9) == "" { row.at(8) } else { row.at(8) + "-" + row.at(9) }
  let name = row.at(10)
  if code == "" { name } else if name == "" { code } else { code + ": " + name }
}
#let cells(row) = (
  [#annex-label(row)],
  [#row.at(11)],
  [#row.at(12)],
  [#row.at(13)],
  [#row.at(14)],
)
#set document(title: "Detalle por anexo · CTBALC01")
#set page(numbering: "1", margin: (x: 1.2cm, y: 1.2cm))
#set text(size: 9pt)
#if company != "" { align(center)[#text(size: 11pt, weight: "bold")[#company]] }
#align(center)[#text(size: 14pt, weight: "bold")[Consulta de Balance de Comprobación · CTBALC01]]
#align(center)[Periodo: #month · Moneda: #currency · Cuenta: #account · #account-name]
#align(center)[Incluir cuentas con movimiento: #(if include-movements { "Sí" } else { "No" })]
#v(5pt)
#text(fill: red)[Paridad parcial: el saldo por anexo usa el diario CSV y la fecha normalizada. El período derivado, los saldos por nivel de cuenta y la presentación heredada no se han comparado.]
#v(7pt)
#if report-rows.len() == 0 {
  align(center)[No hay anexos para los criterios seleccionados.]
} else {
  table(
    columns: (2fr, 1.2fr, 1.2fr, 1.2fr, 1.2fr),
    align: (left, right, right, right, right),
    stroke: none,
    inset: (x: 3pt, y: 3pt),
    table.header(repeat: true,
      [*Anexo*], [*Saldo inicial*], [*Débitos*], [*Créditos*], [*Saldo final*],
    ),
    ..report-rows.map(row => cells(row)).flatten(),
  )
}
