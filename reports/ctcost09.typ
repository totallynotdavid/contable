#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/workpaper.csv") }
#let month = sys.inputs.at("month", default: none)
#let currency = sys.inputs.at("currency", default: none)
#let center-start = sys.inputs.at("center-start", default: none)
#let center-end = sys.inputs.at("center-end", default: none)
#let mode = sys.inputs.at("mode", default: none)
#if month == none or currency == none { panic("Select a month and currency") }
#if center-start == none or center-end == none { panic("Select a cost-center range") }
#if mode != "mensual" and mode != "acumulado" { panic("Mode must be mensual or acumulado") }
#let rows = csv(source)
#if rows.len() < 2 { panic("The CSV needs a header and selection row") }
#let headings = rows.first()
#let expected = ("record_type", "month", "currency", "mode", "center_start", "center_end", "cost_center", "cost_center_name", "scope")
#if headings.len() < expected.len() or headings.slice(0, expected.len()).zip(expected).any(((actual, expected)) => actual != expected) {
  panic("CSV columns do not match the CTCOST09 report")
}
#if (headings.len() - expected.len()) % 2 != 0 { panic("Rubric columns need debit and credit pairs") }
#let criteria = rows.at(1)
#if criteria.len() != headings.len() or criteria.at(0) != "criteria" or criteria.at(8) != "partial" {
  panic("The CTCOST09 criteria row is missing")
}
#if criteria.at(1) != month or criteria.at(2) != currency or criteria.at(3) != mode or criteria.at(4) != center-start or criteria.at(5) != center-end {
  panic("CSV contains a different CTCOST09 selection")
}
#let amount-pattern = regex("^-?[0-9]+[.][0-9]{2}$")
#let entries = rows.slice(2).map(row => {
  if row.len() != headings.len() { panic("CSV row has the wrong number of columns") }
  if row.at(0) != "center" and row.at(0) != "grand_total" { panic("Invalid CTCOST09 record type") }
  for amount in row.slice(expected.len()) {
    if amount.match(amount-pattern) == none { panic("Invalid report amount " + amount) }
  }
  row
})
#let display(value) = if value == "" { "–" } else { value }
#let centers = entries.filter(row => row.at(0) == "center")
#let totals = entries.filter(row => row.at(0) == "grand_total")
#let total = if totals.len() == 0 { none } else { totals.first() }
#let rubric-headings = headings.slice(expected.len())
#let widths = (0.8fr, 1.5fr) + rubric-headings.map(_ => 0.9fr)
#set document(title: "Resumen columnado centro de costo y rubro")
#set page(paper: "a2", flipped: true, numbering: "1", margin: (x: 0.8cm, y: 0.9cm))
#set text(size: 7pt)
#align(center)[#text(size: 14pt, weight: "bold")[Resumen por centro de costo y rubro · CTCOST09]]
#align(center)[Mes: #month · Moneda: #currency · Modo: #mode · Centros: #center-start–#center-end]
#v(6pt)
#if centers.len() == 0 {
  align(center)[No hay movimientos para los filtros seleccionados.]
} else {
  table(
    columns: widths,
    align: (left, left, ..rubric-headings.map(_ => right)),
    stroke: none,
    inset: (x: 2pt, y: 2pt),
    table.header(repeat: true,
      [*Centro*], [*Descripción*],
      ..rubric-headings.map(header => [*#header*]),
    ),
    ..centers.map(row => (
      display(row.at(6)), display(row.at(7)),
      ..row.slice(expected.len()).map(display),
    )).flatten(),
  )
  if total != none {
    v(2pt)
    table(
      columns: widths,
      align: (left, left, ..rubric-headings.map(_ => right)),
      stroke: none,
      inset: (x: 2pt, y: 2pt),
      table.hline(stroke: 0.6pt),
      [*TOTAL GENERAL*], [],
      ..total.slice(expected.len()).map(display),
    )
  }
}
#v(6pt)
#text(size: 7pt)[Trabajo parcial: se conservan debe y haber por rubro; la fórmula neta y la presentación legacy no están verificadas.]
