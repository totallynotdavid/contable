#let source = sys.inputs.at("data", default: none)
#let selected-month = sys.inputs.at("month", default: none)
#let selected-center = sys.inputs.at("center", default: none)
#let selected-annex = sys.inputs.at("annex-start", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/ctcost44.csv") }
#if selected-month == none or selected-center == none or selected-annex == none { panic("Provide the CTCOST44 selection inputs") }
#let rows = csv(source)
#let expected = (
  "record_type", "parity", "legacy_status", "month", "cost_center", "cost_center_name",
  "voucher_date", "account", "account_name", "annex_type", "annex", "document_type",
  "document_number", "document_date", "bank_reference", "memo", "currency", "side", "amount",
)
#if rows.len() < 2 or rows.first().len() != expected.len() or rows.first().zip(expected).any(((actual, wanted)) => actual != wanted) {
  panic("CSV columns do not match the CTCOST44 workpaper")
}
#let criteria = rows.at(1)
#if criteria.len() != expected.len() or criteria.at(0) != "criteria" or criteria.at(1) != "partial" or criteria.at(2) != "obsolete" {
  panic("CTCOST44 criteria row is missing its partial or obsolete marker")
}
#if criteria.at(3) != selected-month or criteria.at(4) != selected-center or criteria.at(10) != selected-annex {
  panic("CSV contains a different CTCOST44 selection")
}
#let details = rows.slice(2)
#for row in details {
  if row.len() != expected.len() or row.at(0) != "detail" or row.at(1) != "partial" or row.at(2) != "obsolete" {
    panic("CTCOST44 detail row is malformed")
  }
  if row.at(3) != selected-month or row.at(4) != selected-center {
    panic("CTCOST44 detail row does not match the selected month and center")
  }
  if row.at(16) not in ("MN", "US") or row.at(17) not in ("D", "H") {
    panic("CTCOST44 detail row has an invalid currency or side")
  }
}
#let display(value) = if value == "" { "–" } else { value }
#let document(row) = (row.at(11) + " " + row.at(12)).trim()
#let company = criteria.at(5)
#set document(title: "CTCOST44 · movimientos por obra")
#set page(paper: "a3", flipped: true, margin: (x: 1cm, y: 1cm))
#set text(size: 8pt)
#align(center)[#text(size: 14pt, weight: "bold")[CTCOST44 · movimientos por obra]]
#align(center)[#company · Mes #selected-month · Centro #selected-center · Desde anexo #display(selected-annex)]
#v(5pt)
#block(fill: rgb("#fff1c2"), inset: 6pt)[
  *Trabajo parcial.* El manual 2015 marca esta opción como en desuso. Este trabajo muestra los movimientos del CSV por mes de comprobante y centro, con un filtro nativo desde el código de anexo. No valida el cierre de comprobantes ni calcula ingresos, egresos o saldo. La selección y presentación no se han comparado con CONCAR.
]
#v(5pt)
#if details.len() == 0 {
  align(center)[No hay movimientos para los filtros seleccionados.]
} else {
  table(
    columns: (0.7fr, 0.6fr, 1.2fr, 0.7fr, 1fr, 0.7fr, 0.8fr, 1.1fr, 1.1fr, 1.8fr, 0.5fr, 0.5fr, 0.7fr),
    align: (left, left, left, left, left, left, left, left, left, left, center, center, right),
    stroke: none,
    inset: (x: 2pt, y: 2pt),
    table.header(repeat: true,
      [*Fecha*], [*Cuenta*], [*Nombre cuenta*], [*Anexo tipo*], [*Anexo*], [*Tipo doc.*],
      [*Núm. doc.*], [*Fecha doc.*], [*Núm. cheque*], [*Concepto*], [*Mon.*], [*D/H*], [*Importe*],
    ),
    ..details.map(row => (
      display(row.at(6)), display(row.at(7)), display(row.at(8)), display(row.at(9)),
      display(row.at(10)), display(row.at(11)), display(row.at(12)), display(row.at(13)),
      display(row.at(14)), display(row.at(15)), row.at(16), row.at(17), row.at(18),
    )).flatten(),
  )
}
