#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/ctanre02.csv") }
#let rows = csv(source)
#if rows.len() < 3 { panic("CTANRE02 CSV needs a header, criteria, and grand total") }
#let headings = rows.first()
#let expected = (
  "record_type", "parity", "mode", "currency", "reference_annex_type",
  "filter_annex_start", "filter_annex_end", "filter_cost_center_start",
  "filter_cost_center_end", "filter_account_start", "filter_account_end",
  "filter_date_start", "filter_date_end", "range_date_start", "range_date_end",
  "reference_annex", "reference_annex_name", "cost_center", "cost_center_name",
  "account", "account_name", "date", "month", "subjournal", "voucher",
  "sequence", "document_type", "document_number", "document_date", "due_date",
  "glosa", "side", "amount", "range_balance", "group_debit", "group_credit",
  "group_balance", "annex", "annex_name",
)
#if headings != expected { panic("CSV columns do not match the CTANRE02 contract") }
#let index(name) = {
  let positions = headings.enumerate().filter(((i, value)) => value == name)
  if positions.len() != 1 { panic("Expected one CSV column named " + name) }
  positions.first().first()
}
#let date-pattern = regex("^[0-9]{4}-(0[1-9]|1[0-2])-[0-3][0-9]$")
#let amount-pattern = regex("^-?[0-9]+[.][0-9]{2}$")
#let data-rows = rows.slice(1)
#let criteria-rows = data-rows.filter(row => row.at(0) == "criteria")
#if criteria-rows.len() != 1 { panic("CTANRE02 needs one criteria row") }
#let criteria = criteria-rows.first()
#if criteria.len() != headings.len() or criteria.at(index("parity")) != "partial" {
  panic("CTANRE02 criteria row is malformed or missing its partial marker")
}
#if criteria.at(index("mode")) != "anual" and criteria.at(index("mode")) != "acumulado" {
  panic("Invalid CTANRE02 mode")
}
#if criteria.at(index("currency")) != "MN" and criteria.at(index("currency")) != "US" {
  panic("Invalid CTANRE02 currency")
}
#for field in ("filter_date_start", "filter_date_end", "range_date_start", "range_date_end") {
  if criteria.at(index(field)).match(date-pattern) == none {
    panic("Invalid date in " + field)
  }
}
#let report-rows = data-rows.filter(row => row.at(0) != "criteria")
#let detail-rows = report-rows.filter(row => row.at(0) == "detail")
#let grand-rows = report-rows.filter(row => row.at(0) == "grand_total")
#if grand-rows.len() != 1 or report-rows.last().at(0) != "grand_total" {
  panic("CTANRE02 needs one final grand total")
}
#for row in report-rows {
  if row.len() != headings.len() or row.at(index("parity")) != "partial" {
    panic("CTANRE02 row is malformed or missing its partial marker")
  }
  if row.at(0) not in ("detail", "month_total", "group_total", "grand_total") {
    panic("Invalid CTANRE02 record type " + row.at(0))
  }
  if row.at(0) == "detail" {
    if row.at(index("date")).match(date-pattern) == none or row.at(index("account")) == "" or row.at(index("reference_annex")) == "" {
      panic("CTANRE02 detail is missing its date, account, or reference annex")
    }
    if row.at(index("side")) != "D" and row.at(index("side")) != "H" {
      panic("Invalid CTANRE02 side")
    }
    for field in ("amount", "range_balance") {
      if row.at(index(field)).match(amount-pattern) == none { panic("Invalid amount in " + field) }
    }
  } else {
    for field in ("group_debit", "group_credit", "group_balance") {
      if row.at(index(field)).match(amount-pattern) == none { panic("Invalid amount in " + field) }
    }
  }
}
#set document(title: "Anual por anexo referencial · CTANRE02")
#set page(paper: "a3", flipped: true, numbering: "1", margin: (x: 0.8cm, y: 0.8cm))
#set text(size: 7pt)
#align(center)[#text(size: 14pt, weight: "bold")[Anual por anexo referencial, centro de costo y cuenta · CTANRE02]]
#align(center)[Tipo #criteria.at(index("reference_annex_type")) · Anexos #criteria.at(index("filter_annex_start"))–#criteria.at(index("filter_annex_end")) · Centros #criteria.at(index("filter_cost_center_start"))–#criteria.at(index("filter_cost_center_end"))]
#align(center)[Cuentas #criteria.at(index("filter_account_start"))–#criteria.at(index("filter_account_end")) · Fechas #criteria.at(index("filter_date_start"))–#criteria.at(index("filter_date_end")) · Periodo aplicado #criteria.at(index("range_date_start"))–#criteria.at(index("range_date_end")) · #criteria.at(index("currency")) · #criteria.at(index("mode"))]
#v(5pt)
#text(size: 7pt)[Trabajo parcial (§8.4.12). El reporte usa anexos referenciales configurados en el plan de cuentas y centros de costo. La forma de los modos anual/acumulado, los saldos iniciales, las fórmulas, el orden heredado y la presentación no se han comparado con una salida poblada de CONCAR.]
#v(7pt)
#if detail-rows.len() == 0 { align(center)[No hay movimientos para los filtros seleccionados.] }
#let cells(row) = {
  if row.at(0) == "detail" {
    (
      row.at(index("reference_annex")) + " · " + row.at(index("reference_annex_name")),
      row.at(index("annex")) + " · " + row.at(index("annex_name")),
      row.at(index("cost_center")) + " · " + row.at(index("cost_center_name")),
      row.at(index("account")) + " · " + row.at(index("account_name")),
      row.at(index("date")),
      row.at(index("subjournal")) + "-" + row.at(index("voucher")),
      row.at(index("document_type")) + " " + row.at(index("document_number")),
      row.at(index("glosa")),
      row.at(index("side")),
      row.at(index("amount")),
      "", "", row.at(index("range_balance")),
    )
  } else {
    let grand-total = row.at(0) == "grand_total"
    (
      if grand-total { "TOTAL GENERAL" } else { row.at(index("reference_annex")) + " · " + row.at(index("reference_annex_name")) },
      "",
      if grand-total { "" } else { row.at(index("cost_center")) + " · " + row.at(index("cost_center_name")) },
      if grand-total { "" } else { row.at(index("account")) + " · " + row.at(index("account_name")) },
      row.at(index("month")), "", "",
      if grand-total { "" } else if row.at(0) == "month_total" { "Subtotal mensual" } else { "Total" },
      "", "", row.at(index("group_debit")), row.at(index("group_credit")), row.at(index("group_balance")),
    )
  }
}
#table(
  columns: (1fr, 0.8fr, 1fr, 1.1fr, 0.65fr, 0.65fr, 0.8fr, 1.6fr, 0.35fr, 0.65fr, 0.65fr, 0.65fr, 0.7fr),
  align: (left, left, left, left, left, left, left, left, center, right, right, right, right),
  stroke: none,
  inset: (x: 2pt, y: 2pt),
  table.header(repeat: true,
    [*Anexo ref.*], [*Anexo*], [*Centro de costo*], [*Cuenta*], [*Fecha/Mes*], [*Comprobante*], [*Documento*], [*Glosa*], [*D/H*], [*Importe*], [*Debe*], [*Haber*], [*Saldo del rango*],
  ),
  ..report-rows.map(row => cells(row)).flatten(),
)
