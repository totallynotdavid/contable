#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/workpaper.csv") }
#let year = sys.inputs.at("year", default: none)
#let currency = sys.inputs.at("currency", default: none)
#if year == none or year.match(regex("^[0-9]{4}$")) == none { panic("Select a report year") }
#if currency != "MN" and currency != "US" { panic("Currency must be MN or US") }
#let rows = csv(source)
#if rows.len() < 2 { panic("The CSV needs a header and criteria row") }
#let headings = rows.first()
#let expected = (
  "record_type", "year", "currency", "rubric", "name", "calculation_type", "formula", "value", "scope",
)
#if headings.len() != expected.len() or headings.zip(expected).any(((actual, expected)) => actual != expected) {
  panic("CSV columns do not match the CTLIBR103 report")
}
#let criteria = rows.at(1)
#if criteria.len() != headings.len() or criteria.at(0) != "criteria" or criteria.at(1) != year or criteria.at(2) != currency or criteria.at(8) != "partial" {
  panic("The CTLIBR103 criteria row is missing")
}
#let amount-pattern = regex("^-?[0-9]+[.][0-9]{2}$")
#let entries = rows.slice(2).map(row => {
  if row.len() != headings.len() { panic("CSV row has the wrong number of columns") }
  if row.at(0) != "detail" or row.at(1) != year or row.at(2) != currency or row.at(8) != "partial" {
    panic("Invalid CTLIBR103 report row")
  }
  if row.at(3) == "" or row.at(4) == "" { panic("Rubric rows need a code and name") }
  if row.at(5) != "FIL" and row.at(5) != "FOR" and row.at(5) != "IMPORTE" {
    panic("Invalid CTLIBR103 calculation type")
  }
  if row.at(7).match(amount-pattern) == none { panic("Invalid CTLIBR103 amount") }
  row
})
#set document(title: "Estado de costo de producción · Formato 10.3")
#set page(paper: "a4", numbering: "1", margin: (x: 1.5cm, y: 1.5cm))
#set text(size: 9pt)
#align(center)[#text(size: 15pt, weight: "bold")[Estado de costo de producción valorizado]]
#align(center)[Formato 10.3 · Año: #year · Moneda: #currency]
#v(8pt)
#table(
  columns: (0.45fr, 2.6fr, 0.75fr, 2fr, 1fr),
  align: (left, left, center, left, right),
  stroke: none,
  inset: (x: 4pt, y: 3pt),
  table.header(repeat: true,
    [*Rubro*], [*Descripción*], [*Tipo*], [*Fórmula*], [*Importe*],
  ),
  ..entries.map(row => (row.at(3), row.at(4), row.at(5), if row.at(6) == "" { "–" } else { row.at(6) }, row.at(7))).flatten(),
)
#v(8pt)
#text(size: 8pt)[Parcial: la fuente recuperada establece el cálculo 04 = 041 + 042 + 043, 05 = 01 + 02 + 03 + 041 + 042 + 043 y 08 = 05 + 06 - 07. Esta versión suma movimientos anuales debitados menos acreditados en las rubricas FIL y toma los inventarios inicial/final de un CSV por año y moneda. Reutiliza temporalmente la configuración CSV del Formato 10.1; la importación directa de CTLIBR103, los filtros por centro de costo, la fuente del inventario y la paridad exacta siguen pendientes.]
