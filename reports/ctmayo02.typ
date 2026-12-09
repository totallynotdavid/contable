#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/ctmayo02.csv") }
#let rows = csv(source)
#if rows.len() < 2 { panic("The CSV needs a header and criteria row") }
#let headings = rows.first()
#let expected = (
  "record_type", "parity", "currency", "account_start", "account_end", "glosa",
  "print_extended_company", "account", "account_name", "date", "subjournal",
  "voucher", "memo", "debit", "credit", "balance",
)
#if headings != expected { panic("CSV columns do not match CTMAYO02 workpaper") }
#let index(name) = {
  let positions = headings.enumerate().filter(((i, value)) => value == name)
  if positions.len() != 1 { panic("Expected one CSV column named " + name) }
  positions.first().first()
}
#let date-pattern = regex("^[0-9]{4}-[0-9]{2}-[0-9]{2}$")
#let amount-pattern = regex("^-?[0-9]+[.][0-9]{2}$")
#let criteria = none
#let report-rows = ()
#for row in rows.slice(1) {
  if row.len() != headings.len() { panic("CSV row has the wrong number of columns") }
  let kind = row.at(index("record_type"))
  if kind == "criteria" {
    if criteria != none or report-rows.len() != 0 { panic("CTMAYO02 criteria must be the first and only criteria row") }
    if (
      row.at(index("parity")) != "partial"
      or not (row.at(index("currency")) == "MN" or row.at(index("currency")) == "US")
      or row.at(index("account_start")) == ""
      or row.at(index("account_end")) == ""
      or row.at(index("account_start")) > row.at(index("account_end"))
      or not (row.at(index("glosa")) == "principal" or row.at(index("glosa")) == "movimientos")
      or not (row.at(index("print_extended_company")) == "S" or row.at(index("print_extended_company")) == "N")
    ) { panic("Invalid CTMAYO02 criteria") }
    criteria = row
  } else {
    if criteria == none { panic("CTMAYO02 criteria must precede report rows") }
    if (
      row.at(index("parity")) != "partial"
      or row.at(index("currency")) != criteria.at(index("currency"))
      or row.at(index("account_start")) != criteria.at(index("account_start"))
      or row.at(index("account_end")) != criteria.at(index("account_end"))
      or row.at(index("glosa")) != criteria.at(index("glosa"))
      or row.at(index("print_extended_company")) != criteria.at(index("print_extended_company"))
    ) { panic("CTMAYO02 row does not match its criteria") }
    if kind == "movement" {
      if (
        row.at(index("account")) == ""
        or row.at(index("account_name")) == ""
        or row.at(index("date")).match(date-pattern) == none
        or row.at(index("subjournal")) == ""
        or row.at(index("voucher")) == ""
      ) { panic("Invalid CTMAYO02 movement identity") }
      for field in ("debit", "credit", "balance") {
        if row.at(index(field)).match(amount-pattern) == none {
          panic("Invalid CTMAYO02 amount in " + field)
        }
      }
    } else if kind == "opening_balance" {
      if (
        row.at(index("account")) == ""
        or row.at(index("account_name")) == ""
        or row.at(index("date")) != ""
        or row.at(index("subjournal")) != "00"
        or row.at(index("voucher")) != ""
      ) { panic("Invalid CTMAYO02 opening balance identity") }
      for field in ("debit", "credit", "balance") {
        if row.at(index(field)).match(amount-pattern) == none {
          panic("Invalid CTMAYO02 amount in " + field)
        }
      }
    } else if kind == "account_total" or kind == "general_total" {
      for field in ("debit", "credit", "balance") {
        if row.at(index(field)).match(amount-pattern) == none {
          panic("Invalid CTMAYO02 total in " + field)
        }
      }
    } else {
      panic("Invalid CTMAYO02 record type " + kind)
    }
    report-rows.push(row)
  }
}
#if criteria == none { panic("Missing CTMAYO02 criteria") }
#let activity = report-rows.filter(row => {
  let kind = row.at(index("record_type"))
  kind == "movement" or kind == "opening_balance"
})
#let currency = criteria.at(index("currency"))
#let extended = criteria.at(index("print_extended_company")) == "S"
#let company = if extended {
  sys.inputs.at("company_extended", default: "")
} else {
  sys.inputs.at("company", default: "")
}
#if extended and company == "" { panic("Provide --input company_extended when extended-company is S") }
#set document(title: "CTMAYO02 Libro Mayor")
#set page(numbering: "1", flipped: true, margin: (x: 1cm, y: 1.5cm))
#set text(size: 8pt)
#if company != "" { align(center)[#text(size: 11pt, weight: "bold")[#company]] }
#align(center)[#text(size: 15pt, weight: "bold")[Libro Mayor]]
#align(center)[#currency · Cuentas: #criteria.at(index("account_start")) a #criteria.at(index("account_end"))]
#align(center)[Glosa: #criteria.at(index("glosa"))]
#v(6pt)
#text(fill: red)[Paridad parcial: el saldo inicial se deriva de los asientos del subdiario 00 del mismo año. La equivalencia con los acumuladores de cuenta de CONCAR, los signos y la presentación requiere comparación con resultados legados.]
#v(8pt)
#if activity.len() == 0 {
  align(center)[No hay saldos iniciales ni movimientos para la selección indicada.]
} else {
  table(
    columns: (0.7fr, 0.7fr, 0.9fr, 1fr, 0.6fr, 0.55fr, 1.4fr, 0.75fr, 0.75fr, 0.8fr),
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
