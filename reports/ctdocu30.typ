#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/ctdocu30.csv") }
#let rows = csv(source)
#if rows.len() < 2 { panic("CTDOCU30 needs a header and criteria row") }
#let headings = rows.first()
#let expected = (
  "record_type", "parity", "mode", "group_by", "glosa", "date_start", "date_end",
  "date", "criteria", "group_code", "group_name", "account", "account_name",
  "cost_center", "cost_center_name", "area", "area_name",
  "income_expense_type", "income_format", "income_format_name", "annex_type",
  "annex", "annex_name", "reference_annex_type", "reference_annex",
  "reference_annex_name", "subjournal", "voucher", "voucher_status",
  "principal_glosa", "movement_glosa", "document_type", "document_number",
  "document_date", "due_date", "signed_mn", "signed_us",
  "exchange_rate", "source_row",
)
#if headings != expected { panic("CSV columns do not match CTDOCU30 workpaper") }
#let index(name) = {
  let positions = headings.enumerate().filter(((i, value)) => value == name)
  if positions.len() != 1 { panic("Expected one CSV column named " + name) }
  positions.first().first()
}
#let date-pattern = regex("^[0-9]{4}-[0-9]{2}-[0-9]{2}$")
#let money-pattern = regex("^-?[0-9]+[.][0-9]{2}$")
#let criteria = none
#let report-rows = ()
#for row in rows.slice(1) {
  if row.len() != headings.len() { panic("CTDOCU30 row has the wrong number of columns") }
  let kind = row.at(index("record_type"))
  if kind == "criteria" {
    if criteria != none or report-rows.len() != 0 { panic("CTDOCU30 criteria must be first and unique") }
    if (
      row.at(index("parity")) != "partial"
      or not (row.at(index("mode")) == "datos" or row.at(index("mode")) == "resumen")
      or not (row.at(index("group_by")) == "anexo" or row.at(index("group_by")) == "centro-costo" or row.at(index("group_by")) == "tipo-ingreso")
      or row.at(index("date_start")).match(date-pattern) == none
      or row.at(index("date_end")).match(date-pattern) == none
      or row.at(index("date_start")) > row.at(index("date_end"))
      or row.at(index("criteria")) == ""
    ) { panic("Invalid CTDOCU30 criteria") }
    criteria = row
  } else {
    if criteria == none { panic("CTDOCU30 criteria must precede report rows") }
    for field in ("parity", "mode", "group_by", "glosa", "date_start", "date_end", "criteria") {
      if row.at(index(field)) != criteria.at(index(field)) {
        panic("CTDOCU30 row does not match criteria in " + field)
      }
    }
    if kind == "movement" {
      if (
        criteria.at(index("mode")) != "datos"
        or row.at(index("date")).match(date-pattern) == none
        or row.at(index("account")) == ""
        or row.at(index("voucher")) == ""
      ) { panic("Invalid CTDOCU30 movement") }
    } else if kind == "group" {
      if criteria.at(index("mode")) != "datos" or row.at(index("group_code")) == "" {
        panic("Invalid CTDOCU30 group")
      }
    } else if kind == "account" {
      if (
        criteria.at(index("mode")) != "datos"
        or row.at(index("group_code")) == ""
        or row.at(index("account")) == ""
      ) { panic("Invalid CTDOCU30 account") }
    } else if kind == "summary" {
      if criteria.at(index("mode")) != "resumen" { panic("Summary row in datos mode") }
    } else if kind == "account_total" or kind == "group_total" or kind == "grand_total" {
      if (
        kind != "grand_total" and criteria.at(index("mode")) != "datos"
        or kind == "account_total" and row.at(index("account")) == ""
        or kind == "group_total" and row.at(index("group_code")) == ""
      ) { panic("Invalid CTDOCU30 total") }
    } else {
      panic("Invalid CTDOCU30 row type " + kind)
    }
    if (
      kind == "summary" or kind == "account_total" or kind == "group_total"
      or kind == "grand_total" or kind == "movement"
    ) {
      for field in ("signed_mn", "signed_us") {
        if row.at(index(field)).match(money-pattern) == none {
          panic("Invalid CTDOCU30 amount in " + field)
        }
      }
    }
    report-rows.push(row)
  }
}
#if criteria == none { panic("Missing CTDOCU30 criteria") }
#let company = sys.inputs.at("company", default: "")
#let start = criteria.at(index("date_start"))
#let end = criteria.at(index("date_end"))
#let group = criteria.at(index("group_by"))
#let glosa-mode = criteria.at(index("glosa"))
#let body = ()
#for row in report-rows {
  let kind = row.at(index("record_type"))
  if kind == "group" {
    body.push(table.cell(colspan: 11, fill: luma(225))[
      *Grupo #row.at(index("group_code"))* #if row.at(index("group_name")) != "" [· #row.at(index("group_name"))]
    ])
  } else if kind == "account" {
    body.push(table.cell(colspan: 11, fill: luma(242))[
      *Cuenta #row.at(index("account"))* #if row.at(index("account_name")) != "" [· #row.at(index("account_name"))]
    ])
  } else if kind == "account_total" or kind == "group_total" or kind == "grand_total" {
    let label = if kind == "account_total" {
      "Total cuenta " + row.at(index("account")) + " " + row.at(index("account_name"))
    } else if kind == "group_total" {
      "Total grupo " + row.at(index("group_code")) + " " + row.at(index("group_name"))
    } else { "TOTAL GENERAL" }
    body += (
      table.cell(colspan: 9, align: right, fill: luma(248))[*#label*],
      table.cell(align: right, fill: luma(248))[#row.at(index("signed_mn"))],
      table.cell(align: right, fill: luma(248))[#row.at(index("signed_us"))],
    )
  } else if kind == "summary" {
    body += (
      [Resumen],
      row.at(index("group_code")),
      row.at(index("group_name")),
      "", "", "", "", "", "",
      row.at(index("signed_mn")),
      row.at(index("signed_us")),
    )
  } else {
    let principal = row.at(index("principal_glosa"))
    let movement = row.at(index("movement_glosa"))
    let glosa = if glosa-mode == "movimientos" { movement }
      else if glosa-mode == "ambas" { principal + " / " + movement }
      else { principal }
    body += (
      [Movimiento],
      row.at(index("group_code")),
      row.at(index("group_name")),
      row.at(index("date")),
      row.at(index("account")) + " " + row.at(index("account_name")),
      row.at(index("cost_center")) + " " + row.at(index("cost_center_name")),
      row.at(index("area")) + " " + row.at(index("area_name")),
      row.at(index("subjournal")) + "/" + row.at(index("voucher")),
      glosa,
      row.at(index("signed_mn")),
      row.at(index("signed_us")),
    )
  }
}
#set document(title: "CTDOCU30 Análisis de Cuenta")
#set page(numbering: "1", flipped: true, margin: (x: 0.8cm, y: 1.2cm))
#set text(size: 7pt)
#if company != "" { align(center)[#text(size: 11pt, weight: "bold")[#company]] }
#align(center)[#text(size: 15pt, weight: "bold")[Análisis de Cuenta · CTDOCU30]]
#align(center)[Periodo: #start a #end · Agrupado por: #group · Modo: #criteria.at(index("mode"))]
#align(center)[Filtros: #criteria.at(index("criteria"))]
#v(5pt)
#text(fill: red)[Paridad parcial: se conservan filas pendientes y finalizadas y se reproduce la jerarquía por grupo y cuenta. La equivalencia del formato impreso, la intercalación SQL y la comparación con datos SQL poblados siguen pendientes.]
#v(7pt)
#if report-rows.len() == 0 {
  align(center)[No hay registros para la selección indicada.]
} else {
  table(
    columns: (0.55fr, 1.2fr, 1.3fr, 0.8fr, 1.25fr, 0.9fr, 0.75fr, 1fr, 2.2fr, 0.8fr, 0.8fr),
    align: (left, left, left, center, left, left, left, left, left, right, right),
    stroke: none,
    inset: (x: 2pt, y: 2.5pt),
    table.header(repeat: true,
      [*Tipo*], [*Grupo*], [*Descripción*], [*Fecha*], [*Cuenta*], [*Centro*], [*Área*], [*Comprobante*], [*Glosa*], [*MN firmado*], [*US firmado*],
    ),
    ..body,
  )
}
