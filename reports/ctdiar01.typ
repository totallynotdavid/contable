#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/workpaper.csv") }
#let subjournal-start = sys.inputs.at("subjournal-start", default: none)
#let subjournal-end = sys.inputs.at("subjournal-end", default: none)
#let voucher-totals = sys.inputs.at("voucher-totals", default: none)
#if subjournal-start == none or subjournal-end == none { panic("Select a subjournal range") }
#if voucher-totals != "S" and voucher-totals != "N" { panic("Voucher totals must be S or N") }
#let selection = (subjournal-start, subjournal-end, voucher-totals)
#let rows = csv(source)
#if rows.len() < 2 { panic("The CSV needs a header and criteria row") }
#let headings = rows.first()
#let expected = (
  "record_type", "date", "subjournal", "voucher", "account", "account_name", "mn_debit", "mn_credit",
  "us_debit", "us_credit", "scope", "filter_subjournal_start", "filter_subjournal_end", "filter_voucher_totals",
)
#if headings.len() != expected.len() or headings.zip(expected).any(((actual, expected)) => actual != expected) {
  panic("CSV columns do not match the Libro Diario Bimoneda report")
}
#let criteria = rows.at(1)
#if criteria.len() != headings.len() or criteria.at(0) != "criteria" or criteria.at(10) != "partial" {
  panic("The Libro Diario Bimoneda criteria row is missing")
}
#if criteria.slice(11) != selection { panic("CSV contains a different subjournal selection") }
#let amount-pattern = regex("^-?[0-9]+[.][0-9]{2}$")
#let entries = rows.slice(2).map(row => {
  if row.len() != headings.len() { panic("CSV row has the wrong number of columns") }
  if row.at(0) != "detail" and row.at(0) != "voucher_total" { panic("Invalid journal record type") }
  if row.at(10) != "partial" { panic("Journal row scope must be partial") }
  for amount in row.slice(6, 10) {
    if amount.match(amount-pattern) == none { panic("Invalid journal amount " + amount) }
  }
  if row.at(0) == "detail" and (row.at(1) == "" or row.at(2) == "" or row.at(3) == "" or row.at(4) == "" or row.at(5) == "") {
    panic("Detail rows need date, voucher, and account data")
  }
  row
})
#set document(title: "Libro diario bimoneda")
#set page(paper: "a3", flipped: true, numbering: "1", margin: (x: 0.8cm, y: 0.8cm))
#set text(size: 8pt)
#align(center)[#text(size: 15pt, weight: "bold")[Libro diario bimoneda]]
#align(center)[Subdiarios: #subjournal-start–#subjournal-end · Totales por comprobante: #voucher-totals]
#v(6pt)
#if entries.len() == 0 {
  align(center)[No hay movimientos para los subdiarios seleccionados.]
} else {
  table(
    columns: (0.65fr, 0.5fr, 0.7fr, 0.7fr, 1.5fr, 0.75fr, 0.75fr, 0.75fr, 0.75fr),
    align: (left, left, left, left, left, left, right, right, right, right),
    stroke: none,
    inset: (x: 2pt, y: 2pt),
    table.header(repeat: true,
      [*Fecha*], [*Subdiario*], [*Comprobante*], [*Cuenta*], [*Nombre cuenta*],
      [*MN debe*], [*MN haber*], [*US debe*], [*US haber*],
    ),
    ..entries.map(row => (
      if row.at(0) == "voucher_total" { [*Total comprobante*] } else { row.at(1) },
      row.at(2), row.at(3), if row.at(0) == "voucher_total" { "" } else { row.at(4) },
      row.at(5), row.at(6), row.at(7), row.at(8), row.at(9),
    )).flatten(),
  )
}
#v(6pt)
#text(size: 7pt)[Trabajo parcial: el CSV conserva los importes de debe y haber para ambas monedas y puede incluir totales por comprobante. El orden, los textos y la presentación no se han comparado con una salida de CONCAR.]
