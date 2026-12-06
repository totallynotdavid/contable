#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/workpaper.csv") }
#let date-start = sys.inputs.at("date-start", default: none)
#let date-end = sys.inputs.at("date-end", default: none)
#let center-start = sys.inputs.at("center-start", default: none)
#let center-end = sys.inputs.at("center-end", default: none)
#let area-start = sys.inputs.at("area-start", default: none)
#let area-end = sys.inputs.at("area-end", default: none)
#let change-sign = sys.inputs.at("change-sign", default: none)
#let page-break = sys.inputs.at("page-break", default: none)
#let spacing = sys.inputs.at("spacing", default: none)
#if date-start == none or date-end == none { panic("Select an inclusive date range") }
#if center-start == none or center-end == none { panic("Select a cost-center range") }
#if area-start == none or area-end == none { panic("Select an area range") }
#if change-sign != "S" and change-sign != "N" { panic("Change sign must be S or N") }
#if page-break != "S" and page-break != "N" { panic("Page break must be S or N") }
#if spacing == none or spacing.match(regex("^[0-9]$")) == none { panic("Spacing must be an integer from 0 through 9") }
#let selection = (date-start, date-end, center-start, center-end, area-start, area-end, change-sign, page-break, spacing)
#let rows = csv(source)
#if rows.len() < 2 { panic("The CSV needs a header and criteria row") }
#let headings = rows.first()
#let expected = (
  "record_type", "cost_center", "cost_center_name", "area", "area_name", "amount_us", "amount_mn", "scope",
  "filter_date_start", "filter_date_end", "filter_center_start", "filter_center_end", "filter_area_start",
  "filter_area_end", "filter_change_sign", "filter_page_break", "filter_spacing",
)
#if headings.len() != expected.len() or headings.zip(expected).any(((actual, expected)) => actual != expected) {
  panic("CSV columns do not match the CTCOST42 report")
}
#let criteria = rows.at(1)
#if criteria.len() != headings.len() or criteria.at(0) != "criteria" or criteria.at(7) != "partial" {
  panic("The CTCOST42 criteria row is missing")
}
#if criteria.slice(8) != selection { panic("CSV contains a different CTCOST42 selection") }
#let amount-pattern = regex("^-?[0-9]+[.][0-9]{2}$")
#let entries = rows.slice(2).map(row => {
  if row.len() != headings.len() { panic("CSV row has the wrong number of columns") }
  if row.at(0) != "area_total" and row.at(0) != "center_total" and row.at(0) != "grand_total" {
    panic("Invalid CTCOST42 record type")
  }
  if row.at(7) != "partial" { panic("CTCOST42 scope must be partial") }
  if row.at(5).match(amount-pattern) == none or row.at(6).match(amount-pattern) == none {
    panic("Invalid CTCOST42 amount")
  }
  if row.at(0) == "area_total" and (row.at(1) == "" or row.at(2) == "" or row.at(3) == "" or row.at(4) == "") {
    panic("Area totals need center and area codes and names")
  }
  row
})
#let area-rows = entries.filter(row => row.at(0) == "area_total")
#let center-codes = area-rows.map(row => row.at(1)).dedup()
#let display(value) = if value == "" { "–" } else { value }
#set document(title: "Costos por área resumen")
#set page(paper: "a4", flipped: true, numbering: "1", margin: (x: 1cm, y: 1.2cm))
#set text(size: 9pt)
#align(center)[#text(size: 14pt, weight: "bold")[Costos por área · Resumen · CTCOST42]]
#align(center)[Fechas: #date-start–#date-end · Centros: #center-start–#center-end · Áreas: #area-start–#area-end]
#align(center)[Cambiar signo: #change-sign · Salto de página: #page-break · Espaciado: #spacing]
#v(8pt)
#if area-rows.len() == 0 {
  align(center)[No hay movimientos para los filtros seleccionados.]
} else {
  for (index, center) in center-codes.enumerate() {
    if index > 0 {
      if page-break == "S" { pagebreak() } else { v(6pt) }
    }
    let center-rows = area-rows.filter(row => row.at(1) == center)
    let center-name = center-rows.first().at(2)
    let center-total = entries.filter(row => row.at(0) == "center_total" and row.at(1) == center).first()
    align(left)[*Centro de costo #center · #center-name*]
    table(
      columns: (0.6fr, 1.2fr, 0.9fr, 0.9fr),
      align: (left, left, right, right),
      stroke: none,
      inset: (x: 3pt, y: 2pt + int(spacing) * 1pt),
      table.header(repeat: true, [*Área*], [*Descripción*], [*US neto*], [*MN neto*]),
      ..center-rows.map(row => (row.at(3), row.at(4), row.at(5), row.at(6))).flatten(),
      table.hline(stroke: 0.6pt),
      ([*Total centro*], [], [*#center-total.at(5)*], [*#center-total.at(6)*]),
    )
  }
  let grand-total = entries.filter(row => row.at(0) == "grand_total").first()
  v(8pt)
  align(right)[*Total general · US: #grand-total.at(5) · MN: #grand-total.at(6)*]
}
#v(6pt)
#text(size: 7pt)[Trabajo parcial: se presenta neto como debe menos haber, con cambio de signo opcional. Las fórmulas y la presentación no se han comparado con una salida de CONCAR.]
