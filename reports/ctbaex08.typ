#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/ctbaex08.csv") }
#let rows = csv(source)
#let expected = (
  "record_type", "parity", "month", "currency", "consider_net_month",
  "spacing", "external_code", "external_description", "account",
  "account_description", "month_debit", "month_credit", "month_net",
  "reported_debit", "reported_credit", "opening_balance", "closing_balance",
)
#if rows.len() < 2 { panic("CTBAEX08 CSV needs a header and criteria row") }
#let headings = rows.first()
#if headings.len() != expected.len() or headings.zip(expected).any(((actual, wanted)) => actual != wanted) {
  panic("CSV columns do not match the CTBAEX08 workpaper")
}
#let data-rows = rows.slice(1)
#let criteria-rows = data-rows.filter(row => row.at(0) == "criteria")
#if criteria-rows.len() != 1 { panic("CTBAEX08 needs one criteria row") }
#let criteria = criteria-rows.first()
#if criteria.len() != headings.len() or criteria.at(1) != "partial" {
  panic("CTBAEX08 criteria row is malformed or missing its partial marker")
}
#if not (criteria.at(3) == "MN" or criteria.at(3) == "US") {
  panic("CTBAEX08 currency must be MN or US")
}
#if not (criteria.at(4) == "S" or criteria.at(4) == "N") {
  panic("CTBAEX08 net-month option must be S or N")
}
#if not (criteria.at(5) == "1" or criteria.at(5) == "2") {
  panic("CTBAEX08 spacing must be 1 or 2")
}
#let entries = data-rows.filter(row => row.at(0) != "criteria")
#for row in entries {
  if row.len() != headings.len() or row.at(1) != "partial" {
    panic("CTBAEX08 row is malformed or missing its partial marker")
  }
  if row.at(0) != "external" and row.at(0) != "account" {
    panic("Unknown CTBAEX08 record type " + row.at(0))
  }
}

#let movement-debit = if criteria.at(4) == "S" { "Neto mes debe" } else { "Debe mes" }
#let movement-credit = if criteria.at(4) == "S" { "Neto mes haber" } else { "Haber mes" }
#let vertical-inset = if criteria.at(5) == "1" { 2pt } else { 4pt }
#set document(title: "Comprobación Exterior · CTBAEX08")
#set page(paper: "a4", margin: (x: 1cm, y: 1cm), numbering: "1")
#set text(size: 8pt)
#align(center)[#text(size: 14pt, weight: "bold")[Comprobación Exterior · CTBAEX08]]
#align(center)[Periodo #criteria.at(2) · Moneda #criteria.at(3)]
#v(6pt)
#block(fill: rgb("#fff1c2"), inset: 6pt)[
  *Reporte parcial.* La agrupación usa la referencia `legacy_PCTAEXT` de las cuentas activas. El neto mensual y los saldos se derivan del diario CSV; las fórmulas y la presentación exacta del reporte heredado no se han comparado.
]
#v(6pt)
#if entries.len() == 0 { align(center)[No hay cuentas con movimientos o saldo exterior en el periodo.] }
#table(
  columns: (2.2fr, 2.2fr, 0.8fr, 0.8fr, 0.9fr, 0.9fr),
  align: (left, left, right, right, right, right),
  inset: (x: 3pt, y: vertical-inset),
  stroke: (x: none, y: 0.4pt + luma(210)),
  table.header(repeat: true,
    [*Cuenta exterior*], [*Cuenta empresa*], [*#movement-debit*], [*#movement-credit*], [*Saldo inicial*], [*Saldo final*],
  ),
  ..entries.map(row => {
    let month-debit = if criteria.at(4) == "S" { row.at(13) } else { row.at(10) }
    let month-credit = if criteria.at(4) == "S" { row.at(14) } else { row.at(11) }
    if row.at(0) == "external" {
      ([*#row.at(6) · #row.at(7)*], [], [*#month-debit*], [*#month-credit*], [*#row.at(15)*], [*#row.at(16)*])
    } else {
      ([], [#row.at(8) · #row.at(9)], [#month-debit], [#month-credit], [#row.at(15)], [#row.at(16)])
    }
  }).flatten(),
)
