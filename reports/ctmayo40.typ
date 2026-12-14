#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/ctmayo40.csv") }
#let rows = csv(source)
#if rows.len() < 2 { panic("CTMAYO40 needs a header and criteria row") }
#let headings = rows.first()
#let expected = (
  "record_type", "parity", "period_start", "period_end", "account_start",
  "account_end", "glosa", "account", "account_name", "cost_center",
  "cost_center_name", "date", "subjournal", "subjournal_name", "voucher",
  "currency", "exchange_rate", "memo", "annex_type", "annex", "annex_name",
  "annex_ruc", "document_type", "document_type_name", "document_number",
  "document_date", "due_date", "mn_debit", "mn_credit", "mn_balance",
  "us_debit", "us_credit", "us_balance", "source_row",
)
#if headings != expected { panic("CSV columns do not match CTMAYO40 workpaper") }
#let index(name) = {
  let positions = headings.enumerate().filter(((i, value)) => value == name)
  if positions.len() != 1 { panic("Expected one CSV column named " + name) }
  positions.first().first()
}
#let date-pattern = regex("^[0-9]{4}-[0-9]{2}-[0-9]{2}$")
#let period-pattern = regex("^[0-9]{4}-((0[1-9])|(1[0-2]))$")
#let amount-pattern = regex("^-?[0-9]+[.][0-9]{2}$")
#let criteria = none
#let report-rows = ()
#for row in rows.slice(1) {
  if row.len() != headings.len() { panic("CSV row has the wrong number of columns") }
  let kind = row.at(index("record_type"))
  if kind == "criteria" {
    if criteria != none or report-rows.len() != 0 { panic("CTMAYO40 criteria must be first and unique") }
    if (
      row.at(index("parity")) != "partial"
      or row.at(index("period_start")).match(period-pattern) == none
      or row.at(index("period_end")).match(period-pattern) == none
      or row.at(index("period_start")).slice(0, 4) != row.at(index("period_end")).slice(0, 4)
      or row.at(index("period_start")) > row.at(index("period_end"))
      or row.at(index("account_start")) == ""
      or row.at(index("account_end")) == ""
      or row.at(index("account_start")) > row.at(index("account_end"))
      or not (row.at(index("glosa")) == "principal" or row.at(index("glosa")) == "movimientos")
    ) { panic("Invalid CTMAYO40 criteria") }
    criteria = row
  } else {
    if criteria == none { panic("CTMAYO40 criteria must precede report rows") }
    for field in ("parity", "period_start", "period_end", "account_start", "account_end", "glosa") {
      if row.at(index(field)) != criteria.at(index(field)) {
        panic("CTMAYO40 row does not match criteria in " + field)
      }
    }
    if kind == "movement" {
      if (
        row.at(index("account")) == ""
        or row.at(index("account_name")) == ""
        or row.at(index("date")).match(date-pattern) == none
        or row.at(index("currency")) == ""
        or row.at(index("subjournal")) == ""
        or row.at(index("voucher")) == ""
      ) { panic("Invalid CTMAYO40 movement identity") }
    } else if kind == "opening_balance" {
      if row.at(index("account")) == "" or row.at(index("account_name")) == "" {
        panic("Invalid CTMAYO40 opening balance identity")
      }
    } else if kind != "account_total" and kind != "general_total" {
      panic("Invalid CTMAYO40 record type " + kind)
    }
    for field in ("mn_debit", "mn_credit", "mn_balance", "us_debit", "us_credit", "us_balance") {
      if row.at(index(field)).match(amount-pattern) == none {
        panic("Invalid CTMAYO40 amount in " + field)
      }
    }
    report-rows.push(row)
  }
}
#if criteria == none { panic("Missing CTMAYO40 criteria") }
#let activity = report-rows.filter(row => {
  let kind = row.at(index("record_type"))
  kind == "movement" or kind == "opening_balance"
})
#let company = sys.inputs.at("company", default: "")
#let start = criteria.at(index("period_start"))
#let end = criteria.at(index("period_end"))
#set document(title: "CTMAYO40 Reporte Mayor")
#set page(numbering: "1", flipped: true, margin: (x: 0.8cm, y: 1.2cm))
#set text(size: 7pt)
#if company != "" { align(center)[#text(size: 11pt, weight: "bold")[#company]] }
#align(center)[#text(size: 15pt, weight: "bold")[Reporte Mayor con Centro de Costos]]
#align(center)[Periodo: #start a #end · Cuentas: #criteria.at(index("account_start")) a #criteria.at(index("account_end"))]
#align(center)[Glosa: #criteria.at(index("glosa"))]
#v(5pt)
#text(fill: red)[Paridad parcial: el saldo inicial se reconstruye con los comprobantes finalizados del ejercicio. La equivalencia con los acumuladores SQL de CONCAR y el diseño impreso requieren comparación con resultados legados.]
#v(7pt)
#if activity.len() == 0 {
  align(center)[No hay saldos iniciales ni movimientos para la selección indicada.]
} else {
  table(
    columns: (0.75fr, 1.4fr, 0.7fr, 0.85fr, 0.9fr, 0.7fr, 1.6fr, 0.8fr, 0.8fr, 0.85fr, 0.8fr, 0.8fr, 0.85fr),
    align: (left, left, left, left, center, left, left, right, right, right, right, right, right),
    stroke: none,
    inset: (x: 2pt, y: 2.5pt),
    table.header(repeat: true,
      [*Tipo*], [*Cuenta*], [*Centro*], [*Fecha*], [*Sub./Comp.*], [*Anexo*], [*Glosa*],
      [*Debe MN*], [*Haber MN*], [*Saldo MN*], [*Debe US*], [*Haber US*], [*Saldo US*],
    ),
    ..report-rows.map(row => (
      if row.at(index("record_type")) == "movement" { "Movimiento" }
      else if row.at(index("record_type")) == "opening_balance" { "Saldo inicial" }
      else if row.at(index("record_type")) == "account_total" { "Total cuenta" }
      else { "Total general" },
      row.at(index("account")) + " " + row.at(index("account_name")),
      row.at(index("cost_center")) + " " + row.at(index("cost_center_name")),
      row.at(index("date")),
      row.at(index("subjournal")) + "/" + row.at(index("voucher")),
      row.at(index("annex")) + " " + row.at(index("annex_name")),
      row.at(index("memo")),
      row.at(index("mn_debit")),
      row.at(index("mn_credit")),
      row.at(index("mn_balance")),
      row.at(index("us_debit")),
      row.at(index("us_credit")),
      row.at(index("us_balance")),
    )).flatten(),
  )
}
