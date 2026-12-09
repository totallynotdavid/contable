#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=CTFLUJ03.csv") }
#let rows = csv(source)
#if rows.len() < 2 { panic("The CSV needs a header and criteria row") }
#let headings = rows.first()
#let expected = (
  "record_type", "month", "currency", "format", "basis", "company",
  "company_extended", "use_extended_company", "show_codes", "activity_code",
  "activity_name", "rubric_code", "rubric_name", "sign", "debit_total",
  "credit_total", "amount_status", "scope", "source",
)
#if headings != expected { panic("CSV columns do not match CTFLUJ03") }
#let index(name) = {
  let positions = headings.enumerate().filter(((i, value)) => value == name)
  if positions.len() != 1 { panic("Expected one column named " + name) }
  positions.first().first()
}
#let criteria = rows.slice(1).filter(row => row.at(0) == "criteria")
#if criteria.len() != 1 { panic("CTFLUJ03 requires one criteria row") }
#let criteria = criteria.first()
#if criteria.len() != headings.len() or criteria.at(index("scope")) != "partial" {
  panic("Invalid CTFLUJ03 criteria row")
}
#if criteria.at(index("month")).match(regex("^[0-9]{4}-(0[1-9]|1[0-2])$")) == none {
  panic("Invalid report month")
}
#if criteria.at(index("currency")) not in ("MN", "US") { panic("Invalid currency") }
#if criteria.at(index("format")) not in ("conasev", "318") { panic("Invalid report format") }
#if criteria.at(index("basis")) not in ("acumulado", "mes") { panic("Invalid report basis") }
#if criteria.at(index("use_extended_company")) not in ("S", "N") { panic("Invalid company-name option") }
#if criteria.at(index("show_codes")) not in ("S", "N") { panic("Invalid rubric-code option") }
#let amount-pattern = regex("^[0-9]+[.][0-9]{2}$")
#let report-rows = rows.slice(2)
#for row in report-rows {
  if row.len() != headings.len() { panic("CSV row has the wrong number of columns") }
  if row.at(index("scope")) != "partial" { panic("CTFLUJ03 rows must be marked partial") }
  if row.at(index("record_type")) not in ("rubric", "group_total", "special", "activity_total") {
    panic("Invalid CTFLUJ03 record type")
  }
  let status = row.at(index("amount_status"))
  if status in ("gross_movement", "gross_total") {
    if row.at(index("debit_total")).match(amount-pattern) == none or
       row.at(index("credit_total")).match(amount-pattern) == none {
      panic("Invalid gross debit or credit total")
    }
  } else if status in ("title", "not_calculated") {
    if row.at(index("debit_total")) != "" or row.at(index("credit_total")) != "" {
      panic("Title and uncalculated rows must not carry amounts")
    }
  } else {
    panic("Invalid CTFLUJ03 amount status")
  }
}
#let show-codes = criteria.at(index("show_codes")) == "S"
#let company = if criteria.at(index("use_extended_company")) == "S" {
  criteria.at(index("company_extended"))
} else {
  criteria.at(index("company"))
}
#let labels(row) = {
  let kind = row.at(index("record_type"))
  let activity = row.at(index("activity_name"))
  let code = row.at(index("rubric_code"))
  let name = row.at(index("rubric_name"))
  let rubric = if show-codes and code != "" { code + " · " + name } else { name }
  if kind == "activity_total" {
    (activity, "", [*Total actividad*], "", row.at(index("debit_total")), row.at(index("credit_total")))
  } else if kind == "group_total" {
    (activity, if show-codes { code } else { "" }, [*#name*], "", row.at(index("debit_total")), row.at(index("credit_total")))
  } else if row.at(index("amount_status")) == "title" {
    (activity, if show-codes { code } else { "" }, [*#name*], "", "", "")
  } else if row.at(index("amount_status")) == "not_calculated" {
    (activity, if show-codes { code } else { "" }, name, row.at(index("sign")), "Pendiente", "Pendiente")
  } else {
    (activity, if show-codes { code } else { "" }, rubric, row.at(index("sign")), row.at(index("debit_total")), row.at(index("credit_total")))
  }
}
#set document(title: "Estado de Flujo de Efectivo · CTFLUJ03")
#set page(paper: "a4", flipped: true, numbering: "1", margin: (x: 1.2cm, y: 1.2cm))
#set text(size: 8pt)
#if company != "" { align(center)[#text(size: 11pt, weight: "bold")[#company]] }
#align(center)[#text(size: 14pt, weight: "bold")[ESTADO DE FLUJO DE EFECTIVO · CTFLUJ03]]
#align(center)[Mes: #criteria.at(index("month")) · Moneda: #criteria.at(index("currency")) · Formato: #criteria.at(index("format")) · Base: #criteria.at(index("basis"))]
#v(6pt)
#text(fill: red)[Paridad parcial. Se presentan movimientos brutos Debe/Haber por rubro y actividad. El rubro 2001 suma los importes brutos de P/V/F. El 2101B usa el subdiario 00 y la Tabla 10, formato 1101; el 2101G usa los movimientos del formato 1625 de la Tabla 11. El cálculo neto, el alias 2201G y los diseños específicos CONASEV/3.18 siguen sin verificar.]
#v(6pt)
#if report-rows.len() == 0 {
  align(center)[No hay rubros configurados para el reporte.]
} else {
  table(
    columns: (1fr, 0.75fr, 3fr, 0.45fr, 1fr, 1fr),
    align: (left, left, left, center, right, right),
    stroke: none,
    inset: (x: 3pt, y: 2pt),
    table.header(repeat: true, [*Actividad*], [*Rubro*], [*Descripción*], [*Signo*], [*Debe*], [*Haber*]),
    ..report-rows.map(row => labels(row)).flatten(),
  )
}
