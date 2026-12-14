#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/ctbalc01.csv") }
#let rows = csv(source)
#if rows.len() < 2 { panic("CTBALC01 CSV needs a header and criteria row") }
#let headings = rows.first()
#let expected = (
  "record_type", "parity", "month", "currency", "include_movements",
  "account", "account_name", "account_type", "level_marker",
  "opening_balance", "debit", "credit", "closing_balance",
)
#if headings.len() != expected.len() or headings.zip(expected).any(((actual, expected)) => actual != expected) {
  panic("CSV columns do not match the CTBALC01 contract")
}
#let data-rows = rows.slice(1)
#let criteria-rows = data-rows.filter(row => row.at(0) == "criteria")
#if criteria-rows.len() != 1 or data-rows.first().at(0) != "criteria" {
  panic("CTBALC01 needs one leading criteria row")
}
#let criteria = criteria-rows.first()
#if criteria.len() != expected.len() or criteria.at(1) != "partial" {
  panic("CTBALC01 criteria row is malformed or lacks its partial marker")
}
#if criteria.at(2).match(regex("^[0-9]{4}-(0[1-9]|1[0-2])$")) == none or criteria.at(3) not in ("MN", "US") or criteria.at(4) not in ("true", "false") {
  panic("CTBALC01 criteria has an invalid month, currency, or movement option")
}
#let amount-pattern = regex("^-?[0-9]+[.][0-9]{2}$")
#let report-rows = data-rows.slice(1)
#for row in report-rows {
  if row.len() != expected.len() or row.at(1) != "partial" {
    panic("CTBALC01 row is malformed or lacks its partial marker")
  }
  if row.at(0) not in ("account", "title", "total") or row.at(2) != criteria.at(2) or row.at(3) != criteria.at(3) or row.at(4) != criteria.at(4) {
    panic("CTBALC01 row does not match the selected criteria")
  }
  for amount in row.slice(9, 13) {
    if amount.match(amount-pattern) == none { panic("Invalid CTBALC01 amount " + amount) }
  }
}
#let company = sys.inputs.at("company", default: "")
#let month = criteria.at(2)
#let currency = criteria.at(3)
#let include-movements = criteria.at(4) == "true"
#let row-label(row) = if row.at(0) == "title" { "Título" } else if row.at(0) == "total" { "Total" } else { "Cuenta" }
#let cells(row) = (
  [#row-label(row)],
  [#row.at(8) #row.at(5)],
  [#row.at(6)],
  [#row.at(7)],
  [#row.at(9)],
  [#row.at(10)],
  [#row.at(11)],
  [#row.at(12)],
)
#let styled-cells(row) = if row.at(0) in ("title", "total") {
  cells(row).map(cell => strong(cell))
} else {
  cells(row)
}
#set document(title: "Consulta de Balance de Comprobación · CTBALC01")
#set page(numbering: "1", flipped: true, margin: (x: 1cm, y: 1cm))
#set text(size: 8pt)
#if company != "" { align(center)[#text(size: 11pt, weight: "bold")[#company]] }
#align(center)[#text(size: 15pt, weight: "bold")[Consulta de Balance de Comprobación · CTBALC01]]
#align(center)[Periodo: #month · Moneda: #currency · Incluir movimientos sin saldo: #(if include-movements { "Sí" } else { "No" })]
#v(5pt)
#text(fill: red)[Paridad parcial: los saldos se reconstruyen desde el diario del ejercicio seleccionado. La acumulación mensual SQL, el arrastre de ejercicios anteriores, el detalle de doble clic y la presentación heredada no se han comparado.]
#v(7pt)
#if report-rows.len() == 0 {
  align(center)[No hay cuentas para los criterios seleccionados.]
} else {
  table(
    columns: (0.7fr, 1fr, 2.2fr, 0.7fr, 1.15fr, 1.15fr, 1.15fr, 1.2fr),
    align: (left, left, left, center, right, right, right, right),
    stroke: none,
    inset: (x: 3pt, y: 3pt),
    table.header(repeat: true,
      [*Tipo*], [*Cuenta*], [*Descripción*], [*Naturaleza*],
      [*Saldo inicial*], [*Débitos*], [*Créditos*], [*Saldo final*],
    ),
    ..report-rows.map(row => styled-cells(row)).flatten(),
  )
}
