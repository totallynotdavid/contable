#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=...") }
#let rows = csv(source)
#if rows.len() == 0 { panic("The CSV is empty") }
#let headings = rows.first()
#let index(name) = {
  let positions = headings.enumerate().filter(((i, item)) => item == name)
  if positions.len() != 1 { panic("Expected one CSV column named " + name) }
  positions.first().first()
}
#let subjournal = index("subjournal")
#let voucher-count = index("voucher_count")
#let line-count = index("line_count")
#let count-pattern = regex("^(0|[1-9][0-9]*)$")
#let entries = rows.slice(1).map(row => {
  if row.len() != headings.len() { panic("CSV row has the wrong number of columns") }
  if row.at(subjournal) == "" { panic("Subjournal is required") }
  if row.at(voucher-count).match(count-pattern) == none { panic("Invalid voucher count") }
  if row.at(line-count).match(count-pattern) == none { panic("Invalid line count") }
  row
})
#let vouchers-total = entries.fold(0, (total, row) => total + int(row.at(voucher-count)))
#let lines-total = entries.fold(0, (total, row) => total + int(row.at(line-count)))
#set document(title: "Totales por comprobante")
#set page(paper: "a4", numbering: "1", margin: (x: 1.6cm, y: 1.8cm))
#set text(size: 10pt)
#align(center)[#text(size: 16pt, weight: "bold")[Totales por comprobante]]
#align(center)[Comprobantes y registros por subdiario]
#v(10pt)
#if entries.len() == 0 {
  align(center)[No hay comprobantes registrados.]
} else {
  table(
    columns: (1fr, 1fr, 1fr),
    align: (left, right, right),
    stroke: none,
    inset: (x: 5pt, y: 5pt),
    table.header(repeat: true, [*Subdiario*], [*Comprobantes*], [*Registros*]),
    ..entries.map(row => (
      row.at(subjournal),
      row.at(voucher-count),
      row.at(line-count),
    )).flatten(),
    table.hline(),
    [*Total*], [*#vouchers-total*], [*#lines-total*],
  )
}
