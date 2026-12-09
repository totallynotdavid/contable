#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/ctarea03.csv") }
#let rows = csv(source)
#if rows.len() < 2 { panic("The CSV needs a header and criteria row") }
#let headings = rows.first()
#let expected = ("record_type", "year", "month", "currency", "area", "area_name", "account", "account_name", "debit_total", "credit_total", "scope")
#if headings.len() != expected.len() or headings.zip(expected).any(((actual, expected)) => actual != expected) {
  panic("CSV columns do not match CTAREA03")
}
#let criteria = rows.at(1)
#if criteria.len() != headings.len() or criteria.at(0) != "criteria" or criteria.at(10) != "partial" {
  panic("The CTAREA03 criteria row is missing")
}
#let year = criteria.at(1)
#let month = criteria.at(2)
#let currency = criteria.at(3)
#if year.match(regex("^[0-9]{4}$")) == none or year == "0000" { panic("Invalid CTAREA03 year") }
#if month.match(regex("^(0[1-9]|1[0-2])$")) == none { panic("Invalid CTAREA03 month") }
#if currency != "MN" and currency != "US" { panic("Currency must be MN or US") }
#let amount-pattern = regex("^[0-9]+[.][0-9]{2}$")
#let entries = rows.slice(2).map(row => {
  if row.len() != headings.len() { panic("CSV row has the wrong number of columns") }
  if row.at(0) != "account_total" and row.at(0) != "group_total" and row.at(0) != "area_total" and row.at(0) != "grand_total" {
    panic("Invalid CTAREA03 record type")
  }
  if row.at(1) != year or row.at(2) != month or row.at(3) != currency or row.at(10) != "partial" {
    panic("CTAREA03 row does not match the criteria")
  }
  if row.at(8).match(amount-pattern) == none or row.at(9).match(amount-pattern) == none {
    panic("Invalid CTAREA03 amount")
  }
  if row.at(0) == "account_total" and (row.at(4) == "" or row.at(6) == "") {
    panic("Account totals need an area and account code")
  }
  if row.at(0) == "group_total" and (row.at(4) == "" or row.at(6) != "") {
    panic("Group totals need a group code and no account code")
  }
  row
})
#let account-rows = entries.filter(row => row.at(0) == "account_total")
#let group-rows = entries.filter(row => row.at(0) == "group_total")
#let area-rows = entries.filter(row => row.at(0) == "area_total")
#let grand-rows = entries.filter(row => row.at(0) == "grand_total")
#if grand-rows.len() != 1 { panic("The CTAREA03 report needs one grand total") }
#let grand-total = grand-rows.first()
#set document(title: "Movimiento anual y acumulado por áreas al mes · CTAREA03")
#set page(paper: "a4", flipped: true, numbering: "1", margin: (x: 1.2cm, y: 1.2cm))
#set text(size: 8pt)
#align(center)[#text(size: 14pt, weight: "bold")[Movimiento anual y acumulado por áreas al mes · CTAREA03]]
#align(center)[Acumulado hasta: #(year + "-" + month) · Moneda: #currency]
#v(8pt)
#if account-rows.len() == 0 {
  align(center)[No hay movimientos para los filtros seleccionados.]
} else {
  table(
    columns: (0.7fr, 1.8fr, 0.7fr, 2fr, 1fr, 1fr),
    align: (left, left, left, left, right, right),
    stroke: none,
    inset: (x: 3pt, y: 2pt),
    table.header(repeat: true, [*Área*], [*Nombre área*], [*Cuenta*], [*Nombre cuenta*], [*Debe*], [*Haber*]),
    ..account-rows.map(row => (row.at(4), row.at(5), row.at(6), row.at(7), row.at(8), row.at(9))).flatten(),
  )
}
#v(8pt)
#if group-rows.len() > 0 {
  table(
    columns: (1fr, 2fr, 1fr, 1fr),
    align: (left, left, right, right),
    stroke: none,
    inset: (x: 3pt, y: 2pt),
    table.header([*Total por grupo*], [*Nombre*], [*Debe*], [*Haber*]),
    ..group-rows.map(row => (row.at(4), row.at(5), row.at(8), row.at(9))).flatten(),
  )
}
#v(8pt)
#if area-rows.len() > 0 {
  table(
    columns: (1fr, 2fr, 1fr, 1fr),
    align: (left, left, right, right),
    stroke: none,
    inset: (x: 3pt, y: 2pt),
    table.header([*Total área*], [*Nombre*], [*Debe*], [*Haber*]),
    ..area-rows.map(row => (row.at(4), row.at(5), row.at(8), row.at(9))).flatten(),
  )
}
#v(5pt)
#table(
  columns: (1fr, 2fr, 1fr, 1fr),
  align: (left, left, right, right),
  stroke: none,
  inset: (x: 3pt, y: 2pt),
  [*Total general*], [], [*#grand-total.at(8)*], [*#grand-total.at(9)*],
)
#v(5pt)
#text(size: 7pt)[
  Trabajo parcial: acumula desde enero hasta el mes seleccionado, según el
  título recuperado del informe. Si existe requires_area, incluye cuentas con valor S. Si
  falta esa columna, conserva todas las cuentas por compatibilidad. Resume
  importes brutos por código de grupo Tabla 91 asignado al área; el catálogo
  opcional completa el nombre. No aplica una clasificación de la Tabla 71. La
  fórmula de signos, el filtro de estados y la presentación legacy no se han
  verificado.
]
