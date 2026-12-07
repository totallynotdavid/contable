#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/ctpres15.csv") }
#let rows = csv(source)
#if rows.len() < 2 { panic("CTPRES15 CSV needs a header and criteria row") }
#let headings = rows.first()
#let expected = (
  "record_type", "parity", "currency", "budget_currency", "month", "rate_date",
  "statement", "format_style", "format_table", "format_code", "format_name",
  "account", "account_name", "budget", "execution", "variance",
  "execution_percent_budget", "detail_accounts",
)
#if headings.len() != expected.len() or headings.zip(expected).any(((actual, wanted)) => actual != wanted) {
  panic("CSV columns do not match the CTPRES15 workpaper")
}
#let data-rows = rows.slice(1)
#let criteria-rows = data-rows.filter(row => row.at(0) == "criteria")
#if criteria-rows.len() != 1 { panic("CTPRES15 needs one criteria row") }
#let criteria = criteria-rows.first()
#if criteria.len() != headings.len() or criteria.at(1) != "partial" {
  panic("CTPRES15 criteria row is malformed or missing its partial marker")
}
#if criteria.at(2) not in ("MN", "US") or criteria.at(3) not in ("MN", "US") {
  panic("CTPRES15 currency is invalid")
}
#if criteria.at(6) not in ("funcion", "naturaleza") or criteria.at(7) not in ("standard", "alternate") or criteria.at(17) not in ("S", "N") {
  panic("CTPRES15 statement, format, or detail selection is invalid")
}
#let amount-pattern = regex("^-?[0-9]+[.][0-9]{2}$")
#let report-rows = data-rows.filter(row => row.at(0) != "criteria")
#let valid-types = ("account_detail", "format_total", "grand_total")
#for row in report-rows {
  if row.len() != headings.len() or row.at(1) != "partial" or row.at(0) not in valid-types {
    panic("CTPRES15 row is malformed or missing its partial marker")
  }
  for index in (13, 14, 15) {
    if row.at(index).match(amount-pattern) == none {
      panic("Invalid CTPRES15 amount " + row.at(index))
    }
  }
  if row.at(16) != "" and row.at(16).match(amount-pattern) == none {
    panic("Invalid CTPRES15 percentage " + row.at(16))
  }
}
#let label(row) = {
  if row.at(0) == "account_detail" { "Cuenta" }
  else if row.at(0) == "format_total" { "Total formato" }
  else { "Total general" }
}
#set document(title: "Ejecución presupuestal por función o naturaleza · CTPRES15")
#set page(paper: "a3", flipped: true, numbering: "1", margin: (x: 0.8cm, y: 0.8cm))
#set text(size: 8pt)
#align(center)[#text(size: 15pt, weight: "bold")[Ejecución Presupuestal por Función o Naturaleza · CTPRES15]]
#align(center)[Mes: #criteria.at(4) · Moneda: #criteria.at(2) · #criteria.at(6) · Formato: #criteria.at(7)]
#align(center)[Tabla #criteria.at(8) · Día T. Cambio: #criteria.at(5) · Detallar cuentas: #criteria.at(17)]
#v(5pt)
#block(fill: rgb("#fff1c2"), inset: 6pt)[
  *Reporte parcial.* Compara presupuesto y ejecución del mes usando los formatos seleccionados y cuentas 7 como acreedoras. La inclusión de comprobantes consolidados, el signo por cuenta, el cálculo de variación, la acumulación anual y la presentación legacy requieren comparación.
]
#v(5pt)
#if report-rows.len() == 0 {
  align(center)[No hay movimientos para los filtros indicados.]
} else {
  table(
    columns: (0.9fr, 0.7fr, 2fr, 0.9fr, 1fr, 1fr, 1fr, 0.9fr),
    align: (left, left, left, left, right, right, right, right),
    stroke: none,
    table.header(repeat: true,
      [*Tipo*], [*Rubro*], [*Descripción*], [*Cuenta*],
      [*Ppto.*], [*Ejec.*], [*Variación*], [*% ppto.*],
    ),
    ..report-rows.map(row => (
      label(row), row.at(9), row.at(10), row.at(11),
      row.at(13), row.at(14), row.at(15), row.at(16),
    )).flatten(),
  )
}
