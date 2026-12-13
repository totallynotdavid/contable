#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/ctpcdcb.csv") }
#let rows = csv(source)
#if rows.len() < 2 { panic("CTPCDCB CSV needs a header and criteria row") }
#let headings = rows.first()
#let expected = (
  "record_type", "parity", "section", "currency", "budget_currency", "month_limit",
  "rate_date", "cost_center_start", "cost_center_end", "reference_annex_start",
  "reference_annex_end", "cost_center", "cost_center_name", "account", "account_name",
  "month_budget", "month_execution", "month_variance", "month_percent_budget",
  "accumulated_budget", "accumulated_execution", "accumulated_variance",
  "accumulated_percent_budget", "reference_annex_type", "reference_annex",
  "reference_annex_name", "current_balance", "spacing",
)
#if headings != expected { panic("CSV columns do not match the CTPCDCB workpaper") }
#let index(name) = {
  let positions = headings.enumerate().filter(((i, value)) => value == name)
  if positions.len() != 1 { panic("Expected one CSV column named " + name) }
  positions.first().first()
}
#let data-rows = rows.slice(1)
#let criteria-rows = data-rows.filter(row => row.at(index("record_type")) == "criteria")
#if criteria-rows.len() != 1 { panic("CTPCDCB needs one criteria row") }
#let criteria = criteria-rows.first()
#if criteria.len() != headings.len() or criteria.at(index("parity")) != "partial" or criteria.at(index("section")) != "selection" {
  panic("CTPCDCB criteria row is malformed or missing its partial marker")
}
#if criteria.at(index("currency")) not in ("MN", "US") { panic("Invalid CTPCDCB currency") }
#let report-rows = data-rows.filter(row => row.at(index("record_type")) != "criteria")
#let cost-rows = report-rows.filter(row => row.at(index("section")) == "costs")
#let balance-rows = report-rows.filter(row => row.at(index("section")) == "reference_balances")
#let amount-pattern = regex("^-?[0-9]+[.][0-9]{2}$")
#for row in report-rows {
  if row.len() != headings.len() or row.at(index("parity")) != "partial" {
    panic("CTPCDCB row is malformed or missing its partial marker")
  }
  if row.at(index("section")) not in ("costs", "reference_balances") {
    panic("Invalid CTPCDCB section")
  }
}
#for row in cost-rows {
  if row.at(index("record_type")) not in ("cost_detail", "cost_center_total", "cost_grand_total") {
    panic("Invalid CTPCDCB cost row type")
  }
  for name in ("month_budget", "month_execution", "month_variance", "accumulated_budget", "accumulated_execution", "accumulated_variance") {
    if row.at(index(name)).match(amount-pattern) == none { panic("Invalid CTPCDCB cost amount in " + name) }
  }
  for name in ("month_percent_budget", "accumulated_percent_budget") {
    if row.at(index(name)) != "" and row.at(index(name)).match(amount-pattern) == none { panic("Invalid CTPCDCB cost percentage in " + name) }
  }
}
#for row in balance-rows {
  if row.at(index("record_type")) not in ("reference_balance", "reference_annex_total", "reference_total") {
    panic("Invalid CTPCDCB reference-balance row type")
  }
  if row.at(index("current_balance")).match(amount-pattern) == none { panic("Invalid CTPCDCB current balance") }
}
#set document(title: "Reporte Consolidado de Saldos · CTPCDCB")
#set page(paper: "a3", flipped: true, numbering: "1", margin: (x: 0.8cm, y: 0.8cm))
#set text(size: 7pt)
#align(center)[#text(size: 15pt, weight: "bold")[Reporte Consolidado de Saldos · CTPCDCB]]
#align(center)[Mes límite: #criteria.at(index("month_limit")) · Moneda: #criteria.at(index("currency")) · Centros: #criteria.at(index("cost_center_start"))–#criteria.at(index("cost_center_end")) · Anexos de referencia: #criteria.at(index("reference_annex_start"))–#criteria.at(index("reference_annex_end"))]
#block(fill: rgb("#fff1c2"), inset: 6pt)[
  *Trabajo parcial.* El bloque de costos usa la selección de CTPRES12. El bloque de saldos suma `A1MNSALDO` o `A1USSALDO` del CTANAR exportado. No se han verificado la selección heredada de cuentas de caja y bancos, los acumuladores, el uso del día de cambio en cada bloque ni la presentación legacy.
]
#v(5pt)
== Costos por rubro y cuenta
#if cost-rows.len() == 0 { align(center)[No hay costos para los filtros indicados.] } else {
  table(
    columns: (0.8fr, 0.9fr, 1.2fr, 1.5fr, 0.85fr, 0.85fr, 0.85fr, 0.7fr, 0.85fr, 0.85fr, 0.85fr, 0.7fr),
    align: (left, left, left, left, right, right, right, right, right, right, right, right),
    stroke: none,
    inset: (x: 2pt, y: 2pt),
    table.header(repeat: true,
      [*Tipo*], [*Centro*], [*Cuenta*], [*Descripción*],
      [*Ppto. mes*], [*Ejec. mes*], [*Variación*], [*% ppto.*],
      [*Ppto. acum.*], [*Ejec. acum.*], [*Variación*], [*% ppto.*],
    ),
    ..cost-rows.map(row => (
      if row.at(index("record_type")) == "cost_detail" { "Detalle" }
      else if row.at(index("record_type")) == "cost_center_total" { "Total centro" }
      else { "Total general" },
      row.at(index("cost_center")) + " " + row.at(index("cost_center_name")),
      row.at(index("account")), row.at(index("account_name")),
      row.at(index("month_budget")), row.at(index("month_execution")),
      row.at(index("month_variance")), row.at(index("month_percent_budget")),
      row.at(index("accumulated_budget")), row.at(index("accumulated_execution")),
      row.at(index("accumulated_variance")), row.at(index("accumulated_percent_budget")),
    )).flatten(),
  )
}
#v(8pt)
== Saldos actuales por anexo de referencia
#if balance-rows.len() == 0 { align(center)[No hay saldos CTANAR para los filtros indicados.] } else {
  table(
    columns: (0.9fr, 1.2fr, 2fr, 1.2fr, 2fr, 1fr),
    align: (left, left, left, left, left, right),
    stroke: none,
    inset: (x: 2pt, y: 2pt),
    table.header(repeat: true,
      [*Tipo*], [*Anexo ref.*], [*Descripción*], [*Cuenta*], [*Descripción*], [*Saldo*],
    ),
    ..balance-rows.map(row => (
      if row.at(index("record_type")) == "reference_balance" { "Detalle" }
      else if row.at(index("record_type")) == "reference_annex_total" { "Total anexo" }
      else { "Total general" },
      row.at(index("reference_annex")), row.at(index("reference_annex_name")),
      row.at(index("account")), row.at(index("account_name")), row.at(index("current_balance")),
    )).flatten(),
  )
}
