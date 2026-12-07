#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/ctcuen04.csv") }
#let rows = csv(source)
#if rows.len() < 2 { panic("CTCUEN04 CSV needs a header and criteria row") }
#let expected = (
  "record_type", "parity", "currency", "month_start", "month_end",
  "account_start", "account_end", "period", "account", "account_name",
  "prior_balance", "debit", "credit", "net", "current_balance",
)
#let headings = rows.first()
#if headings.len() != expected.len() or headings.zip(expected).any(((actual, expected)) => actual != expected) {
  panic("CSV columns do not match CTCUEN04")
}
#let records = rows.slice(1)
#let criteria-rows = records.filter(row => row.at(0) == "criteria")
#if criteria-rows.len() != 1 { panic("CTCUEN04 needs one criteria row") }
#let criteria = criteria-rows.first()
#if criteria.len() != expected.len() or criteria.at(1) != "partial" { panic("CTCUEN04 criteria row is invalid") }
#let month-pattern = regex("^[0-9]{4}-(0[1-9]|1[0-2])$")
#if criteria.at(2) != "MN" and criteria.at(2) != "US" { panic("Currency must be MN or US") }
#if criteria.at(3).match(month-pattern) == none or criteria.at(4).match(month-pattern) == none or criteria.at(3) > criteria.at(4) {
  panic("Invalid month range")
}
#if criteria.at(5) == "" or criteria.at(6) == "" or criteria.at(5) > criteria.at(6) { panic("Invalid account range") }
#let amount-pattern = regex("^-?[0-9]+[.][0-9]{2}$")
#let movement-rows = records.filter(row => row.at(0) == "movement")
#for row in movement-rows {
  if row.len() != expected.len() or row.at(1) != "partial" {
    panic("CTCUEN04 row is malformed or missing its partial marker")
  }
  if row.at(2) != criteria.at(2) or row.at(3) != criteria.at(3) or row.at(4) != criteria.at(4) {
    panic("CTCUEN04 row selection does not match criteria")
  }
  if row.at(7).match(month-pattern) == none or row.at(8) == "" or row.at(9) == "" {
    panic("Invalid CTCUEN04 account or period")
  }
  for amount in row.slice(10, 15) {
    if amount.match(amount-pattern) == none { panic("Invalid CTCUEN04 amount " + amount) }
  }
}
#if records.filter(row => row.at(0) != "criteria" and row.at(0) != "movement").len() > 0 {
  panic("Invalid CTCUEN04 record type")
}
#set document(title: "Movimiento anual mes-cuenta · CTCUEN04")
#set page(paper: "a4", flipped: true, numbering: "1", margin: (x: 1cm, y: 1cm))
#set text(size: 9pt)
#align(center)[#text(size: 15pt, weight: "bold")[Movimiento anual mes-cuenta · CTCUEN04]]
#align(center)[#criteria.at(2) · #criteria.at(3) a #criteria.at(4) · cuentas #criteria.at(5)–#criteria.at(6)]
#v(6pt)
#text(size: 7pt, fill: red)[Paridad parcial: usa la fecha del movimiento para ubicar cada fila y trata el subdiario 00 como saldo inicial. La selección por periodo, los asientos 00/92, los filtros de estado, los signos y la presentación deben compararse con CONCAR.]
#v(6pt)
#if movement-rows.len() == 0 {
  align(center)[No hay movimientos para los filtros seleccionados.]
} else {
  table(
    columns: (0.8in, 0.75in, 1.8fr, 1fr, 0.85fr, 0.85fr, 0.85fr, 1fr),
    align: (left, left, left, right, right, right, right, right),
    stroke: none,
    inset: (x: 3pt, y: 2.5pt),
    table.header(repeat: true,
      [*Año-Mes*], [*Cuenta*], [*Descripción*], [*Saldo anterior*],
      [*Debe*], [*Haber*], [*Neto*], [*Saldo actual*],
    ),
    ..movement-rows.map(row => (
      row.at(7), row.at(8), row.at(9), row.at(10),
      row.at(11), row.at(12), row.at(13), row.at(14),
    )).flatten(),
  )
}
