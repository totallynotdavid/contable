#let source = sys.inputs.at("data", default: none)
#if source == none { panic("Provide --input data=/path/to/ctbals02.csv") }
#let rows = csv(source)
#if rows.len() < 2 { panic("CTBALS02 CSV needs a header and at least one account") }
#let headings = rows.first()
#let expected = (
  "sunat_account", "sunat_name", "indicator", "currency", "opening_debit",
  "opening_credit", "movement_debit", "movement_credit", "transfer_debit",
  "transfer_credit", "rei_debit", "rei_credit", "additions", "deductions",
  "adjustment_debit", "adjustment_credit",
)
#if headings != expected { panic("CSV columns do not match the CTBALS02 workpaper") }
#let account-pattern = regex("^[0-9]{2,4}$")
#let amount-pattern = regex("^[0-9]+[.][0-9]{2}$")
#let accounts = rows.slice(1)
#for row in accounts {
  if row.len() != headings.len() { panic("CSV row has the wrong number of columns") }
  if row.at(0).match(account-pattern) == none { panic("Invalid SUNAT account code") }
  if row.at(2) not in ("1", "2", "3") { panic("Invalid SUNAT indicator") }
  if row.at(3) not in ("MN", "US") { panic("Invalid workpaper currency") }
  for index in range(4, 16) {
    let value = row.at(index)
    if value != "" and value.match(amount-pattern) == none {
      panic("Invalid amount in the CTBALS02 workpaper")
    }
  }
}
#let company = sys.inputs.at("company", default: "")
#let exercise = sys.inputs.at("exercise", default: "")
#let amount-headings = (
  "Saldo inicial D", "Saldo inicial H", "Movimiento D", "Movimiento H",
  "Transferencia D", "Transferencia H", "REI D", "REI H", "Adiciones",
  "Deducciones", "Ajuste NIIF D", "Ajuste NIIF H",
)
#set document(title: "Mantenimiento Balance de Comprobación SUNAT · CTBALS02")
#set page(paper: "a3", flipped: true, numbering: "1", margin: (x: 0.8cm, y: 0.8cm))
#set text(size: 7pt)
#if company != "" { align(center)[#text(size: 11pt, weight: "bold")[#company]] }
#align(center)[#text(size: 14pt, weight: "bold")[BALANCE DE COMPROBACIÓN SUNAT · CTBALS02]]
#if exercise != "" { align(center)[Ejercicio: #exercise] }
#v(5pt)
#text(fill: red)[Paridad parcial. La moneda de presentación, el redondeo y el diseño impreso heredado no están verificados. Los ajustes NIIF se conservan en CSV; el exportador PDT los rechaza si contienen importes porque su mapeo no está documentado.]
#v(6pt)
#table(
  columns: (0.55in, 1.5in, 0.35in, 0.35in, ..range(0, 12).map(_ => 0.72in)),
  align: (left, left, center, center, ..range(0, 12).map(_ => right)),
  stroke: none,
  inset: (x: 2pt, y: 3pt),
  table.header(repeat: true,
    [*Cuenta SUNAT*], [*Descripción*], [*Índice*], [*Moneda*],
    ..amount-headings.map(value => [*#value*]),
  ),
  ..accounts.map(row => (
    [#row.at(0)], [#row.at(1)], [#row.at(2)], [#row.at(3)],
    ..range(4, 16).map(index => [#row.at(index)]),
  )).flatten(),
)
