#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/rates.csv") }
#let rows = csv(source)
#let expected = ("date", "currency", "buy", "sell")
#if rows.len() < 2 { panic("CTCAMB03 needs a header and at least one rate") }
#let headings = rows.first()
#if headings.len() != expected.len() or headings.zip(expected).any(((actual, wanted)) => actual != wanted) {
  panic("CSV columns do not match the CTCAMB03 rate report")
}
#let entries = rows.slice(1)
#let report-date = entries.first().at(0)
#let date-pattern = regex("^[0-9]{4}-[0-9]{2}-[0-9]{2}$")
#let currency-pattern = regex("^[A-Z]{2}$")
#let rate-pattern = regex("^[0-9]+([.][0-9]{1,7})?$")
#for row in entries {
  if row.len() != headings.len() or row.at(0) != report-date {
    panic("CTCAMB03 rows must have one date and four columns")
  }
  if row.at(0).match(date-pattern) == none or row.at(1).match(currency-pattern) == none {
    panic("CTCAMB03 row has an invalid date or currency")
  }
  for rate in (row.at(2), row.at(3)) {
    if rate.match(rate-pattern) == none { panic("CTCAMB03 row has an invalid rate") }
  }
}
#set document(title: "Emisión Tipo de Cambio · CTCAMB03")
#set page(paper: "a4", margin: (x: 1.6cm, y: 1.6cm))
#set text(size: 10pt)
#align(center)[#text(size: 15pt, weight: "bold")[Emisión Tipo de Cambio · CTCAMB03]]
#align(center)[Fecha #report-date]
#v(8pt)
#table(
  columns: (1fr, 1fr, 1fr),
  align: (left, right, right),
  stroke: none,
  table.header(repeat: true, [*Moneda*], [*Cambio compra*], [*Cambio venta*]),
  ..entries.map(row => (row.at(1), row.at(2), row.at(3))).flatten(),
)
#v(8pt)
#block(fill: rgb("#fff1c2"), inset: 6pt)[
  *Paridad parcial.* La selección usa fecha y, si se indicó, moneda. No se ha comparado el orden ni la presentación impresa con CONCAR.
]
