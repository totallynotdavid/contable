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
#let voucher-column = index("voucher")
#let status-index = index("status")
#let description-index = index("description")
#let source-currency-index = index("source_currency")
#let sequence-index = index("sequence")
#let account-index = index("account")
#let side-index = index("side")
#let amount-index = index("amount")
#let memo-index = index("memo")
#let signatures-index = index("signatures")
#let page-mode-index = index("page_mode")
#let print-glosa-index = index("print_glosa")
#let start-index = index("voucher_start")
#let end-index = index("voucher_end")
#let records = rows.slice(1).map(row => {
  if row.len() != headings.len() { panic("CSV row has the wrong number of columns") }
  row
})
#let criteria = records.first()
#if criteria.at(record-type) != "criteria" or criteria.at(parity-index) != "partial" {
  panic("Expected partial conditional-voucher criteria")
}
#let subjournal = criteria.at(subjournal-index)
#let voucher-start = criteria.at(start-index)
#let voucher-end = criteria.at(end-index)
#let signatures = int(criteria.at(signatures-index))
#let page-mode = criteria.at(page-mode-index)
#let print-glosa = criteria.at(print-glosa-index)
#if subjournal == "" or voucher-start == "" or voucher-end == "" or voucher-start > voucher-end {
  panic("Invalid subjournal or voucher range")
}
#if signatures < 1 or signatures > 3 { panic("Signatures must be 1, 2, or 3") }
#if page-mode != "completa" and page-mode != "media" { panic("Invalid page mode") }
#if print-glosa != "S" and print-glosa != "N" { panic("Print glosa must be S or N") }
#let date-pattern = regex("^[0-9]{4}-(0[1-9]|1[0-2])-(0[1-9]|[12][0-9]|3[01])$")
#let amount-pattern = regex("^-?[0-9]+\\.[0-9]{2}$")
#let vouchers = records.slice(1).filter(row => row.at(record-type) == "voucher")
#let details = records.slice(1).filter(row => row.at(record-type) == "detail")
#for row in vouchers {
  if row.at(subjournal-index) != subjournal or row.at(voucher-column) < voucher-start or row.at(voucher-column) > voucher-end {
    panic("Voucher is outside the selected range")
  }
  if row.at(date-index).match(date-pattern) == none { panic("Invalid voucher date") }
  if row.at(status-index) != "P" and row.at(status-index) != "F" { panic("Invalid voucher status") }
  if row.at(source-currency-index) != "" and row.at(source-currency-index) != "MN" and row.at(source-currency-index) != "US" {
    panic("Invalid voucher source currency")
  }
}
#for row in details {
  if row.at(source-currency-index) != "MN" and row.at(source-currency-index) != "US" { panic("Invalid detail source currency") }
  if row.at(account-index) == "" { panic("Detail account is required") }
  if row.at(side-index) != "D" and row.at(side-index) != "H" and row.at(side-index) != "+" and row.at(side-index) != "-" {
    panic("Invalid debit/credit side")
  }
  if row.at(amount-index).match(amount-pattern) == none { panic("Invalid detail amount") }
}
#let selected-details(voucher) = details.filter(row =>
  row.at(subjournal-index) == voucher.at(subjournal-index)
  and row.at(voucher-column) == voucher.at(voucher-column)
  and row.at(source-currency-index) == voucher.at(source-currency-index)
)
#let detail-table(lines) = {
  if lines.len() == 0 {
    align(center)[Sin líneas en la moneda de origen.]
  } else {
    table(
      columns: (0.45in, 1.2in, 0.45in, 0.9in, 1fr),
      align: (center, left, center, right, left),
      stroke: none,
      inset: (x: 2pt, y: 3pt),
      table.header(repeat: true, [*Sec.*], [*Cuenta*], [*D/H*], [*Importe*], [*Glosa*]),
      ..lines.map(row => (
        row.at(sequence-index),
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
#let voucher-block(voucher) = block(
  width: 100%,
  inset: 7pt,
  stroke: 0.6pt + gray,
  [
    align(center)[#text(size: 14pt, weight: "bold")[Comprobante condicional]]
    align(center)[Subdiario: #subjournal · Comprobante: #voucher.at(voucher-column) · Fecha: #voucher.at(date-index)]
    align(center)[Situación: #if voucher.at(status-index) == "P" { "Pendiente" } else { "Finalizado" } · Moneda de origen: #if voucher.at(source-currency-index) == "" { "No disponible" } else { voucher.at(source-currency-index) }]
    align(center)[Rango: #voucher-start a #voucher-end]
    if voucher.at(description-index) != "" { align(center)[Glosa principal: #voucher.at(description-index)] }
    v(5pt)
    detail-table(selected-details(voucher))
    v(1fr)
    signature-lines
  ],
)
#set document(title: "Comprobantes condicionales")
#set page(paper: "a4", numbering: "1", margin: (x: 1.3cm, y: 1.4cm))
#set text(size: 8pt)
#if vouchers.len() == 0 {
  align(center)[No hay comprobantes para el subdiario y rango indicados.]
} else {
  for (index, voucher) in vouchers.enumerate() {
    if page-mode == "completa" and index > 0 { pagebreak() }
    if page-mode == "media" and index > 0 and calc.rem(index, 2) == 0 { pagebreak() }
    voucher-block(voucher)
    if page-mode == "media" and calc.rem(index, 2) == 0 and index + 1 < vouchers.len() {
      v(1fr)
    }
  }
  v(6pt)
  text(size: 7pt)[Paridad parcial: la moneda de origen se usa cuando está guardada; los comprobantes históricos con más de una moneda y sin ese dato se rechazan. El formato heredado exacto sigue sin verificarse.]
}
