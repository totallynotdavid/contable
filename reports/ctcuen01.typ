#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/ctcuen01.csv") }
#let rows = csv(source)
#if rows.len() < 2 { panic("CTCUEN01 CSV needs a header and criteria row") }
#let expected = (
  "record_type", "parity", "year", "currency", "account_start", "account_end",
  "month_start", "month_end", "month", "account", "account_name",
  "prior_balance", "debit", "credit", "net", "current_balance",
)
#let headings = rows.first()
#if headings.len() != expected.len() or headings.zip(expected).any(((actual, expected)) => actual != expected) {
  panic("CSV columns do not match CTCUEN01")
}
#let records = rows.slice(1)
#let criteria-rows = records.filter(row => row.at(0) == "criteria")
#if criteria-rows.len() != 1 { panic("CTCUEN01 needs one criteria row") }
#let criteria = criteria-rows.first()
#if criteria.len() != expected.len() or criteria.at(1) != "partial" { panic("CTCUEN01 criteria row is invalid") }
#if criteria.at(2).match(regex("^[0-9]{4}$")) == none or criteria.at(2) == "0000" { panic("Invalid year") }
#if criteria.at(3) not in ("MN", "US") { panic("Currency must be MN or US") }
#if criteria.at(4) == "" or criteria.at(5) == "" or criteria.at(4) > criteria.at(5) { panic("Invalid account range") }
#if criteria.at(6).match(regex("^0[1-9]$|^1[0-2]$")) == none or criteria.at(7).match(regex("^0[1-9]$|^1[0-2]$")) == none or criteria.at(6) > criteria.at(7) { panic("Invalid month range") }
#let movement-rows = records.filter(row => row.at(0) == "movement")
#let amount-pattern = regex("^-?[0-9]+[.][0-9]{2}$")
#for row in movement-rows {
  if row.len() != expected.len() or row.at(1) != "partial" or row.at(2) != criteria.at(2) or row.at(3) != criteria.at(3) {
    panic("CTCUEN01 row is malformed or missing its partial marker")
  }
  if row.at(8).match(regex("^[0-9]{4}-(0[1-9]|1[0-2])$")) == none or row.at(9) == "" or row.at(10) == "" {
    panic("Invalid CTCUEN01 month or account")
  }
  for amount in row.slice(11, 16) {
    if amount.match(amount-pattern) == none { panic("Invalid CTCUEN01 amount " + amount) }
  }
}
#if records.filter(row => row.at(0) != "criteria" and row.at(0) != "movement").len() > 0 {
  panic("Invalid CTCUEN01 record type")
}
#set document(title: "Movimiento anual por cuenta · CTCUEN01")
#set page(paper: "a4", flipped: true, numbering: "1", margin: (x: 1.2cm, y: 1.1cm))
#set text(size: 8pt)
#align(center)[#text(size: 15pt, weight: "bold")[Movimiento anual por cuenta · CTCUEN01]]
#align(center)[Año: #criteria.at(2) · Moneda: #criteria.at(3) · Cuentas: #criteria.at(4)–#criteria.at(5)]
#align(center)[Meses: #criteria.at(6)–#criteria.at(7)]
#v(6pt)
#text(size: 7pt)[Paridad parcial: los saldos de apertura se toman de los subdiarios 00 y 92; el neto se calcula como debe menos haber. El año explícito, la presentación de meses sin movimiento y el diseño exacto siguen sin comparar con una salida CONCAR poblada.]
#v(6pt)
#if movement-rows.len() == 0 {
  align(center)[No hay movimientos para los filtros seleccionados.]
} else {
  table(
    columns: (0.8in, 0.8in, 2fr, 0.95in, 0.95in, 0.95in, 0.95in, 0.95in),
    align: (left, left, left, right, right, right, right, right),
    stroke: none,
    inset: (x: 3pt, y: 2.5pt),
    table.header(repeat: true,
      [*Año-Mes*], [*Cuenta*], [*Descripción*], [*Saldo anterior*],
      [*Debe*], [*Haber*], [*Neto*], [*Saldo actual*],
    ),
    ..movement-rows.map(row => (
      row.at(8), row.at(9), row.at(10), row.at(11),
      row.at(12), row.at(13), row.at(14), row.at(15),
    )).flatten(),
  )
}
