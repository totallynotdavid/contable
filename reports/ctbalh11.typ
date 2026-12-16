#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/ctbalh11.csv") }
#let rows = csv(source)
#let expected = (
  "record_type", "parity", "initial_period", "final_period", "currency",
  "include_opening", "closing_input_years", "account_from", "account_to",
  "period", "account", "account_name", "opening_balance", "debit",
  "credit", "net",
)
#let headings = rows.first()
#if rows.len() < 2 or headings.len() != expected.len() or headings.zip(expected).any(((actual, expected)) => actual != expected) {
  panic("CTBALH11 CSV columns do not match the report contract")
}
#let metadata = rows.slice(1).filter(row => row.at(0) == "meta")
#if metadata.len() != 1 or rows.at(1).at(0) != "meta" {
  panic("CTBALH11 needs one leading metadata row")
}
#let criteria = metadata.first()
#if criteria.len() != expected.len() or criteria.at(1) != "partial" {
  panic("CTBALH11 metadata is malformed or lacks its partial marker")
}
#let period-pattern = regex("^[0-9]{4}-(0[1-9]|1[0-2])$")
#let amount-pattern = regex("^-?[0-9]+[.][0-9]{2}$")
#if criteria.at(2).match(period-pattern) == none or criteria.at(3).match(period-pattern) == none or criteria.at(4) not in ("MN", "US") {
  panic("CTBALH11 metadata has an invalid range or currency")
}
#let report-rows = rows.slice(2)
#for row in report-rows {
  if row.len() != expected.len() or row.at(1) != "partial" {
    panic("CTBALH11 row is malformed or lacks its partial marker")
  }
  if row.at(0) not in ("detail", "total") or row.at(9).match(period-pattern) == none {
    panic("CTBALH11 row has an invalid type or period")
  }
  for amount in row.slice(12, 16) {
    if amount != "" and amount.match(amount-pattern) == none {
      panic("Invalid CTBALH11 amount " + amount)
    }
  }
}
#let company = sys.inputs.at("company", default: "")
#let cells(row) = (
  [#row.at(9)],
  [#if row.at(0) == "total" { strong("Totales") } else { row.at(10) }],
  [#row.at(11)],
  [#row.at(12)],
  [#row.at(13)],
  [#row.at(14)],
  [#row.at(15)],
)
#set document(title: "Comparativo de Cuentas entre años · CTBALH11")
#set page(numbering: "1", flipped: true, margin: (x: 1cm, y: 1cm))
#set text(size: 8pt)
#if company != "" { align(center)[#text(size: 11pt, weight: "bold")[#company]] }
#align(center)[#text(size: 15pt, weight: "bold")[Comparativo de Cuentas entre años · CTBALH11]]
#align(center)[Periodos: #criteria.at(2) a #criteria.at(3) · Moneda: #criteria.at(4) · Cuentas: #criteria.at(7) a #criteria.at(8)]
#if criteria.at(5) == "true" { align(center)[Saldo inicial por ejercicio incluido] }
#v(5pt)
#text(fill: red)[Paridad parcial: el neto de diciembre usa el cierre solo para los años con exportaciones CTCOMC/CTCOMD. El SQL recuperado usa DMNIMPOR para ese cálculo también en moneda US. No se comparó la presentación heredada ni el resultado contra una base SQL poblada.]
#v(7pt)
#if report-rows.len() == 0 {
  align(center)[No hay cuentas para los criterios seleccionados.]
} else {
  table(
    columns: (0.8fr, 0.8fr, 2fr, 1fr, 1fr, 1fr, 1fr),
    align: (left, left, left, right, right, right, right),
    stroke: none,
    inset: (x: 3pt, y: 3pt),
    table.header(repeat: true,
      [*Periodo*], [*Cuenta*], [*Descripción*], [*Saldo inicial*],
      [*Debe*], [*Haber*], [*Neto*],
    ),
    ..report-rows.map(row => cells(row)).flatten(),
  )
}
