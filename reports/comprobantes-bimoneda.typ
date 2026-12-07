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
#let date-index = index("date")
#let subjournal-index = index("subjournal")
#let voucher-index = index("voucher")
#let status-index = index("status")
#let description-index = index("description")
#let currency-index = index("currency")
#let account-index = index("account")
#let side-index = index("side")
#let amount-index = index("amount")
#let memo-index = index("memo")
#let signatures-index = index("signatures")
#let page-mode-index = index("page_mode")
#let glosa-chars-index = index("glosa_chars")
#let start-index = index("voucher_start")
#let end-index = index("voucher_end")
#let records = rows.slice(1).map(row => {
  if row.len() != headings.len() { panic("CSV row has the wrong number of columns") }
  row
})
#let criteria = records.first()
#if criteria.at(record-type) != "criteria" or criteria.at(parity-index) != "partial" {
  panic("Expected partial bimonetary report criteria")
}
#let subjournal = criteria.at(subjournal-index)
#let voucher-start = criteria.at(start-index)
#let voucher-end = criteria.at(end-index)
#let signatures = int(criteria.at(signatures-index))
#let page-mode = criteria.at(page-mode-index)
#let glosa-chars = int(criteria.at(glosa-chars-index))
#if subjournal == "" or voucher-start == "" or voucher-end == "" or voucher-start > voucher-end {
  panic("Invalid subjournal or voucher range")
}
#if signatures < 1 or signatures > 3 { panic("Signatures must be 1, 2, or 3") }
#if page-mode != "completa" and page-mode != "media" { panic("Invalid page mode") }
#if glosa-chars < 0 { panic("Invalid glosa character count") }
#let date-pattern = regex("^[0-9]{4}-(0[1-9]|1[0-2])-(0[1-9]|[12][0-9]|3[01])$")
#let amount-pattern = regex("^-?[0-9]+\\.[0-9]{2}$")
#let vouchers = records.slice(1).filter(row => row.at(record-type) == "voucher")
#let details = records.slice(1).filter(row => row.at(record-type) == "detail")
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
  if row.at(side-index) != "D" and row.at(side-index) != "H" and row.at(side-index) != "+" and row.at(side-index) != "-" {
    panic("Invalid debit/credit side")
  }
  if row.at(amount-index).match(amount-pattern) == none { panic("Invalid detail amount") }
}
#let selected-details(voucher, currency) = details.filter(row =>
  row.at(subjournal-index) == voucher.at(subjournal-index)
  and row.at(voucher-index) == voucher.at(voucher-index)
  and row.at(currency-index) == currency
)
#let detail-table(lines, wide) = {
  if lines.len() == 0 {
    align(center)[Sin líneas en esta moneda.]
  } else {
    table(
      columns: if wide { (0.85in, 0.45in, 1.0in, 1fr) } else { (0.55in, 0.35in, 0.68in, 1fr) },
      align: (left, center, right, left),
      stroke: none,
      inset: (x: 2pt, y: 3pt),
      table.header(repeat: true, [*Cuenta*], [*D/H*], [*Importe*], [*Glosa*]),
      ..lines.map(row => (
        row.at(account-index),
        if row.at(side-index) == "D" or row.at(side-index) == "+" { "Debe" } else { "Haber" },
        row.at(amount-index),
        row.at(memo-index),
      )).flatten(),
    )
  }
}
#let signature-lines = grid(
  columns: signatures,
  gutter: 10pt,
  ..range(0, signatures).map(_ => align(center)[#v(24pt)#line(length: 80%) *Firma*]),
)
#let voucher-heading(voucher) = {
  align(center)[#text(size: 15pt, weight: "bold")[Comprobantes bimoneda]]
  align(center)[Subdiario: #subjournal · Comprobante: #voucher.at(voucher-index) · Fecha: #voucher.at(date-index)]
  align(center)[Situación: #if voucher.at(status-index) == "P" { "Pendiente" } else { "Finalizado" } · Rango: #voucher-start a #voucher-end]
  if voucher.at(description-index) != "" { align(center)[Glosa principal: #voucher.at(description-index)] }
  v(8pt)
}
#let report-note = text(size: 7pt)[Paridad parcial: el CSV conserva importes MN y US, pero no identifica la moneda de origen ni el formato original de CONCAR.]
#set document(title: "Comprobantes bimoneda")
#set page(paper: "a4", numbering: "1", margin: (x: 1.3cm, y: 1.4cm))
#set text(size: 8pt)
#if vouchers.len() == 0 {
  align(center)[No hay comprobantes para el subdiario y rango indicados.]
} else {
  for (voucher-index-in-list, voucher) in vouchers.enumerate() {
    if voucher-index-in-list > 0 { pagebreak() }
    if page-mode == "media" {
      voucher-heading(voucher)
      text(size: 11pt, weight: "bold")[Moneda: MN]
      detail-table(selected-details(voucher, "MN"), true)
      v(1fr)
      signature-lines
      v(8pt)
      report-note
      pagebreak()
      voucher-heading(voucher)
      text(size: 11pt, weight: "bold")[Moneda: US]
      detail-table(selected-details(voucher, "US"), true)
      v(1fr)
      signature-lines
      v(8pt)
      report-note
    } else {
      voucher-heading(voucher)
      grid(
        columns: (1fr, 1fr),
        gutter: 10pt,
        [#text(size: 11pt, weight: "bold")[Moneda: MN] #detail-table(selected-details(voucher, "MN"), false)],
        [#text(size: 11pt, weight: "bold")[Moneda: US] #detail-table(selected-details(voucher, "US"), false)],
      )
      v(1fr)
      signature-lines
      v(8pt)
      report-note
    }
  }
}
