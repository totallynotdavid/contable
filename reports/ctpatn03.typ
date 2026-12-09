#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=CTPATN03.csv") }
#let rows = csv(source)
#if rows.len() < 2 { panic("The CSV needs a header and criteria row") }
#let headings = rows.first()
#let expected = (
  "record_type", "month", "currency", "format", "company",
  "company_extended", "use_extended_company", "rubric_code", "rubric_name",
  "annex_code", "annex_name", "account_code", "account_name", "debit_total",
  "credit_total", "amount_status", "period_basis", "scope", "source",
)
#if headings != expected { panic("CSV columns do not match CTPATN03") }
#let index(name) = {
  let positions = headings.enumerate().filter(((i, value)) => value == name)
  if positions.len() != 1 { panic("Expected one column named " + name) }
  positions.first().first()
}
#let criteria = rows.slice(1).filter(row => row.at(index("record_type")) == "criteria")
#if criteria.len() != 1 { panic("CTPATN03 requires one criteria row") }
#let criteria = criteria.first()
#if criteria.len() != headings.len() or criteria.at(index("scope")) != "partial" {
  panic("Invalid CTPATN03 criteria row")
}
#if criteria.at(index("month")).match(regex("^[0-9]{4}-(0[1-9]|1[0-2])$")) == none {
  panic("Invalid report month")
}
#if criteria.at(index("currency")) not in ("MN", "US") { panic("Invalid currency") }
#if criteria.at(index("format")) not in ("conasev", "3.19") { panic("Invalid report format") }
#if criteria.at(index("use_extended_company")) not in ("S", "N") {
  panic("Invalid company-name option")
}
#if criteria.at(index("period_basis")) != "calendar_year_to_date_assumption" {
  panic("Invalid period basis")
}
#let amount-pattern = regex("^[0-9]+[.][0-9]{2}$")
#let report-rows = rows.slice(2)
#for row in report-rows {
  if row.len() != headings.len() { panic("CSV row has the wrong number of columns") }
  if (
    row.at(index("record_type")) != "movement" or
    row.at(index("amount_status")) != "gross_debit_credit" or
    row.at(index("scope")) != "partial" or
    row.at(index("annex_code")) == "" or
    row.at(index("annex_name")) == ""
  ) {
    panic("CTPATN03 rows must be partial gross movements")
  }
  if (
    row.at(index("debit_total")).match(amount-pattern) == none or
    row.at(index("credit_total")).match(amount-pattern) == none
  ) {
    panic("Invalid gross debit or credit total")
  }
}
#let show-company = if criteria.at(index("use_extended_company")) == "S" {
  criteria.at(index("company_extended"))
} else {
  criteria.at(index("company"))
}
#let report-format = if criteria.at(index("format")) == "3.19" {
  "Formato 3.19"
} else {
  "Formato Estándar CONASEV"
}
#set document(title: "Estado de Cambios en el Patrimonio Neto · CTPATN03")
#set page(paper: "a4", flipped: true, numbering: "1", margin: (x: 1.2cm, y: 1.2cm))
#set text(size: 8pt)
#if show-company != "" { align(center)[#text(size: 11pt, weight: "bold")[#show-company]] }
#align(center)[#text(size: 14pt, weight: "bold")[ESTADO DE CAMBIOS EN EL PATRIMONIO NETO · CTPATN03]]
#align(center)[Mes de corte: #criteria.at(index("month")) · Moneda: #criteria.at(index("currency")) · #report-format]
#v(6pt)
#text(fill: red)[Paridad parcial. Esta hoja de trabajo muestra movimientos brutos Debe/Haber por anexo tipo N y cuenta configurada en CTPATN01; incluye combinaciones sin movimiento. El período enero al mes seleccionado asume año calendario. No calcula variaciones netas ni saldos iniciales/finales; las reglas de selección y presentación legacy no están verificadas.]
#v(6pt)
#if report-rows.len() == 0 {
  align(center)[No hay partidas patrimoniales configuradas.]
} else {
  table(
    columns: (0.8fr, 2.0fr, 0.8fr, 1.8fr, 0.8fr, 2.0fr, 1fr, 1fr),
    align: (left, left, left, left, left, left, right, right),
    stroke: none,
    inset: (x: 3pt, y: 2pt),
    table.header(repeat: true, [*Rubro*], [*Descripción*], [*Anexo*], [*Nombre anexo*], [*Cuenta*], [*Cuenta contable*], [*Debe*], [*Haber*]),
    ..report-rows.map(row => (
      if row.at(index("rubric_code")) == "" { "" } else { row.at(index("rubric_code")) },
      row.at(index("rubric_name")),
      row.at(index("annex_code")),
      row.at(index("annex_name")),
      row.at(index("account_code")),
      row.at(index("account_name")),
      row.at(index("debit_total")),
      row.at(index("credit_total")),
    )).flatten(),
  )
}
