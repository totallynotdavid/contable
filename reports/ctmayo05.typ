#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/ctmayo05.csv") }
#let currency = sys.inputs.at("currency", default: none)
#let glosa = sys.inputs.at("glosa", default: none)
#if not (currency == "MN" or currency == "US") { panic("CTMAYO05 currency must be MN or US") }
#if not (glosa == "principal" or glosa == "movimientos" or glosa == "ambas") {
  panic("CTMAYO05 glosa must be principal, movimientos, or ambas")
}
#let rows = csv(source)
#if rows.len() < 2 { panic("The CSV needs a header and criteria row") }
#let headings = rows.first()
#let expected = (
  "record_type", "parity", "currency", "account_start", "account_end", "glosa",
  "print_date", "report_date", "account", "account_name", "date", "subjournal",
  "voucher", "principal_glosa", "movement_glosa", "debit", "credit", "balance",
)
#if headings != expected { panic("CSV columns do not match CTMAYO05 workpaper") }
#let index(name) = {
  let positions = headings.enumerate().filter(((i, value)) => value == name)
  if positions.len() != 1 { panic("Expected one CSV column named " + name) }
  positions.first().first()
}
#let date-pattern = regex("^[0-9]{4}-[0-9]{2}-[0-9]{2}$")
#let amount-pattern = regex("^-?[0-9]+[.][0-9]{2}$")
#let criteria = none
#let movements = ()
#let totals = ()
#for row in rows.slice(1) {
  if row.len() != headings.len() { panic("CSV row has the wrong number of columns") }
  let kind = row.at(index("record_type"))
  if kind == "criteria" {
    if criteria != none { panic("Duplicate CTMAYO05 criteria") }
    if (
      row.at(index("parity")) != "partial"
      or row.at(index("currency")) != currency
      or row.at(index("glosa")) != glosa
      or not (row.at(index("print_date")) == "S" or row.at(index("print_date")) == "N")
      or (row.at(index("print_date")) == "S" and row.at(index("report_date")).match(date-pattern) == none)
      or (row.at(index("print_date")) == "N" and row.at(index("report_date")) != "")
      or row.at(index("account_start")) == ""
      or row.at(index("account_end")) == ""
      or row.at(index("account_start")) > row.at(index("account_end"))
    ) { panic("Invalid CTMAYO05 criteria") }
    criteria = row
  } else if kind == "movement" {
    if criteria == none { panic("CTMAYO05 criteria must precede movements") }
    if (
      row.at(index("parity")) != "partial"
      or row.at(index("currency")) != currency
      or row.at(index("account")) == ""
      or row.at(index("account_name")) == ""
      or row.at(index("date")).match(date-pattern) == none
      or row.at(index("subjournal")) == ""
      or row.at(index("voucher")) == ""
    ) { panic("Invalid CTMAYO05 movement identity") }
    for field in ("debit", "credit", "balance") {
      if row.at(index(field)).match(amount-pattern) == none {
        panic("Invalid amount in " + field)
      }
    }
    movements.push(row)
  } else if kind == "account_total" or kind == "general_total" {
    if criteria == none { panic("CTMAYO05 criteria must precede totals") }
    if (
      row.at(index("parity")) != "partial"
      or row.at(index("currency")) != currency
    ) { panic("Invalid CTMAYO05 total identity") }
    for field in ("debit", "credit", "balance") {
      if row.at(index(field)).match(amount-pattern) == none {
        panic("Invalid total in " + field)
      }
    }
    totals.push(row)
  } else {
    panic("Invalid CTMAYO05 record type " + kind)
  }
}
#if criteria == none { panic("Missing CTMAYO05 criteria") }
#let report-rows = rows.slice(1).filter(row => row.at(index("record_type")) != "criteria").map(row => (
  if row.at(index("record_type")) == "movement" { "Movimiento" }
  else if row.at(index("record_type")) == "account_total" { "Total cuenta" }
  else { "Total general" },
  row.at(index("account")),
  row.at(index("account_name")),
  row.at(index("date")),
  row.at(index("subjournal")),
  row.at(index("voucher")),
  row.at(index("principal_glosa")),
  row.at(index("movement_glosa")),
  row.at(index("debit")),
  row.at(index("credit")),
  row.at(index("balance")),
))
#let company = sys.inputs.at("company", default: "")
#let print-date = criteria.at(index("print_date")) == "S"
#set document(title: "Libro Mayor formato grande")
#set page(paper: "a3", flipped: true, numbering: "1", margin: (x: 1cm, y: 1cm))
#set text(size: 8pt)
#if company != "" { align(center)[#text(size: 11pt, weight: "bold")[#company]] }
#align(center)[#text(size: 15pt, weight: "bold")[Libro Mayor · Formato grande]]
#align(center)[#currency · Cuentas: #criteria.at(index("account_start")) a #criteria.at(index("account_end"))]
#if print-date { align(right)[Fecha: #criteria.at(index("report_date"))] }
#v(6pt)
#text(fill: red)[Paridad parcial: formato, fecha impresa y tratamiento de glosas requieren comparación con CONCAR.]
#v(8pt)
#if movements.len() == 0 {
  align(center)[No hay movimientos para la selección indicada.]
} else {
  table(
    columns: (0.8fr, 0.75fr, 1.1fr, 0.65fr, 0.4fr, 0.55fr, 1.4fr, 1.4fr, 0.7fr, 0.7fr, 0.8fr),
    align: (left, left, left, center, center, center, left, left, right, right, right),
    stroke: none,
    inset: (x: 3pt, y: 3pt),
    table.header(repeat: true,
      [*Tipo*], [*Cuenta*], [*Descripción*], [*Fecha*], [*Sub.*], [*Comp.*],
      [*Glosa principal*], [*Glosa movimiento*], [*Debe*], [*Haber*], [*Saldo*],
    ),
    ..report-rows.map(row => row).flatten(),
  )
}
