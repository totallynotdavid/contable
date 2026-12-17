#let source = sys.inputs.at("data", default: none)
#let month = sys.inputs.at("month", default: none)
#let line-spacing = sys.inputs.at("line-spacing", default: none)
#let detailed = sys.inputs.at("detailed", default: none)
#if source == none or source == "" { panic("Provide --input data=...") }
#if month == none or month.match(regex("^[0-9]{4}-(0[1-9]|1[0-2])$")) == none {
  panic("Provide --input month=YYYY-MM")
}
#if line-spacing != "1" and line-spacing != "2" { panic("line-spacing must be 1 or 2") }
#if detailed != "S" and detailed != "N" { panic("detailed must be S or N") }
#let rows = csv(source)
#if rows.len() == 0 { panic("The CSV is empty") }
#let headings = rows.first()
#let index(name) = {
  let positions = headings.enumerate().filter(((i, item)) => item == name)
  if positions.len() != 1 { panic("Expected one CSV column named " + name) }
  positions.first().first()
}
#let record-type = index("record_type")
#let parity = index("parity")
#let row-month = index("month")
#let row-spacing = index("line_spacing")
#let row-detailed = index("detailed")
#let account = index("account")
#let account-name = index("account_name")
#let annex-type = index("annex_type")
#let annex = index("annex")
#let document-type = index("document_type")
#let document-number = index("document_number")
#let document-date = index("document_date")
#let subjournal = index("subjournal")
#let voucher = index("voucher")
#let posting-date = index("posting_date")
#let memo = index("memo")
#let mn-debit = index("mn_debit")
#let mn-credit = index("mn_credit")
#let us-debit = index("us_debit")
#let us-credit = index("us_credit")
#let amount-pattern = regex("^[0-9]+[.][0-9]{2}$")
#let records = rows.slice(1).map(row => {
  if row.len() != headings.len() { panic("CSV row has the wrong number of columns") }
  if row.at(parity) != "partial" or row.at(row-month) != month {
    panic("CTREGU03 report metadata does not match its inputs")
  }
  if row.at(row-spacing) != line-spacing or row.at(row-detailed) != detailed {
    panic("CTREGU03 report options do not match its inputs")
  }
  row
})
#let criteria = records.filter(row => row.at(record-type) == "criteria")
#if criteria.len() != 1 { panic("Expected one CTREGU03 criteria row") }
#let entries = records.filter(row => row.at(record-type) == "document" or row.at(record-type) == "detail")
#let account-totals = records.filter(row => row.at(record-type) == "account_total")
#let grand-totals = records.filter(row => row.at(record-type) == "grand_total")
#if grand-totals.len() != 1 { panic("Expected one CTREGU03 grand total") }
#for row in entries {
  if row.at(account).match(regex("^[0-9]{1,8}$")) == none { panic("Invalid report account") }
  if row.at(subjournal) != "55" { panic("Invalid regularization subjournal") }
  if row.at(voucher).match(regex("^(0[1-9]|1[0-2])000[12]$")) == none {
    panic("Invalid regularization voucher")
  }
  if row.at(posting-date).slice(0, 7) != month { panic("Voucher date is outside the selected month") }
  for amount in (mn-debit, mn-credit, us-debit, us-credit) {
    if row.at(amount).match(amount-pattern) == none { panic("Invalid report amount") }
  }
}
#for row in account-totals + grand-totals {
  for amount in (mn-debit, mn-credit, us-debit, us-credit) {
    if row.at(amount).match(amount-pattern) == none { panic("Invalid report total") }
  }
}
#set document(title: "Regularización de diferencia de cambio")
#set page(paper: "a4", flipped: true, numbering: "1", margin: (x: 0.8cm, y: 1cm))
#set text(size: 7pt)
#set par(leading: if line-spacing == "1" { 0.7em } else { 1.2em })
#align(center)[#text(size: 14pt, weight: "bold")[DOCUMENTOS CON SALDOS POR REGULARIZAR · DIFERENCIA DE CAMBIO]]
#align(center)[Mes #month · Cuentas #criteria.first().at(index("account_start")) a #criteria.first().at(index("account_end"))]
#align(center)[#text(fill: rgb("a00000"), weight: "bold")[Paridad parcial: la selección y el detalle impreso no se han comparado con CONCAR.]]
#v(7pt)
#if entries.len() == 0 {
  align(center)[No hay documentos regularizados para el rango seleccionado.]
} else {
  table(
    columns: (0.9fr, 0.7fr, 1fr, 0.7fr, 0.8fr, 0.75fr, 1.5fr, 0.65fr, 0.65fr, 0.65fr, 0.65fr),
    align: (left, left, left, center, center, center, left, right, right, right, right),
    stroke: none,
    inset: (x: 2pt, y: if line-spacing == "1" { 2pt } else { 4pt }),
    table.header(
      repeat: true,
      [*Cuenta*], [*Anexo*], [*Documento*], [*Fecha doc.*], [*Subdiario / comp.*], [*Fecha comp.*], [*Glosa*],
      [*MN Debe*], [*MN Haber*], [*US Debe*], [*US Haber*],
    ),
    ..entries.map(row => (
      [#row.at(account) · #row.at(account-name)],
      if row.at(annex) == "" { "" } else { row.at(annex-type) + " " + row.at(annex) },
      row.at(document-type) + " " + row.at(document-number),
      row.at(document-date),
      row.at(subjournal) + " / " + row.at(voucher),
      row.at(posting-date),
      row.at(memo),
      row.at(mn-debit), row.at(mn-credit), row.at(us-debit), row.at(us-credit),
    )).flatten(),
  )
  #v(6pt)
  table(
    columns: (2fr, 1fr, 1fr, 1fr, 1fr),
    align: (left, right, right, right, right),
    stroke: none,
    inset: (x: 3pt, y: 2pt),
    table.header(repeat: true, [*Total*], [*MN Debe*], [*MN Haber*], [*US Debe*], [*US Haber*]),
    ..account-totals.map(row => (
      [#row.at(account) · #row.at(account-name)],
      row.at(mn-debit), row.at(mn-credit), row.at(us-debit), row.at(us-credit),
    )).flatten(),
    ..grand-totals.map(row => (
      [*Total general*], row.at(mn-debit), row.at(mn-credit), row.at(us-debit), row.at(us-credit),
    )).flatten(),
  )
}
