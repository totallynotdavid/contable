#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/workpaper.csv") }
#let date-start = sys.inputs.at("date-start", default: none)
#let date-end = sys.inputs.at("date-end", default: none)
#let center-start = sys.inputs.at("center-start", default: none)
#let center-end = sys.inputs.at("center-end", default: none)
#let area-start = sys.inputs.at("area-start", default: none)
#let area-end = sys.inputs.at("area-end", default: none)
#let change-sign = sys.inputs.at("change-sign", default: none)
#let glosa = sys.inputs.at("glosa", default: none)
#if date-start == none or date-end == none { panic("Select an inclusive date range") }
#if center-start == none or center-end == none { panic("Select a cost-center range") }
#if area-start == none or area-end == none { panic("Select an area range") }
#if change-sign != "S" and change-sign != "N" { panic("Change sign must be S or N") }
#if glosa != "principal" and glosa != "movimientos" and glosa != "ambas" { panic("Invalid glosa selection") }
#let rows = csv(source)
#if rows.len() < 2 { panic("The CSV needs a header and selection row") }
#let headings = rows.first()
#let expected = ("record_type", "area", "area_name", "cost_center", "cost_center_name", "date", "subjournal", "voucher", "account", "account_name", "document_type", "document_number", "document_date", "principal_glosa", "movement_glosa", "currency", "side", "amount", "us_debit", "us_credit", "mn_debit", "mn_credit", "scope", "filter_date_start", "filter_date_end", "filter_center_start", "filter_center_end", "filter_area_start", "filter_area_end", "filter_change_sign", "filter_glosa")
#if headings.len() != expected.len() or headings.zip(expected).any(((actual, expected)) => actual != expected) {
  panic("CSV columns do not match the CTCOST41 report")
}
#let criteria = rows.at(1)
#if criteria.len() != headings.len() or criteria.at(0) != "criteria" or criteria.at(22) != "partial" {
  panic("The CTCOST41 criteria row is missing")
}
#if criteria.at(23) != date-start or criteria.at(24) != date-end or criteria.at(25) != center-start or criteria.at(26) != center-end or criteria.at(27) != area-start or criteria.at(28) != area-end or criteria.at(29) != change-sign or criteria.at(30) != glosa {
  panic("CSV contains a different CTCOST41 selection")
}
#let amount-pattern = regex("^-?[0-9]+[.][0-9]{2}$")
#let entries = rows.slice(2).map(row => {
  if row.len() != headings.len() { panic("CSV row has the wrong number of columns") }
  if row.at(0) != "detail" and row.at(0) != "center_total" and row.at(0) != "area_total" and row.at(0) != "grand_total" {
    panic("Invalid CTCOST41 record type")
  }
  for amount in row.slice(18, 22) {
    if amount.match(amount-pattern) == none { panic("Invalid report amount " + amount) }
  }
  row
})
#let detail-rows = entries.filter(row => row.at(0) == "detail")
#let display(value) = if value == "" { "–" } else { value }
#let voucher(row) = (row.at(6) + "-" + row.at(7)).trim()
#let document(row) = (row.at(10) + " " + row.at(11)).trim()
#let record-name(row) = if row.at(0) == "detail" { "Detalle" } else if row.at(0) == "center_total" { "Total centro" } else if row.at(0) == "area_total" { "Total área" } else { "Total general" }
#set document(title: "Costos por área analítico")
#set page(paper: "a2", flipped: true, numbering: "1", margin: (x: 0.7cm, y: 0.8cm))
#set text(size: 6pt)
#align(center)[#text(size: 14pt, weight: "bold")[Costos por área · Analítico · CTCOST41]]
#align(center)[Fechas: #date-start–#date-end · Centros: #center-start–#center-end · Áreas: #area-start–#area-end]
#align(center)[Cambiar signo: #change-sign · Glosa: #glosa]
#v(5pt)
#if detail-rows.len() == 0 {
  align(center)[No hay movimientos para los filtros seleccionados.]
} else {
  table(
    columns: (0.7fr, 0.45fr, 0.85fr, 0.45fr, 0.85fr, 0.55fr, 0.7fr, 0.65fr, 0.8fr, 1.1fr, 0.6fr, 1.5fr, 1.5fr, 0.65fr, 0.65fr, 0.65fr, 0.65fr),
    align: (left, left, left, left, left, left, left, left, left, left, left, left, left, right, right, right, right),
    stroke: none,
    inset: (x: 2pt, y: 2pt),
    table.header(repeat: true,
      [*Registro*], [*Área*], [*Nombre área*], [*Centro*], [*Centro de costo*], [*Fecha*], [*Comprobante*],
      [*Cuenta*], [*Nombre cuenta*], [*Documento*], [*Fec. doc.*], [*Glosa principal*], [*Glosa movimiento*],
      [*US Debe*], [*US Haber*], [*MN Debe*], [*MN Haber*],
    ),
    ..entries.map(row => (
      record-name(row), display(row.at(1)), display(row.at(2)), display(row.at(3)), display(row.at(4)),
      display(row.at(5)), voucher(row), display(row.at(8)), display(row.at(9)), document(row),
      display(row.at(12)), display(row.at(13)), display(row.at(14)), display(row.at(18)),
      display(row.at(19)), display(row.at(20)), display(row.at(21)),
    )).flatten(),
  )
}
#v(5pt)
#text(size: 7pt)[Trabajo parcial: los importes conservan debe y haber por moneda; los signos y la presentación legacy no se han comparado con un resultado de CONCAR.]
