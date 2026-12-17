#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/ctmovi26-anual.csv") }
#let rows = csv(source)
#if rows.len() < 3 { panic("CTMOVI26 needs a header, criteria row, and total row") }
#let headings = rows.first()
#let expected = (
  "record_type", "year", "measure", "parity", "subjournal", "subjournal_name",
  "month_01", "month_02", "month_03", "month_04", "month_05", "month_06",
  "month_07", "month_08", "month_09", "month_10", "month_11", "month_12", "year_total",
)
#if headings != expected { panic("CSV columns do not match CTMOVI26 annual workpaper") }
#let index(name) = {
  let positions = headings.enumerate().filter(((i, value)) => value == name)
  if positions.len() != 1 { panic("Expected one CSV column named " + name) }
  positions.first().first()
}
#let criteria = rows.at(1)
#if criteria.len() != headings.len() or criteria.at(index("record_type")) != "criteria" {
  panic("CTMOVI26 criteria row must follow the header")
}
#let year = criteria.at(index("year"))
#if year.match(regex("^[0-9]{4}$")) == none { panic("Invalid report year") }
#let measure = criteria.at(index("measure"))
#if measure != "comprobantes" and measure != "registros" { panic("Invalid report measure") }
#if criteria.at(index("parity")) != "partial" { panic("CTMOVI26 parity must be partial") }
#let month-columns = (
  "month_01", "month_02", "month_03", "month_04", "month_05", "month_06",
  "month_07", "month_08", "month_09", "month_10", "month_11", "month_12",
)
#let month-indices = month-columns.map(index)
#let month-names = ("Ene", "Feb", "Mar", "Abr", "May", "Jun", "Jul", "Ago", "Sep", "Oct", "Nov", "Dic")
#let count-pattern = regex("^(0|[1-9][0-9]*)$")
#let detail-rows = rows.slice(2, rows.len() - 1)
#for row in detail-rows {
  if row.len() != headings.len() or row.at(index("record_type")) != "detail" {
    panic("CTMOVI26 detail row has the wrong shape")
  }
  if row.at(index("year")) != year or row.at(index("measure")) != measure or row.at(index("parity")) != "partial" {
    panic("CTMOVI26 detail row differs from its criteria")
  }
  if row.at(index("subjournal")) == "" or row.at(index("subjournal_name")) == "" {
    panic("CTMOVI26 subjournal code and name are required")
  }
  for field in month-indices + (index("year_total"),) {
    if row.at(field).match(count-pattern) == none { panic("Invalid CTMOVI26 count") }
  }
}
#let grand-total = rows.last()
#if (
  grand-total.len() != headings.len()
  or grand-total.at(index("record_type")) != "total"
  or grand-total.at(index("year")) != year
  or grand-total.at(index("measure")) != measure
  or grand-total.at(index("parity")) != "partial"
) {
  panic("CTMOVI26 total row must be final and match its criteria")
}
#for field in month-indices + (index("year_total"),) {
  if grand-total.at(field).match(count-pattern) == none { panic("Invalid CTMOVI26 total") }
}
#let measure-label = if measure == "comprobantes" { "Comprobantes" } else { "Registros" }
#let report-table = table(
  columns: (0.5in, 1.45fr, ..month-indices.map(_ => 0.48in), 0.55in),
  align: (left, left, ..month-indices.map(_ => right), right),
  stroke: none,
  inset: (x: 2pt, y: 3pt),
  table.header(
    repeat: true,
    [*Subdiario*], [*Descripción*],
    ..month-names.map(name => [*#name*]), [*Total*],
  ),
  ..detail-rows.map(row => (
    row.at(index("subjournal")),
    row.at(index("subjournal_name")),
    ..month-indices.map(field => row.at(field)),
    row.at(index("year_total")),
  )).flatten(),
  table.hline(),
  [*Total*], [],
  ..month-indices.map(field => [*#grand-total.at(field)*]),
  [*#grand-total.at(index("year_total"))*],
)
#set document(title: "Conteo anual de comprobantes")
#set page(width: 297mm, height: 210mm, margin: (x: 0.6cm, y: 0.8cm))
#set text(size: 7pt)
#align(center)[#text(size: 14pt, weight: "bold")[Conteo anual de comprobantes · #year]]
#align(center)[#measure-label por subdiario]
#v(6pt)
#text(size: 6pt, fill: gray)[Paridad del reporte anual no verificada.] 
#v(5pt)
#if detail-rows.len() == 0 {
  align(center)[No hay subdiarios en Table 02.]
} else {
  report-table
}
