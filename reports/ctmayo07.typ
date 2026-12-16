#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/ctmayo07.csv") }
#let rows = csv(source)
#if rows.len() < 2 { panic("The CSV needs a header and criteria row") }
#let headings = rows.first()
#let expected = (
  "record_type", "parity", "currency", "period_start", "period_end",
  "account_start", "account_end", "glosa", "print_date", "report_date",
  "account", "account_name", "date", "subjournal", "voucher", "memo",
  "debit", "credit", "balance",
)
#if headings != expected { panic("CSV columns do not match CTMAYO07 workpaper") }
#let index(name) = {
  let positions = headings.enumerate().filter(((i, value)) => value == name)
  if positions.len() != 1 { panic("Expected one CSV column named " + name) }
  positions.first().first()
}
#let month-pattern = regex("^[0-9]{4}-(0[1-9]|1[0-2])$")
#let date-pattern = regex("^[0-9]{4}-[0-9]{2}-[0-9]{2}$")
#let amount-pattern = regex("^-?[0-9]+[.][0-9]{2}$")
#let criteria = none
#let report-rows = ()
#for row in rows.slice(1) {
  if row.len() != headings.len() { panic("CSV row has the wrong number of columns") }
  let kind = row.at(index("record_type"))
  if kind == "criteria" {
    if criteria != none or report-rows.len() != 0 { panic("CTMAYO07 criteria must be first and unique") }
    let print-date = row.at(index("print_date"))
    let report-date = row.at(index("report_date"))
    if (
      row.at(index("parity")) != "partial"
      or not (row.at(index("currency")) == "MN" or row.at(index("currency")) == "US")
      or row.at(index("period_start")).match(month-pattern) == none
      or row.at(index("period_end")).match(month-pattern) == none
      or row.at(index("period_start")) > row.at(index("period_end"))
      or row.at(index("account_start")) == ""
      or row.at(index("account_end")) == ""
      or row.at(index("account_start")) > row.at(index("account_end"))
      or not (row.at(index("glosa")) == "principal" or row.at(index("glosa")) == "movimientos")
      or not (print-date == "S" or print-date == "N")
      or (print-date == "S" and report-date.match(date-pattern) == none)
      or (print-date == "N" and report-date != "-")
    ) { panic("Invalid CTMAYO07 criteria") }
    criteria = row
  } else {
    if criteria == none { panic("CTMAYO07 criteria must precede report rows") }
    for field in ("parity", "currency", "period_start", "period_end", "account_start", "account_end", "glosa", "print_date", "report_date") {
      let criteria-field = field
      if row.at(index(criteria-field)) != criteria.at(index(criteria-field)) {
        panic("CTMAYO07 row does not match its criteria")
      }
    }
    if kind == "movement" {
      if (
        row.at(index("account")) == ""
        or row.at(index("account_name")) == ""
        or row.at(index("date")).match(date-pattern) == none
        or row.at(index("subjournal")) == ""
        or row.at(index("voucher")) == ""
      ) { panic("Invalid CTMAYO07 movement identity") }
    } else if kind == "opening_balance" {
      if (
        row.at(index("account")) == ""
        or row.at(index("account_name")) == ""
        or row.at(index("date")) != ""
        or row.at(index("subjournal")) != "00"
        or row.at(index("voucher")) != ""
      ) { panic("Invalid CTMAYO07 opening balance identity") }
    } else if kind != "account_total" and kind != "general_total" {
      panic("Invalid CTMAYO07 record type " + kind)
    }
    if kind != "account_total" and kind != "general_total" {
      for field in ("debit", "credit", "balance") {
        if row.at(index(field)).match(amount-pattern) == none {
          panic("Invalid CTMAYO07 amount in " + field)
        }
      }
    } else {
      for field in ("debit", "credit", "balance") {
        if row.at(index(field)).match(amount-pattern) == none {
          panic("Invalid CTMAYO07 total in " + field)
        }
      }
    }
    report-rows.push(row)
  }
}
#if criteria == none { panic("Missing CTMAYO07 criteria") }
#let activity = report-rows.filter(row => {
  let kind = row.at(index("record_type"))
  kind == "movement" or kind == "opening_balance"
})
#let company = sys.inputs.at("company", default: "")
#let currency = criteria.at(index("currency"))
#if company != "" { align(center)[#text(size: 11pt, weight: "bold")[#company]] }
#set document(title: "CTMAYO07 Libro Mayor entre Meses")
#set page(numbering: "1", flipped: true, margin: (x: 1cm, y: 1.5cm))
#set text(size: 8pt)
#align(center)[#text(size: 15pt, weight: "bold")[Libro Mayor entre Meses]]
#align(center)[#currency · Periodo: #criteria.at(index("period_start")) a #criteria.at(index("period_end"))]
#align(center)[Cuentas: #criteria.at(index("account_start")) a #criteria.at(index("account_end")) · Glosa: #criteria.at(index("glosa"))]
#if criteria.at(index("print_date")) == "S" { align(right)[Fecha: #criteria.at(index("report_date"))] }
#v(6pt)
#text(fill: red)[Paridad parcial: el saldo inicial suma los movimientos nativos anteriores al periodo. La regla de apertura, los signos y la presentación de CONCAR requieren comparación con resultados legados.]
#v(8pt)
#if activity.len() == 0 {
  align(center)[No hay saldos iniciales ni movimientos para la selección indicada.]
} else {
  table(
    columns: (0.7fr, 0.7fr, 1fr, 1fr, 0.6fr, 0.6fr, 1.5fr, 0.8fr, 0.8fr, 0.8fr),
    align: (left, left, left, center, center, center, left, right, right, right),
    stroke: none,
    inset: (x: 3pt, y: 3pt),
    table.header(repeat: true,
      [*Tipo*], [*Cuenta*], [*Descripción*], [*Fecha*], [*Sub.*], [*Comp.*], [*Glosa*], [*Debe*], [*Haber*], [*Saldo*],
    ),
    ..report-rows.map(row => (
      if row.at(index("record_type")) == "movement" { "Movimiento" }
      else if row.at(index("record_type")) == "opening_balance" { "Saldo inicial" }
      else if row.at(index("record_type")) == "account_total" { "Total cuenta" }
      else { "Total general" },
      row.at(index("account")),
      row.at(index("account_name")),
      row.at(index("date")),
      row.at(index("subjournal")),
      row.at(index("voucher")),
      row.at(index("memo")),
      row.at(index("debit")),
      row.at(index("credit")),
      row.at(index("balance")),
    )).flatten(),
  )
}
