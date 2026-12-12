#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/ctregc10.csv") }
#let rows = csv(source)
#if rows.len() < 3 { panic("CTREGC10 CSV needs a header, criteria, and grand total") }
#let headings = rows.first()
#let expected = (
  "record_type", "parity", "language", "project_start", "project_end",
  "cost_center_start", "cost_center_end", "month_start", "month_end",
  "purchase_filter", "project", "project_name", "cost_center",
  "cost_center_name", "annex_type", "annex", "annex_name", "account",
  "account_name", "date", "month", "subjournal", "voucher", "sequence",
  "document_type", "document_number", "document_date", "due_date", "glosa",
  "currency", "side", "amount", "mn_debit", "mn_credit", "us_debit",
  "us_credit", "project_type",
)
#if headings != expected { panic("CSV columns do not match the CTREGC10 contract") }
#let index(name) = {
  let positions = headings.enumerate().filter(((i, value)) => value == name)
  if positions.len() != 1 { panic("Expected one CSV column named " + name) }
  positions.first().first()
}
#let amount-pattern = regex("^[0-9]+[.][0-9]{2}$")
#let month-pattern = regex("^[0-9]{4}-(0[1-9]|1[0-2])$")
#let date-pattern = regex("^[0-9]{4}-(0[1-9]|1[0-2])-[0-3][0-9]$")
#let data-rows = rows.slice(1)
#let criteria-rows = data-rows.filter(row => row.at(index("record_type")) == "criteria")
#if criteria-rows.len() != 1 { panic("CTREGC10 needs one criteria row") }
#let criteria = criteria-rows.first()
#if criteria.len() != headings.len() or criteria.at(index("parity")) != "partial" {
  panic("CTREGC10 criteria row is malformed or missing its partial marker")
}
#if criteria.at(index("language")) != "ES" and criteria.at(index("language")) != "EN" {
  panic("CTREGC10 language must be ES or EN")
}
#for field in ("month_start", "month_end") {
  if criteria.at(index(field)).match(month-pattern) == none { panic("Invalid month in " + field) }
}
#if criteria.at(index("month_start")) > criteria.at(index("month_end")) {
  panic("CTREGC10 month range start is after end")
}
#let report-rows = data-rows.filter(row => row.at(index("record_type")) != "criteria")
#let detail-rows = report-rows.filter(row => row.at(index("record_type")) == "detail")
#let grand-rows = report-rows.filter(row => row.at(index("record_type")) == "grand_total")
#if grand-rows.len() != 1 or report-rows.last().at(index("record_type")) != "grand_total" {
  panic("CTREGC10 needs one final grand total")
}
#for row in report-rows {
  if row.len() != headings.len() or row.at(index("parity")) != "partial" {
    panic("CTREGC10 row is malformed or missing its partial marker")
  }
  if row.at(index("record_type")) not in ("detail", "group_total", "grand_total") {
    panic("Invalid CTREGC10 record type " + row.at(index("record_type")))
  }
  if row.at(index("record_type")) == "detail" {
    if row.at(index("date")).match(date-pattern) == none or row.at(index("project")) == "" or row.at(index("account")) == "" {
      panic("CTREGC10 detail is missing its date, project, or account")
    }
    if row.at(index("currency")) != "MN" and row.at(index("currency")) != "US" {
      panic("Invalid CTREGC10 currency")
    }
    if row.at(index("side")) != "D" and row.at(index("side")) != "H" {
      panic("Invalid CTREGC10 side")
    }
    if row.at(index("amount")).match(amount-pattern) == none {
      panic("Invalid CTREGC10 amount")
    }
  } else {
    for field in ("mn_debit", "mn_credit", "us_debit", "us_credit") {
      if row.at(index(field)) == "" or row.at(index(field)).match(amount-pattern) == none {
        panic("Invalid total in " + field)
      }
    }
  }
}
#let english = criteria.at(index("language")) == "EN"
#set document(title: if english { "Purchases by project and cost center · CTREGC10" } else { "Compras por proyecto y centro de costo · CTREGC10" })
#set page(paper: "a3", flipped: true, numbering: "1", margin: (x: 0.7cm, y: 0.7cm))
#set text(size: 6.5pt)
#align(center)[#text(size: 13pt, weight: "bold")[#if english { "Purchases by project and cost center · CTREGC10" } else { "Compras por proyecto y centro de costo · CTREGC10" }]]
#align(center)[#if english { "Projects" } else { "Proyectos" } #criteria.at(index("project_start"))–#criteria.at(index("project_end")) · #if english { "Cost centers" } else { "Centros de costo" } #criteria.at(index("cost_center_start"))–#criteria.at(index("cost_center_end")) · #criteria.at(index("month_start"))–#criteria.at(index("month_end"))]
#v(4pt)
#text(size: 6.5pt)[#if english { "Partial workpaper. It includes finalized, hash-verified journal entries matching the project, cost-center, and month filters. The recovered Table 93 TANEP purchase-selection rule, legacy grouping formulas, and printed layout have not been recovered or compared with populated output." } else { "Trabajo parcial. Incluye comprobantes finalizados y verificados por hash que coinciden con los filtros de proyecto, centro de costo y mes. No se ha recuperado la regla de selección de compras de Tabla 93 TANEP, ni se han comparado las fórmulas de agrupación y el formato impreso con una salida poblada." }]
#v(5pt)
#if detail-rows.len() == 0 { align(center)[#if english { "No movements match the selected filters." } else { "No hay movimientos para los filtros seleccionados." }] }
#let cells(row) = {
  let kind = row.at(index("record_type"))
  if kind == "detail" {
    (
      row.at(index("project_type")) + ": " + row.at(index("project")) + " · " + row.at(index("project_name")),
      row.at(index("cost_center")) + " · " + row.at(index("cost_center_name")),
      row.at(index("annex_type")) + "/" + row.at(index("annex")) + " · " + row.at(index("annex_name")),
      row.at(index("account")) + " · " + row.at(index("account_name")),
      row.at(index("date")),
      row.at(index("subjournal")) + "-" + row.at(index("voucher")),
      row.at(index("document_type")) + " " + row.at(index("document_number")),
      row.at(index("glosa")), row.at(index("currency")), row.at(index("side")),
      row.at(index("amount")), row.at(index("mn_debit")), row.at(index("mn_credit")),
      row.at(index("us_debit")), row.at(index("us_credit")),
    )
  } else {
    let grand-total = kind == "grand_total"
    (
      if grand-total { "TOTAL GENERAL" } else { row.at(index("project_type")) + ": " + row.at(index("project")) + " · " + row.at(index("project_name")) },
      if grand-total { "" } else { row.at(index("cost_center")) + " · " + row.at(index("cost_center_name")) },
      if grand-total { "" } else { row.at(index("annex_type")) + "/" + row.at(index("annex")) + " · " + row.at(index("annex_name")) },
      if grand-total { "" } else { row.at(index("account")) + " · " + row.at(index("account_name")) },
      "", "", "", if grand-total { "" } else { "TOTAL" }, "", "", "",
      row.at(index("mn_debit")), row.at(index("mn_credit")),
      row.at(index("us_debit")), row.at(index("us_credit")),
    )
  }
}
#table(
  columns: (1.1fr, 1fr, 0.8fr, 1fr, 0.65fr, 0.7fr, 0.85fr, 1.4fr, 0.35fr, 0.3fr, 0.65fr, 0.65fr, 0.65fr, 0.65fr, 0.65fr),
  align: (left, left, left, left, left, left, left, left, center, center, right, right, right, right, right),
  stroke: none,
  inset: (x: 2pt, y: 1.5pt),
  table.header(repeat: true,
    [*#if english { "Project" } else { "Proyecto" }*],
    [*#if english { "Cost center" } else { "Centro de costo" }*],
    [*#if english { "Annex" } else { "Anexo" }*],
    [*#if english { "Account" } else { "Cuenta" }*],
    [*#if english { "Date" } else { "Fecha" }*],
    [*#if english { "Voucher" } else { "Comprobante" }*],
    [*#if english { "Document" } else { "Documento" }*],
    [*#if english { "Description" } else { "Glosa" }*],
    [*#if english { "Currency" } else { "Mon." }*], [*D/H*],
    [*#if english { "Amount" } else { "Importe" }*],
    [*MN D*], [*MN C*], [*US D*], [*US C*],
  ),
  ..report-rows.map(row => cells(row)).flatten(),
)
