#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/ctdocu13.csv") }
#let month = sys.inputs.at("month", default: none)
#if month == none or month.match(regex("^[0-9]{4}-(0[1-9]|1[0-2])$")) == none {
  panic("Invalid month; expected YYYY-MM")
}
#let rows = csv(source)
#if rows.len() == 0 { panic("The CSV is empty") }
#let headings = rows.first()
#let expected = (
  "record_type", "parity", "date", "subjournal", "subjournal_name", "voucher",
  "account", "account_name", "cost_center", "document_type", "document_number",
  "document_date", "memo", "mn_debit", "mn_credit", "us_debit", "us_credit",
  "month", "filter_subjournal", "filter_voucher_start", "filter_voucher_end",
  "filter_spacing", "currency",
)
#if headings != expected { panic("CSV columns do not match the CTDOCU13 workpaper") }
#let index(name) = {
  let positions = headings.enumerate().filter(((i, value)) => value == name)
  if positions.len() != 1 { panic("Expected one CSV column named " + name) }
  positions.first().first()
}
#let date-index = index("date")
#let subjournal-index = index("subjournal")
#let subjournal-name-index = index("subjournal_name")
#let voucher-index = index("voucher")
#let currency-row-index = index("currency")
#let account-index = index("account")
#let account-name-index = index("account_name")
#let currency-index = index("currency")
#let month-index = index("month")
#let start-index = index("filter_voucher_start")
#let end-index = index("filter_voucher_end")
#let subjournal-filter-index = index("filter_subjournal")
#let spacing-index = index("filter_spacing")
#let type-index = index("record_type")
#let amount-pattern = regex("^-?[0-9]+[.][0-9]{2}$")
#let date-pattern = regex("^[0-9]{4}-(0[1-9]|1[0-2])-[0-3][0-9]$")
#let criteria = none
#let sections = ()
#let general-total = none
#for row in rows.slice(1) {
  if row.len() != headings.len() { panic("CSV row has the wrong number of columns") }
  let kind = row.at(type-index)
  if kind == "criteria" {
    if criteria != none { panic("Duplicate report criteria") }
    criteria = row
  } else if kind == "movement" {
    if criteria == none { panic("Report criteria must precede movements") }
    if row.at(1) != "partial" { panic("CTDOCU13 rows must be marked partial") }
    if row.at(date-index).match(date-pattern) == none or row.at(date-index).slice(0, 7) != month {
      panic("CSV contains a different month or invalid voucher date")
    }
    if row.at(voucher-index) == "" or row.at(account-index) == "" or row.at(account-name-index) == "" {
      panic("Movement is missing its voucher key or account")
    }
    if row.at(subjournal-index) != criteria.at(subjournal-filter-index) {
      panic("Movement belongs to a different subjournal")
    }
    if row.at(currency-row-index) != "MN" and row.at(currency-row-index) != "US" {
      panic("Invalid movement currency")
    }
    for field in ("mn_debit", "mn_credit", "us_debit", "us_credit") {
      if row.at(index(field)).match(amount-pattern) == none { panic("Invalid voucher amount") }
    }
    if sections.len() == 0 or sections.last().voucher != row.at(voucher-index) {
      sections.push((
        date: row.at(date-index),
        subjournal: row.at(subjournal-index),
        name: row.at(subjournal-name-index),
        voucher: row.at(voucher-index),
        rows: (row,),
      ))
    } else {
      sections.last().rows.push(row)
    }
  } else if kind == "voucher_total" {
    if row.at(1) != "partial" { panic("CTDOCU13 totals must be marked partial") }
    if sections.len() == 0 or row.at(voucher-index) != sections.last().voucher {
      panic("Voucher total does not match its movements")
    }
    sections.last().rows.push(row)
  } else if kind == "general_total" {
    if row.at(1) != "partial" { panic("CTDOCU13 totals must be marked partial") }
    if general-total != none { panic("Duplicate general total") }
    general-total = row
  } else {
    panic("Invalid record type " + kind)
  }
}
#if criteria == none { panic("Missing report criteria") }
#if criteria.at(1) != "partial" { panic("CTDOCU13 output must be marked partial") }
#if criteria.at(month-index) != month { panic("CSV contains a different selected month") }
#if criteria.at(subjournal-index) == "" { panic("Selected subjournal is required") }
#if criteria.at(start-index) == "" or criteria.at(end-index) == "" {
  panic("Voucher range endpoints are required")
}
#if criteria.at(spacing-index) != "1" and criteria.at(spacing-index) != "2" {
  panic("Spacing must be 1 or 2 lines")
}
#if criteria.at(currency-index) != "MN,US" { panic("CTDOCU13 output must include MN and US amounts") }
#if general-total == none { panic("Missing general total") }
#let spacing = criteria.at(spacing-index)
#let table-inset = if spacing == "1" { 2pt } else { 5pt }
#set document(title: "Reporte de Comprobantes del Mes")
#set page(paper: "a3", flipped: true, numbering: "1", margin: (x: 0.8cm, y: 1cm))
#set text(size: 8pt)
#align(center)[#text(size: 15pt, weight: "bold")[Reporte de Comprobantes del Mes]]
#align(center)[CTDOCU13 · Mes: #month · Subdiario: #criteria.at(subjournal-index)]
#align(center)[Comprobantes: #criteria.at(start-index) a #criteria.at(end-index) · Espaciado: #spacing línea(s)]
#v(6pt)
#text(size: 8pt)[Trabajo parcial: la selección y la presentación con CONCAR no se han comparado.]
#v(8pt)
#if sections.len() == 0 {
  align(center)[No hay movimientos para el subdiario y rango de comprobantes seleccionados.]
} else {
  for section in sections {
    v(7pt)
    text(size: 10pt, weight: "bold")[#section.date · #section.subjournal · #section.name · Comprobante #section.voucher]
    v(2pt)
    table(
      columns: (0.65in, 1.2fr, 0.55in, 0.9in, 0.72in, 2fr, 0.75in, 0.75in, 0.75in, 0.75in),
      align: (left, left, left, left, left, left, right, right, right, right),
      stroke: none,
      inset: (x: 2pt, y: table-inset),
      table.header(
        repeat: true,
        [*Cuenta*], [*Nombre*], [*C.Costo*], [*Documento*], [*Fecha doc.*], [*Glosa*],
        [*MN Debe*], [*MN Haber*], [*US Debe*], [*US Haber*],
      ),
      ..section.rows.map(row => {
        if row.at(type-index) == "movement" {
          (
            row.at(account-index),
            row.at(account-name-index),
            row.at(index("cost_center")),
            row.at(index("document_type")) + " " + row.at(index("document_number")),
            row.at(index("document_date")),
            row.at(index("memo")),
            row.at(index("mn_debit")),
            row.at(index("mn_credit")),
            row.at(index("us_debit")),
            row.at(index("us_credit")),
          )
        } else {
          (
            "",
            text(weight: "bold")[Total comprobante #section.voucher],
            "",
            "",
            "",
            "",
            text(weight: "bold")[#row.at(index("mn_debit"))],
            text(weight: "bold")[#row.at(index("mn_credit"))],
            text(weight: "bold")[#row.at(index("us_debit"))],
            text(weight: "bold")[#row.at(index("us_credit"))],
          )
        }
      }).flatten(),
    )
  }
  v(10pt)
  table(
    columns: (0.65in, 1.2fr, 0.55in, 0.9in, 0.72in, 2fr, 0.75in, 0.75in, 0.75in, 0.75in),
    align: (left, left, left, left, left, left, right, right, right, right),
    stroke: none,
    inset: (x: 2pt, y: table-inset),
    "", text(weight: "bold")[Total general], "", "", "", "",
    text(weight: "bold")[#general-total.at(index("mn_debit"))],
    text(weight: "bold")[#general-total.at(index("mn_credit"))],
    text(weight: "bold")[#general-total.at(index("us_debit"))],
    text(weight: "bold")[#general-total.at(index("us_credit"))],
  )
}
