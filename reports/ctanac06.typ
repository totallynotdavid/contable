#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/ctanac06.csv") }
#let rows = csv(source)
#if rows.len() < 3 { panic("CTANAC06 CSV needs a header, criteria, and grand total") }
#let headings = rows.first()
#let expected = (
  "record_type", "parity", "annex_type", "annex_start", "annex_end",
  "date_start", "date_end", "account_start", "account_end",
  "reference_annex", "reference_annex_name", "account", "account_name",
  "date", "subjournal", "voucher", "sequence", "document_type",
  "document_number", "document_date", "due_date", "glosa", "currency",
  "mn_debit", "mn_credit", "mn_balance", "us_debit", "us_credit",
  "us_balance", "glosa_mode",
)
#if headings != expected { panic("CSV columns do not match the CTANAC06 contract") }
#let index(name) = {
  let positions = headings.enumerate().filter(((i, value)) => value == name)
  if positions.len() != 1 { panic("Expected one CSV column named " + name) }
  positions.first().first()
}
#let data-rows = rows.slice(1)
#let criteria-rows = data-rows.filter(row => row.at(0) == "criteria")
#if criteria-rows.len() != 1 { panic("CTANAC06 needs one criteria row") }
#let criteria = criteria-rows.first()
#if criteria.len() != headings.len() or criteria.at(1) != "partial" {
  panic("CTANAC06 criteria row is malformed or missing its partial marker")
}
#let date-pattern = regex("^[0-9]{4}-(0[1-9]|1[0-2])-[0-3][0-9]$")
#let amount-pattern = regex("^-?[0-9]+[.][0-9]{2}$")
#if criteria.at(index("annex_type")).len() != 1 { panic("Invalid annex type") }
#if criteria.at(index("date_start")).match(date-pattern) == none or criteria.at(index("date_end")).match(date-pattern) == none or criteria.at(index("date_start")) > criteria.at(index("date_end")) {
  panic("Invalid CTANAC06 date range")
}
#if criteria.at(index("glosa_mode")) != "principal" and criteria.at(index("glosa_mode")) != "movimiento" {
  panic("Invalid CTANAC06 glosa mode")
}
#let report-rows = data-rows.filter(row => row.at(0) != "criteria")
#let detail-rows = report-rows.filter(row => row.at(0) == "detail")
#let subtotal-rows = report-rows.filter(row => row.at(0) == "subtotal")
#let grand-rows = report-rows.filter(row => row.at(0) == "grand_total")
#if grand-rows.len() != 1 or report-rows.last().at(0) != "grand_total" {
  panic("CTANAC06 needs one final grand total")
}
#for row in report-rows {
  if row.len() != headings.len() or row.at(1) != "partial" {
    panic("CTANAC06 row is malformed or missing its partial marker")
  }
  if row.at(0) not in ("detail", "subtotal", "grand_total") {
    panic("Invalid CTANAC06 record type " + row.at(0))
  }
  for column-name in ("mn_debit", "mn_credit", "mn_balance", "us_debit", "us_credit", "us_balance") {
    if row.at(index(column-name)).match(amount-pattern) == none {
      panic("Invalid amount in " + column-name)
    }
  }
  if row.at(0) == "detail" {
    if row.at(index("reference_annex")) == "" or row.at(index("reference_annex_name")) == "" or row.at(index("account")) == "" or row.at(index("account_name")) == "" {
      panic("CTANAC06 detail is missing its annex or account")
    }
    if row.at(index("date")).match(date-pattern) == none or row.at(index("subjournal")) == "" or row.at(index("voucher")) == "" {
      panic("CTANAC06 detail is missing a valid voucher key")
    }
    if row.at(index("currency")) != "MN" and row.at(index("currency")) != "US" {
      panic("Invalid CTANAC06 detail currency")
    }
  }
}
#set document(title: "Estado de cuenta por anexo referencial · CTANAC06")
#set page(paper: "a3", flipped: true, numbering: "1", margin: (x: 0.8cm, y: 0.8cm))
#set text(size: 7pt)
#align(center)[#text(size: 14pt, weight: "bold")[Estado de cuenta por anexo referencial · CTANAC06]]
#align(center)[Tipo de anexo #criteria.at(index("annex_type")) · Anexos #criteria.at(index("annex_start"))–#criteria.at(index("annex_end")) · Fechas #criteria.at(index("date_start"))–#criteria.at(index("date_end")) · Cuentas #criteria.at(index("account_start"))–#criteria.at(index("account_end"))]
#align(center)[Glosa: #criteria.at(index("glosa_mode"))]
#v(5pt)
#text(size: 7pt)[Trabajo parcial. Los filtros y modos de glosa siguen el manual. El cálculo y la presentación heredados no se han comparado con una salida de CONCAR.]
#v(7pt)
#if detail-rows.len() == 0 { align(center)[No hay movimientos para los filtros seleccionados.] }
#let cells(row) = {
  if row.at(0) == "detail" {
    (
      row.at(index("reference_annex")) + " · " + row.at(index("account")) + " " + row.at(index("account_name")),
      row.at(index("date")),
      row.at(index("subjournal")) + "-" + row.at(index("voucher")),
      row.at(index("document_type")) + " " + row.at(index("document_number")),
      row.at(index("glosa")),
      row.at(index("mn_debit")), row.at(index("mn_credit")), row.at(index("mn_balance")),
      row.at(index("us_debit")), row.at(index("us_credit")), row.at(index("us_balance")),
    )
  } else {
    (
      if row.at(0) == "grand_total" { "TOTAL GENERAL" } else { row.at(index("reference_annex")) + " · " + row.at(index("account")) + " " + row.at(index("account_name")) },
      "", "", "", row.at(index("glosa")),
      row.at(index("mn_debit")), row.at(index("mn_credit")), row.at(index("mn_balance")),
      row.at(index("us_debit")), row.at(index("us_credit")), row.at(index("us_balance")),
    )
  }
}
#table(
  columns: (1.4fr, 0.7fr, 0.75fr, 1fr, 2.1fr, 0.75fr, 0.75fr, 0.75fr, 0.75fr, 0.75fr, 0.75fr),
  align: (left, left, left, left, left, right, right, right, right, right, right),
  stroke: none,
  inset: (x: 2pt, y: 2pt),
  table.header(repeat: true,
    [*Anexo · Cuenta*], [*Fecha*], [*Comprobante*], [*Documento*], [*Glosa*],
    [*MN Debe*], [*MN Haber*], [*MN Saldo*], [*US Debe*], [*US Haber*], [*US Saldo*],
  ),
  ..report-rows.map(row => cells(row)).flatten(),
)
