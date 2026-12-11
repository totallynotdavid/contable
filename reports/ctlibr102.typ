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
  "record_type", "year", "currency", "rubric", "name", "calculation_type", "formula",
  "month_01", "month_02", "month_03", "month_04", "month_05", "month_06",
  "month_07", "month_08", "month_09", "month_10", "month_11", "month_12", "scope",
)
#if headings.len() != expected.len() or headings.zip(expected).any(((actual, expected)) => actual != expected) {
  panic("CSV columns do not match the CTLIBR102 report")
}
#let criteria = rows.at(1)
#if criteria.len() != headings.len() or criteria.at(0) != "criteria" or criteria.at(1) != year or criteria.at(2) != currency or criteria.at(19) != "partial" {
  panic("The CTLIBR102 criteria row is missing")
}
#let amount-pattern = regex("^-?[0-9]+[.][0-9]{2}$")
#let entries = rows.slice(2).map(row => {
  if row.len() != headings.len() { panic("CSV row has the wrong number of columns") }
  if row.at(0) != "detail" or row.at(1) != year or row.at(2) != currency or row.at(19) != "partial" {
    panic("Invalid CTLIBR102 report row")
  }
  if row.at(3) == "" or row.at(4) == "" { panic("Rubric rows need a code and name") }
  if row.at(5) != "FIL" and row.at(5) != "FOR" { panic("Invalid CTLIBR102 calculation type") }
  if row.slice(7, 19).any(value => value.match(amount-pattern) == none) {
    panic("Monthly values must use two decimal places")
  }
  row
})
#let months = ("Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec")
#set document(title: "Registro de costos · Formato 10.2")
#set page(paper: "a3", flipped: true, numbering: "1", margin: (x: 1cm, y: 1cm))
#set text(size: 8pt)
#align(center)[#text(size: 15pt, weight: "bold")[Registro de costos · Formato 10.2]]
#align(center)[Elementos del costo mensual · Año: #year · Moneda: #currency]
#v(8pt)
#if entries.len() == 0 {
  align(center)[No hay rubros configurados para este año.]
} else {
  table(
    columns: (0.45fr, 2.1fr, 0.5fr, 0.7fr, 0.7fr, 0.7fr, 0.7fr, 0.7fr, 0.7fr, 0.7fr, 0.7fr, 0.7fr, 0.7fr, 0.7fr, 0.7fr),
    align: (left, left, center, right, right, right, right, right, right, right, right, right, right, right, right),
    stroke: none,
    inset: (x: 3pt, y: 2pt),
    table.header(repeat: true,
      [*Rubro*], [*Descripción*], [*Tipo*],
      ..months.map(month => table.cell(align: center)[*#month*]),
    ),
    ..entries.map(row => (
      row.at(3), row.at(4), row.at(5), ..row.slice(7, 19),
    )).flatten(),
  )
}
#v(8pt)
#text(size: 8pt)[Parcial: no se encontró una descripción del Formato 10.2 en el manual suministrado. Esta implementación toma la selección de moneda y el acumulador mensual de doce periodos de CTLIB102, y evalúa los mismos rubros FIL/FOR que el Formato 10.1. El filtro por centro de costo y la paridad exacta de cálculo y presentación siguen pendientes de comparación con datos y resultados del sistema legado.]
