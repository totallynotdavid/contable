#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" {
  panic("Provide --input data=/path/to/ctmovi40-preview.csv")
}
#let rows = csv(source)
#if rows.len() == 0 { panic("CTMOVI40 CSV is empty") }
#let headings = rows.first()
#let index(name) = {
  let matches = headings.enumerate().filter(((i, value)) => value == name)
  if matches.len() != 1 { panic("Expected one CSV column named " + name) }
  matches.first().first()
}
#let subjournal-index = index("subjournal")
#let voucher-index = index("voucher")
#let date-index = index("date")
#let currency-index = index("currency")
#let description-index = index("voucher_description")
#let account-index = index("account")
#let annex-index = index("annex")
#let center-index = index("cost_center")
#let side-index = index("side")
#let original-index = index("original_amount")
#let us-index = index("us_amount")
#let mn-index = index("mn_amount")
#let document-type-index = index("document_type")
#let document-number-index = index("document_number")
#let memo-index = index("memo")
#let total-index = index("legacy_ctotal")
#let entries = rows.slice(1).map(row => {
  if row.len() != headings.len() { panic("CSV row has the wrong number of columns") }
  row
})
#let voucher-key(row) = row.at(subjournal-index) + "\u{1f}" + row.at(voucher-index)
#let voucher-order = ()
#let seen-vouchers = (:)
#for row in entries {
  if row.at(subjournal-index) == "" or row.at(voucher-index) == "" {
    panic("Voucher key is empty")
  }
  if row.at(date-index) == "" or row.at(currency-index) == "" {
    panic("Voucher date or currency is empty")
  }
  let key = voucher-key(row)
  if key not in seen-vouchers {
    seen-vouchers.insert(key, true)
    voucher-order.push(key)
  }
}
#let document-label(row) = {
  let kind = row.at(document-type-index)
  let number = row.at(document-number-index)
  if kind == "" { number } else if number == "" { kind } else { kind + " " + number }
}
#set document(title: "CTMOVI40 SQL voucher interface")
#set page(paper: "a4", flipped: true, numbering: "1", margin: (x: 1cm, y: 1.2cm))
#set text(size: 8pt)
#align(center)[#text(size: 14pt, weight: "bold")[Comprobantes de Interface SQL · CTMOVI40]]
#align(center)[Vista de consulta de comprobantes preparados para importar]
#align(center)[*Paridad parcial: cálculos y formato de impresión CONCAR SQL no verificados.*]
#v(8pt)
#if entries.len() == 0 {
  align(center)[No hay comprobantes que mostrar.]
} else {
  for key in voucher-order {
    let voucher-entries = entries.filter(row => voucher-key(row) == key)
    let first = voucher-entries.first()
    v(7pt)
    text(size: 11pt, weight: "bold")[Subdiario #first.at(subjournal-index) · Comprobante #first.at(voucher-index)]
    text(size: 9pt)[ · #first.at(date-index) · #first.at(currency-index)]
    if first.at(description-index) != "" {
      linebreak()
      [#text(weight: "bold")[Glosa:] #first.at(description-index)]
    }
    text(size: 7pt)[CTOTAL fuente: #first.at(total-index)]
    table(
      columns: (0.75in, 0.65in, 0.65in, 0.36in, 1.15in, 0.7in, 0.7in, 0.7in, 1fr),
      align: (left, left, left, center, left, right, right, right, left),
      stroke: none,
      inset: (x: 2pt, y: 3pt),
      table.header(repeat: true,
        [*Cuenta*], [*Anexo*], [*Centro*], [*D/H*], [*Documento*],
        [*Importe*], [*US*], [*MN*], [*Glosa de detalle*],
      ),
      ..voucher-entries.map(row => (
        row.at(account-index),
        row.at(annex-index),
        row.at(center-index),
        row.at(side-index),
        document-label(row),
        row.at(original-index),
        row.at(us-index),
        row.at(mn-index),
        row.at(memo-index),
      )).flatten(),
    )
  }
}
