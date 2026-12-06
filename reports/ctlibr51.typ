#let source = sys.inputs.at("data", default: none)
#if source == none { panic("Provide --input data=/path/to/ctlibr51.csv") }
#let rows = csv(source)
#if rows.len() == 0 { panic("The CSV is empty") }
#let headings = rows.first()
#let expected = (
  "record_type", "date", "subjournal", "subjournal_name", "voucher", "account", "account_name", "annex",
  "document_type", "document_number", "document_date", "glosa", "debit", "credit", "filter_currency",
  "filter_subjournal_start", "filter_subjournal_end", "filter_glosa", "filter_voucher_totals",
  "filter_extended_name", "filter_print_date", "filter_report_date", "scope",
)
#if headings.len() != expected.len() or headings.zip(expected).any(((actual, expected)) => actual != expected) {
  panic("CSV columns do not match the CTLIBR51 workpaper")
}
#let column(name) = {
  let positions = headings.enumerate().filter(((index, value)) => value == name)
  if positions.len() != 1 { panic("Expected one CSV column named " + name) }
  positions.first().first()
}
#let kind = column("record_type")
#let date = column("date")
#let subjournal = column("subjournal")
#let subjournal-name = column("subjournal_name")
#let voucher = column("voucher")
#let account = column("account")
#let account-name = column("account_name")
#let annex = column("annex")
#let document-type = column("document_type")
#let document-number = column("document_number")
#let document-date = column("document_date")
#let glosa = column("glosa")
#let debit = column("debit")
#let credit = column("credit")
#let filter-currency = column("filter_currency")
#let filter-subjournal-start = column("filter_subjournal_start")
#let filter-subjournal-end = column("filter_subjournal_end")
#let filter-glosa = column("filter_glosa")
#let filter-voucher-totals = column("filter_voucher_totals")
#let filter-extended-name = column("filter_extended_name")
#let filter-print-date = column("filter_print_date")
#let filter-report-date = column("filter_report_date")
#let scope = column("scope")
#let criteria = none
#let sections = ()
#let general-total = none
#let date-pattern = regex("^[0-9]{4}-[0-9]{2}-[0-9]{2}$")
#let amount-pattern = regex("^-?[0-9]+\\.[0-9]{2}$")
#for row in rows.slice(1) {
  if row.len() != headings.len() { panic("CSV row has the wrong number of columns") }
  let row-kind = row.at(kind)
  if row-kind == "criteria" {
    if criteria != none { panic("Duplicate CTLIBR51 criteria") }
    criteria = row
  } else if row-kind == "movement" {
    if row.at(date).match(date-pattern) == none { panic("Invalid movement date") }
    if row.at(subjournal) == "" or row.at(voucher) == "" or row.at(account) == "" {
      panic("Movement is missing its voucher key or account")
    }
    if row.at(document-date) != "" and row.at(document-date).match(date-pattern) == none {
      panic("Invalid document date")
    }
    if row.at(scope) != "partial" { panic("CTLIBR51 scope must be partial") }
    for value in (row.at(debit), row.at(credit)) {
      if value.match(amount-pattern) == none { panic("Invalid movement amount " + value) }
    }
    if sections.len() == 0 or sections.last().code != row.at(subjournal) {
      sections.push((code: row.at(subjournal), name: row.at(subjournal-name), rows: ()))
    }
    sections.last().rows.push(row)
  } else if row-kind == "voucher_total" {
    if row.at(voucher) == "" or sections.len() == 0 { panic("Voucher total has no matching movement") }
    sections.last().rows.push(row)
  } else if row-kind == "subjournal_total" {
    if row.at(subjournal) == "" or sections.len() == 0 { panic("Subjournal total has no matching movements") }
    sections.last().total = row
  } else if row-kind == "general_total" {
    if general-total != none { panic("Duplicate general total") }
    general-total = row
  } else {
    panic("Invalid CTLIBR51 record type " + row-kind)
  }
}
#if criteria == none { panic("Missing CTLIBR51 criteria") }
#if criteria.at(filter-currency) != "MN" and criteria.at(filter-currency) != "US" { panic("Invalid currency filter") }
#if criteria.at(filter-subjournal-start) > criteria.at(filter-subjournal-end) { panic("Invalid subjournal range") }
#if criteria.at(filter-glosa) != "principal" and criteria.at(filter-glosa) != "movimientos" { panic("Invalid glosa filter") }
#for name in (filter-voucher-totals, filter-extended-name, filter-print-date) {
  if criteria.at(name) != "S" and criteria.at(name) != "N" { panic("Invalid CTLIBR51 option") }
}
#if criteria.at(filter-print-date) == "S" and criteria.at(filter-report-date).match(date-pattern) == none {
  panic("Invalid report date")
}
#if criteria.at(filter-print-date) == "N" and criteria.at(filter-report-date) != "" { panic("Unexpected report date") }
#let company = sys.inputs.at("company", default: "")
#let company-extended = sys.inputs.at("company_extended", default: "")
#let title-name = if criteria.at(filter-extended-name) == "S" and company-extended != "" { company-extended } else { company }
#set document(title: "Formato 5.1 · Libro diario")
#set page(paper: "a4", flipped: true, numbering: "1", margin: (x: 0.8cm, y: 1cm))
#set text(size: 8pt)
#if title-name != "" { align(center)[#text(size: 11pt, weight: "bold")[#title-name]] }
#align(center)[#text(size: 15pt, weight: "bold")[Formato 5.1 · Libro Diario]]
#align(center)[Moneda: #criteria.at(filter-currency) · Subdiarios: #criteria.at(filter-subjournal-start) a #criteria.at(filter-subjournal-end) · Glosa: #criteria.at(filter-glosa)]
#if criteria.at(filter-print-date) == "S" { align(right)[Fecha de emisión: #criteria.at(filter-report-date)] }
#v(8pt)
#if sections.len() == 0 {
  align(center)[No hay movimientos para los filtros seleccionados.]
} else {
  for section in sections {
    v(8pt)
    text(size: 10pt, weight: "bold")[Subdiario #section.code#if section.name != "" [ · #section.name]]
    table(
      columns: (0.62in, 0.62in, 0.52in, 1fr, 1.2fr, 0.48in, 1fr, 0.8in, 0.8in),
      align: (left, left, left, left, left, left, left, right, right),
      inset: (x: 2pt, y: 2pt),
      stroke: none,
      table.header(repeat: true,
        [*Fecha*], [*Comprob.*], [*Cuenta*], [*Nombre cuenta*], [*Glosa*], [*Anexo*], [*Documento*], [*Debe*], [*Haber*],
      ),
      ..section.rows.map(row => {
        if row.at(kind) == "movement" {
          (
            row.at(date),
            row.at(voucher),
            row.at(account),
            row.at(account-name),
            row.at(glosa),
            row.at(annex),
            row.at(document-type) + " " + row.at(document-number) + " · " + row.at(document-date),
            row.at(debit),
            row.at(credit),
          )
        } else {
          (
            "",
            text(weight: "bold")[Total #row.at(voucher)],
            "",
            "",
            "",
            "",
            "",
            text(weight: "bold")[#row.at(debit)],
            text(weight: "bold")[#row.at(credit)],
          )
        }
      }).flatten(),
      table.hline(),
      ..if "total" in section {
        (
          "",
          "",
          "",
          text(weight: "bold")[Total subdiario #section.code],
          "",
          "",
          "",
          text(weight: "bold")[#section.total.at(debit)],
          text(weight: "bold")[#section.total.at(credit)],
        )
      } else { () },
    )
  }
  if general-total != none {
    v(10pt)
    align(right)[*Total general* · Debe #general-total.at(debit) · Haber #general-total.at(credit)]
  }
}
#v(6pt)
#text(size: 7pt)[Trabajo parcial. Este CSV y su PDF son un workpaper legible; no generan el archivo electrónico PLE 5.1. La selección monetaria, los campos oficiales, las reglas de agrupación y la presentación deben compararse con la versión vigente del libro electrónico antes de afirmar paridad.]
