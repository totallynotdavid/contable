#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/ctanre03.csv") }
#let rows = csv(source)
#if rows.len() < 3 { panic("CTANRE03 CSV needs a header, criteria, and grand total") }
#let headings = rows.first()
#let expected = (
  "record_type", "parity", "annex_type", "annex_start", "annex_end",
  "date_start", "date_end", "account_start", "account_end", "glosa_mode",
  "reference_annex", "reference_annex_name", "account", "account_name",
  "date", "subjournal", "voucher", "sequence", "annex", "document_type",
  "document_number", "document_date", "cost_center", "glosa", "mn_debit",
  "mn_credit", "us_debit", "us_credit",
)
#if headings != expected { panic("CSV columns do not match the CTANRE03 contract") }
#let index(name) = {
  let positions = headings.enumerate().filter(((i, value)) => value == name)
  if positions.len() != 1 { panic("Expected one CSV column named " + name) }
  positions.first().first()
}
#let date-pattern = regex("^[0-9]{4}-(0[1-9]|1[0-2])-[0-3][0-9]$")
#let amount-pattern = regex("^[0-9]+[.][0-9]{2}$")
#let data-rows = rows.slice(1)
#let criteria-rows = data-rows.filter(row => row.at(index("record_type")) == "criteria")
#if criteria-rows.len() != 1 { panic("CTANRE03 needs one criteria row") }
#let criteria = criteria-rows.first()
#if criteria.len() != headings.len() or criteria.at(index("parity")) != "partial" {
  panic("CTANRE03 criteria row is malformed or missing its partial marker")
}
#if criteria.at(index("annex_type")).len() != 1 {
  panic("Invalid reference-annex type")
}
#if criteria.at(index("glosa_mode")) != "principal" and criteria.at(index("glosa_mode")) != "movimiento" {
  panic("Invalid CTANRE03 glosa mode")
}
#for field in ("date_start", "date_end") {
  if criteria.at(index(field)).match(date-pattern) == none {
    panic("Invalid CTANRE03 date in " + field)
  }
}
#if criteria.at(index("date_start")) > criteria.at(index("date_end")) {
  panic("CTANRE03 date range start is after end")
}
#let report-rows = data-rows.filter(row => row.at(index("record_type")) != "criteria")
#let detail-rows = report-rows.filter(row => row.at(index("record_type")) == "detail")
#let grand-rows = report-rows.filter(row => row.at(index("record_type")) == "grand_total")
#if grand-rows.len() != 1 or report-rows.last().at(index("record_type")) != "grand_total" {
  panic("CTANRE03 needs one final grand total")
}
#for row in report-rows {
  if row.len() != headings.len() or row.at(index("parity")) != "partial" {
    panic("CTANRE03 row is malformed or missing its partial marker")
  }
  if row.at(index("record_type")) not in ("detail", "subtotal", "grand_total") {
    panic("Invalid CTANRE03 record type " + row.at(index("record_type")))
  }
  for field in ("mn_debit", "mn_credit", "us_debit", "us_credit") {
    if row.at(index(field)).match(amount-pattern) == none {
      panic("Invalid amount in " + field)
    }
  }
  if row.at(index("record_type")) == "detail" {
    if row.at(index("reference_annex")) == "" or row.at(index("account")) == "" {
      panic("CTANRE03 detail is missing its reference annex or account")
    }
    if row.at(index("date")).match(date-pattern) == none or row.at(index("subjournal")) == "" or row.at(index("voucher")) == "" {
      panic("CTANRE03 detail is missing its date or voucher key")
    }
  }
}
#set document(title: "Estado de cuenta por anexo referencial, formato ancho · CTANRE03")
#set page(paper: "a3", flipped: true, numbering: "1", margin: (x: 0.7cm, y: 0.7cm))
#set text(size: 6.5pt)
#align(center)[#text(size: 13pt, weight: "bold")[Estado de cuenta por anexo referencial · Formato ancho · CTANRE03]]
#align(center)[Tipo #criteria.at(index("annex_type")) · Anexos #criteria.at(index("annex_start"))–#criteria.at(index("annex_end")) · Fechas #criteria.at(index("date_start"))–#criteria.at(index("date_end")) · Cuentas #criteria.at(index("account_start"))–#criteria.at(index("account_end"))]
#align(center)[Glosa: #criteria.at(index("glosa_mode"))]
#v(4pt)
#text(size: 6.5pt)[Trabajo parcial (§8.4.16). El formato muestra cargos y abonos en MN y US por movimiento; no calcula saldo neto. Se incluyen comprobantes finalizados con hash validado. El orden, los subtotales y la disposición exacta no se han comparado con una salida poblada de CONCAR.]
#v(5pt)
#if detail-rows.len() == 0 { align(center)[No hay movimientos para los filtros seleccionados.] }
#let cells(row) = {
  let kind = row.at(index("record_type"))
  if kind == "detail" {
    (
      row.at(index("reference_annex")) + " · " + row.at(index("reference_annex_name")),
      row.at(index("account")) + " · " + row.at(index("account_name")),
      row.at(index("date")),
      row.at(index("subjournal")),
      row.at(index("voucher")),
      row.at(index("annex")),
      row.at(index("document_type")) + " " + row.at(index("document_number")),
      row.at(index("document_date")),
      row.at(index("cost_center")),
      row.at(index("glosa")),
      row.at(index("mn_debit")),
      row.at(index("mn_credit")),
      row.at(index("us_debit")),
      row.at(index("us_credit")),
    )
  } else {
    (
      if kind == "grand_total" { "TOTAL GENERAL" } else { row.at(index("reference_annex")) + " · " + row.at(index("reference_annex_name")) },
      if kind == "subtotal" { "TOTAL CUENTA · " + row.at(index("account")) + " " + row.at(index("account_name")) } else { "" },
      "", "", "", "", "", "", "", "",
      row.at(index("mn_debit")),
      row.at(index("mn_credit")),
      row.at(index("us_debit")),
      row.at(index("us_credit")),
    )
  }
}
#table(
  columns: (1.05fr, 1.05fr, 0.7fr, 0.35fr, 0.6fr, 0.65fr, 0.8fr, 0.65fr, 0.55fr, 1.6fr, 0.7fr, 0.7fr, 0.7fr, 0.7fr),
  align: (left, left, left, center, left, left, left, left, left, left, right, right, right, right),
  stroke: none,
  inset: (x: 2pt, y: 1.5pt),
  table.header(repeat: true,
    [*Anexo ref.*], [*Cuenta*], [*Fec. com.*], [*SD*], [*Comprobante*], [*Anexo*], [*Documento*], [*Fec. doc.*], [*C. costo*], [*Glosa*],
    [*MN Debe*], [*MN Haber*], [*US Debe*], [*US Haber*],
  ),
  ..report-rows.map(row => cells(row)).flatten(),
)
