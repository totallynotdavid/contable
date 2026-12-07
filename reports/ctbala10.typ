#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/ctbala10.csv") }
#let rows = csv(source)
#if rows.len() < 2 { panic("CTBALA10 CSV needs a header and criteria row") }
#let expected = (
  "record_type", "parity", "currency", "month_start", "month_end",
  "account_start", "account_end", "break_digits", "decimals",
  "percentage_mode", "spacing", "title", "period", "account",
  "account_name", "net_balance", "display_balance", "percentage",
)
#let headings = rows.first()
#if headings.len() != expected.len() or headings.zip(expected).any(((actual, expected)) => actual != expected) {
  panic("CSV columns do not match CTBALA10")
}
#let records = rows.slice(1)
#let criteria-rows = records.filter(row => row.at(0) == "criteria")
#if criteria-rows.len() != 1 { panic("CTBALA10 needs one criteria row") }
#let criteria = criteria-rows.first()
#if criteria.len() != expected.len() or criteria.at(1) != "partial" { panic("CTBALA10 criteria row is invalid") }
#let month-pattern = regex("^[0-9]{4}-(0[1-9]|1[0-2])$")
#if criteria.at(2) != "MN" and criteria.at(2) != "US" { panic("Currency must be MN or US") }
#if criteria.at(3).match(month-pattern) == none or criteria.at(4).match(month-pattern) == none or criteria.at(3) > criteria.at(4) {
  panic("Invalid month range")
}
#if criteria.at(5) == "" or criteria.at(6) == "" or criteria.at(5) > criteria.at(6) { panic("Invalid account range") }
#if criteria.at(7) not in ("0", "2", "3", "4") { panic("Break digits must be 0, 2, 3, or 4") }
#if criteria.at(8) not in ("S", "N") { panic("Decimals must be S or N") }
#if criteria.at(9) not in ("vertical", "horizontal") { panic("Invalid percentage mode") }
#if criteria.at(10) not in ("1", "2") { panic("Spacing must be 1 or 2") }
#if criteria.at(11) == "" { panic("Report title is required") }
#let amount-pattern = regex("^-?[0-9]+[.][0-9]{2}$")
#let percent-pattern = regex("^-?[0-9]+[.][0-9]{2}$")
#let movement-rows = records.filter(row => row.at(0) == "movement")
#for row in movement-rows {
  if row.len() != expected.len() or row.at(1) != "partial" {
    panic("CTBALA10 row is malformed or missing its partial marker")
  }
  if row.at(2) != criteria.at(2) or row.at(3) != criteria.at(3) or row.at(4) != criteria.at(4) {
    panic("CTBALA10 row selection does not match criteria")
  }
  if row.at(12).match(month-pattern) == none or row.at(13) == "" or row.at(14) == "" {
    panic("Invalid CTBALA10 account or period")
  }
  if row.at(15).match(amount-pattern) == none { panic("Invalid exact CTBALA10 balance") }
  if row.at(16) == "" { panic("CTBALA10 display balance is required") }
  if row.at(17) != "" and row.at(17).match(percent-pattern) == none { panic("Invalid CTBALA10 percentage") }
}
#if records.filter(row => row.at(0) != "criteria" and row.at(0) != "movement").len() > 0 {
  panic("Invalid CTBALA10 record type")
}
#let row-inset = if criteria.at(10) == "2" { 5pt } else { 2.5pt }
#set document(title: criteria.at(11))
#set page(paper: "a4", flipped: true, numbering: "1", margin: (x: 1cm, y: 1cm))
#set text(size: 9pt)
#align(center)[#text(size: 15pt, weight: "bold")[#criteria.at(11) · CTBALA10]]
#align(center)[#criteria.at(2) · #criteria.at(3) a #criteria.at(4) · cuentas #criteria.at(5)–#criteria.at(6)]
#align(center)[Quiebre: #if criteria.at(7) == "0" { "sin quiebre" } else { criteria.at(7) + " dígitos" } · Porcentaje: #criteria.at(9)]
#v(6pt)
#text(size: 7pt, fill: red)[Paridad parcial: se muestra el saldo neto acumulado al cierre de cada mes desde los movimientos CSV. La inclusión de saldos iniciales, filtros de estado, agrupación, porcentajes y presentación requieren comparación con CONCAR.]
#text(size: 7pt)[Porcentaje vertical usa el total neto del mes; porcentaje horizontal usa el total mensual acumulado por cuenta en el rango. Estas fórmulas siguen pendientes de validar con CONCAR.]
#v(6pt)
#if movement-rows.len() == 0 {
  align(center)[No hay saldos para los filtros seleccionados.]
} else {
  table(
    columns: (0.8in, 0.8in, 2fr, 1fr, 0.8fr),
    align: (left, left, left, right, right),
    stroke: none,
    inset: (x: 3pt, y: row-inset),
    table.header(repeat: true,
      [*Año-Mes*], [*Cuenta*], [*Descripción*], [*Saldo neto*], [*%*],
    ),
    ..movement-rows.map(row => (
      row.at(12), row.at(13), row.at(14), row.at(16),
      if row.at(17) == "" { "—" } else { row.at(17) + "%" },
    )).flatten(),
  )
}
