#let source = sys.inputs.at("data", default: none)
#if source == none { panic("Provide --input data=/path/to/ctcheq05.csv") }
#let rows = csv(source)
#if rows.len() < 2 { panic("The CSV has no custom cheque-voucher lines") }
#let headings = rows.first()
#let index(name) = {
  let positions = headings.enumerate().filter(((i, value)) => value == name)
  if positions.len() != 1 { panic("Expected one CSV column named " + name) }
  positions.first().first()
}
#let kind = index("record_type")
#let parity = index("parity")
#let bank = index("bank_account")
#let cheque = index("cheque_number")
#let date = index("cheque_date")
#let line-number = index("line_number")
#let line-text = index("line_text")
#let unmapped = index("unmapped_controls")
#let density-column = index("characters_per_inch")
#let width-column = index("page_width")
#let height-column = index("page_height")
#let data = rows.slice(1)
#let criteria = data.filter(row => row.at(kind) == "criteria")
#if criteria.len() != 1 { panic("Expected one custom cheque-voucher criteria row") }
#let criteria = criteria.first()
#if criteria.at(parity) != "partial" { panic("Expected partial parity marker") }
#let density = int(criteria.at(density-column))
#if not (density in (10, 12, 15, 20)) { panic("Invalid character density") }
#let columns = int(criteria.at(width-column))
#let height = int(criteria.at(height-column))
#let details = data.filter(row => row.at(kind) == "line")
#if details.len() == 0 { panic("The CSV has no custom cheque-voucher lines") }
#for row in details {
  if row.len() != headings.len() { panic("CSV row has the wrong number of columns") }
  if row.at(parity) != "partial" { panic("Expected partial parity marker") }
}
#set page(
  width: columns * 72pt / density + 4pt,
  height: (height + 8) * 120pt / density + 4pt,
  margin: 2pt,
)
#set text(font: "Liberation Mono", size: 120pt / density)
#set par(leading: 0pt, spacing: 0pt)
#for (position, row) in details.enumerate() {
  if position > 0 and row.at(line-number) == "0" { pagebreak() }
  raw(row.at(line-text), block: true)
  let last = if position + 1 == details.len() { true } else { details.at(position + 1).at(line-number) == "0" }
  if last {
    v(3pt)
    text(size: 5pt)[CTCHEQ05 · Cuenta: #row.at(bank) · Cheque: #row.at(cheque) · #row.at(date) · Paridad parcial: la geometría y la salida de impresora heredada no están verificadas.]
    if criteria.at(unmapped) != "" {
      linebreak()
      text(size: 5pt)[Controles sin mapa: #criteria.at(unmapped)]
    }
  }
}
