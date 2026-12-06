#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/workpaper.csv") }
#let date-start = sys.inputs.at("date-start", default: none)
#let date-end = sys.inputs.at("date-end", default: none)
#let center-start = sys.inputs.at("center-start", default: none)
#let center-end = sys.inputs.at("center-end", default: none)
#let account-start = sys.inputs.at("account-start", default: none)
#let account-end = sys.inputs.at("account-end", default: none)
#let change-sign = sys.inputs.at("change-sign", default: none)
#let glosa = sys.inputs.at("glosa", default: none)
#if date-start == none or date-end == none { panic("Select an inclusive date range") }
#if center-start == none or center-end == none { panic("Select a cost-center range") }
#if account-start == none or account-end == none { panic("Select an account range") }
#if change-sign != "S" and change-sign != "N" { panic("Change sign must be S or N") }
#if glosa != "principal" and glosa != "movimientos" and glosa != "ambas" { panic("Invalid glosa selection") }
#let selection = (date-start, date-end, center-start, center-end, account-start, account-end, change-sign, glosa)
#let rows = csv(source)
#if rows.len() < 2 { panic("The CSV needs a header and criteria row") }
#let headings = rows.first()
#let expected = (
  "record_type", "cost_center", "cost_center_name", "account", "account_name", "date", "subjournal", "voucher",
  "document_type", "document_number", "document_date", "principal_glosa", "movement_glosa", "currency", "side",
  "amount", "us_debit", "us_credit", "mn_debit", "mn_credit", "scope", "filter_date_start", "filter_date_end",
  "filter_center_start", "filter_center_end", "filter_account_start", "filter_account_end", "filter_change_sign", "filter_glosa",
)
#if headings.len() != expected.len() or headings.zip(expected).any(((actual, expected)) => actual != expected) {
  panic("CSV columns do not match the CTCOST43 report")
}
#let criteria = rows.at(1)
#if criteria.len() != headings.len() or criteria.at(0) != "criteria" or criteria.at(20) != "partial" {
  panic("The CTCOST43 criteria row is missing")
}
#if criteria.slice(21) != selection { panic("CSV contains a different CTCOST43 selection") }
#let amount-pattern = regex("^-?[0-9]+[.][0-9]{2}$")
#let entries = rows.slice(2).map(row => {
  if row.len() != headings.len() { panic("CSV row has the wrong number of columns") }
  if row.at(0) != "detail" and row.at(0) != "account_total" and row.at(0) != "center_total" and row.at(0) != "grand_total" {
    panic("Invalid CTCOST43 record type")
  }
  if row.at(20) != "partial" { panic("CTCOST43 scope must be partial") }
  for amount in row.slice(16, 20) {
    if amount.match(amount-pattern) == none { panic("Invalid CTCOST43 amount " + amount) }
  }
  if row.at(0) == "detail" and (row.at(1) == "" or row.at(2) == "" or row.at(3) == "" or row.at(4) == "") {
    panic("Detail rows need center and account codes and names")
  }
  row
})
#let details = entries.filter(row => row.at(0) == "detail")
#let display(value) = if value == "" { "–" } else { value }
#let record-name(row) = if row.at(0) == "detail" { "Detalle" } else if row.at(0) == "account_total" { "Total cuenta" } else if row.at(0) == "center_total" { "Total centro" } else { "Total general" }
#let document(row) = (row.at(8) + " " + row.at(9)).trim()
#set document(title: "Costos por cuenta analítico")
#set page(paper: "a2", flipped: true, numbering: "1", margin: (x: 0.7cm, y: 0.8cm))
#set text(size: 7pt)
#align(center)[#text(size: 14pt, weight: "bold")[Costos por cuenta · Analítico · CTCOST43]]
#align(center)[Fechas: #date-start–#date-end · Centros: #center-start–#center-end · Cuentas: #account-start–#account-end]
#align(center)[Cambiar signo: #change-sign · Glosa: #glosa]
#v(6pt)
#if details.len() == 0 {
  align(center)[No hay movimientos para los filtros seleccionados.]
} else {
  table(
    columns: (0.6fr, 0.5fr, 0.9fr, 0.6fr, 1fr, 0.6fr, 0.8fr, 1fr, 0.6fr, 1.4fr, 1.4fr, 0.4fr, 0.6fr, 0.6fr, 0.6fr, 0.6fr),
    align: (left, left, left, left, left, left, left, left, left, left, left, left, right, right, right, right),
    stroke: none,
    inset: (x: 2pt, y: 2pt),
    table.header(repeat: true,
      [*Tipo*], [*Centro*], [*Nombre centro*], [*Cuenta*], [*Nombre cuenta*], [*Fecha*], [*Comprobante*], [*Documento*],
      [*Fec. doc.*], [*Glosa principal*], [*Glosa movimiento*], [*Mon.*], [*US Debe*], [*US Haber*], [*MN Debe*], [*MN Haber*],
    ),
    ..entries.map(row => (
      record-name(row), display(row.at(1)), display(row.at(2)), display(row.at(3)), display(row.at(4)), display(row.at(5)),
      (row.at(6) + "-" + row.at(7)).trim(), document(row), display(row.at(10)), display(row.at(11)), display(row.at(12)),
      display(row.at(13)), display(row.at(16)), display(row.at(17)), display(row.at(18)), display(row.at(19)),
    )).flatten(),
  )
}
#v(6pt)
#text(size: 7pt)[Trabajo parcial: los importes conservan debe y haber por moneda; los signos, subtotales y la presentación no se han comparado con una salida de CONCAR. La salida tabular es CSV y el informe se compone con Typst.]
