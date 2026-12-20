#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=...") }
#let rows = csv(source)
#if rows.len() < 2 { panic("The CSV must contain criteria") }
#let headings = rows.first()
#let index(name) = {
  let positions = headings.enumerate().filter(((i, item)) => item == name)
  if positions.len() != 1 { panic("Expected one CSV column named " + name) }
  positions.first().first()
}
#let record-type = index("record_type")
#let parity-index = index("parity")
#let subjournal-index = index("subjournal")
#let subjournal-name-index = index("subjournal_name")
#let start-index = index("voucher_start")
#let end-index = index("voucher_end")
#let spacing-index = index("spacing")
#let date-index = index("date")
#let voucher-index = index("voucher")
#let status-index = index("status")
#let description-index = index("description")
#let currencies-index = index("currencies")
#let conversion-index = index("conversion")
#let conversion-type-index = index("conversion_type")
#let exchange-rate-index = index("exchange_rate")
#let exchange-date-index = index("exchange_date")
#let source-currency-index = index("source_currency")
#let rate-selection-index = index("rate_selection")
#let observation-index = index("observation")
#let sequence-index = index("sequence")
#let currency-index = index("currency")
#let account-index = index("account")
#let annex-index = index("annex")
#let cost-center-index = index("cost_center")
#let debit-index = index("debit")
#let credit-index = index("credit")
#let document-type-index = index("document_type")
#let document-number-index = index("document_number")
#let document-date-index = index("document_date")
#let due-date-index = index("due_date")
#let area-index = index("area")
#let memo-index = index("memo")
#let reference-annex-index = index("reference_annex")
#let line-conversion-type-index = index("line_conversion_type")
#let line-rate-date-index = index("line_rate_date")
#let line-rate-selection-index = index("line_rate_selection")
#let line-exchange-rate-index = index("line_exchange_rate")
#let month-start-index = index("month_start")
#let month-end-index = index("month_end")
#let records = rows.slice(1).map(row => {
  if row.len() != headings.len() { panic("CSV row has the wrong number of columns") }
  row
})
#let criteria = records.first()
#if criteria.at(record-type) != "criteria" or criteria.at(parity-index) != "partial" {
  panic("Expected partial voucher report criteria")
}
#let subjournal = criteria.at(subjournal-index)
#let subjournal-name = criteria.at(subjournal-name-index)
#let voucher-start = criteria.at(start-index)
#let voucher-end = criteria.at(end-index)
#let spacing = criteria.at(spacing-index)
#if subjournal == "" or voucher-start == "" or voucher-end == "" or voucher-start > voucher-end {
  panic("Invalid subjournal or voucher range")
}
#if spacing != "1" and spacing != "2" { panic("Spacing must be 1 or 2") }
#let date-pattern = regex("^[0-9]{4}-(0[1-9]|1[0-2])-(0[1-9]|[12][0-9]|3[01])$")
#let amount-pattern = regex("^-?[0-9]+\\.[0-9]{2}$")
#let content = records.slice(1)
#let vouchers = content.filter(row => row.at(record-type) == "voucher")
#let details = content.filter(row => row.at(record-type) == "detail")
#let totals = content.filter(row => row.at(record-type) == "total")
#for row in vouchers {
  if row.at(subjournal-index) != subjournal or row.at(voucher-index) < voucher-start or row.at(voucher-index) > voucher-end {
    panic("Voucher is outside the selected range")
  }
  if row.at(date-index).match(date-pattern) == none { panic("Invalid voucher date") }
  if row.at(status-index) != "P" and row.at(status-index) != "F" { panic("Invalid voucher status") }
}
#for row in details {
  if row.at(currency-index) != "MN" and row.at(currency-index) != "US" { panic("Invalid currency") }
  if row.at(account-index) == "" { panic("Detail account is required") }
  if row.at(debit-index) == "" and row.at(credit-index) == "" { panic("Detail must have a debit or credit amount") }
  if row.at(debit-index) != "" and row.at(credit-index) != "" { panic("Detail cannot have both debit and credit amounts") }
  if row.at(debit-index) != "" and row.at(debit-index).match(amount-pattern) == none { panic("Invalid debit amount") }
  if row.at(credit-index) != "" and row.at(credit-index).match(amount-pattern) == none { panic("Invalid credit amount") }
}
#let details-for(voucher) = details.filter(row =>
  row.at(subjournal-index) == voucher.at(subjournal-index)
  and row.at(voucher-index) == voucher.at(voucher-index)
)
#let totals-for(voucher) = totals.filter(row =>
  row.at(subjournal-index) == voucher.at(subjournal-index)
  and row.at(voucher-index) == voucher.at(voucher-index)
)
#let converted-lines(lines) = lines.filter(row => row.at(line-conversion-type-index) != "")
#let detail-table(lines) = table(
  columns: (0.3in, 0.62in, 0.58in, 0.48in, 0.38in, 0.65in, 0.65in, 0.5in, 0.75in, 0.66in, 0.66in, 0.45in, 1fr, 0.68in),
  align: (center, left, left, left, center, right, right, left, left, center, center, center, left, left),
  stroke: none,
  inset: (x: 2pt, y: if spacing == "1" { 2pt } else { 5pt }),
  table.header(repeat: true, [*Secu*], [*Cuenta*], [*Anexo*], [*C. cos.*], [*Mon.*], [*Debe*], [*Haber*], [*Tipo doc.*], [*Documento*], [*Fec. doc.*], [*Fec. ven.*], [*Área*], [*Glosa movim.*], [*Anexo ref.*]),
  ..lines.map(row => (
    row.at(sequence-index),
    row.at(account-index),
    row.at(annex-index),
    row.at(cost-center-index),
    row.at(currency-index),
    row.at(debit-index),
    row.at(credit-index),
    row.at(document-type-index),
    row.at(document-number-index),
    row.at(document-date-index),
    row.at(due-date-index),
    row.at(area-index),
    row.at(memo-index),
    row.at(reference-annex-index),
  )).flatten(),
)
#let totals-table(lines) = table(
  columns: (1fr, 0.45in, 0.85in, 0.85in),
  align: (left, center, right, right),
  stroke: none,
  inset: (x: 3pt, y: 2pt),
  ..lines.map(row => (
    [*Total*],
    row.at(currency-index),
    row.at(debit-index),
    row.at(credit-index),
  )).flatten(),
)
#let conversion-table(lines) = table(
  columns: (0.55in, 0.65in, 0.8in, 1in, 1fr),
  align: (center, center, right, center, left),
  stroke: none,
  inset: (x: 3pt, y: 2pt),
  table.header(repeat: true, [*Secu*], [*Tipo*], [*Tasa*], [*Fecha tasa*], [*Selección*]),
  ..lines.map(row => (
    row.at(sequence-index),
    row.at(line-conversion-type-index),
    row.at(line-exchange-rate-index),
    row.at(line-rate-date-index),
    row.at(line-rate-selection-index),
  )).flatten(),
)
#let voucher-heading(voucher) = {
  grid(
    columns: (0.8in, 0.8in, 1fr, 0.8in, 0.8in, 0.8in, 1in, 0.9in),
    gutter: 6pt,
    [*Comprobante* #voucher.at(voucher-index)],
    [*Fecha* #voucher.at(date-index)],
    [*Glosa* #voucher.at(description-index)],
    [*Monedas* #voucher.at(currencies-index)],
    [*Estado* #if voucher.at(status-index) == "P" { "Pendiente" } else { "Finalizado" }],
    [*Conv.* #voucher.at(conversion-index)],
    [*Tipo / tasa* #voucher.at(conversion-type-index) #voucher.at(exchange-rate-index)],
    [*Fecha tasa* #voucher.at(exchange-date-index)],
  )
  if voucher.at(source-currency-index) != "" or voucher.at(conversion-index) == "S" {
    align(center)[Moneda de origen: #if voucher.at(source-currency-index) == "" { "No registrada" } else { voucher.at(source-currency-index) }]
  }
  if voucher.at(rate-selection-index) != "" {
    align(center)[Selección de tasa: #voucher.at(rate-selection-index)]
  }
  if voucher.at(observation-index) != "" { [Observación: #voucher.at(observation-index)] }
}
#let report-note = text(size: 6pt)[Paridad parcial: moneda de origen y selección de tasa se muestran desde el estado cuando están guardadas; la tabla de conversión detalla las tasas guardadas por línea. El informe no infiere datos faltantes. El diario conserva la moneda de cada línea. El formato heredado sigue sin verificarse.]
#set document(title: "Reporte de comprobantes")
#set page(paper: "a4", flipped: true, numbering: "1", margin: (x: 0.8cm, y: 0.8cm))
#set text(size: 6pt)
#align(center)[#text(size: 13pt, weight: "bold")[Reporte de comprobantes]]
#align(center)[Subdiario: #subjournal #if subjournal-name != "" { "· " + subjournal-name } · Comprobantes: #voucher-start a #voucher-end · Espaciado: #spacing]
#if criteria.at(month-start-index) != "" {
  align(center)[Meses: #criteria.at(month-start-index) a #criteria.at(month-end-index)]
}
#v(5pt)
#if vouchers.len() == 0 {
  align(center)[No hay comprobantes para el subdiario y rango indicados.]
} else {
  for (position, voucher) in vouchers.enumerate() {
    if position > 0 { v(if spacing == "1" { 4pt } else { 10pt }) }
    voucher-heading(voucher)
    let lines = details-for(voucher)
    if lines.len() == 0 { align(center)[Sin líneas de detalle.] } else { detail-table(lines) }
    let conversions = converted-lines(lines)
    if conversions.len() > 0 {
      text(size: 6pt, weight: "bold")[Conversión por detalle]
      conversion-table(conversions)
    }
    let voucher-totals = totals-for(voucher)
    if voucher-totals.len() > 0 { totals-table(voucher-totals) }
    if position < vouchers.len() - 1 { line(length: 100%, stroke: 0.3pt) }
  }
  v(4pt)
  report-note
}
