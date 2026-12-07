#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/ctanac04.csv") }
#let rows = csv(source)
#if rows.len() < 2 { panic("CTANAC04 CSV needs a header and criteria row") }
#let headings = rows.first()
#let expected = (
  "record_type", "parity", "annex_type", "currency", "annex_start",
  "annex_end", "account_start", "account_end", "annex", "annex_name",
  "total_mn", "total_us",
)
#if headings.len() < expected.len() or headings.slice(0, expected.len()).zip(expected).any(((actual, expected)) => actual != expected) {
  panic("CSV columns do not match the CTANAC04 contract")
}
#let data-rows = rows.slice(1)
#let criteria-rows = data-rows.filter(row => row.at(0) == "criteria")
#if criteria-rows.len() != 1 { panic("CTANAC04 needs one criteria row") }
#let criteria = criteria-rows.first()
#if criteria.at(1) != "partial" { panic("CTANAC04 criteria row is missing its partial marker") }
#if criteria.at(2).len() != 1 { panic("Invalid annex type") }
#if criteria.at(3) not in ("MN", "US", "BIM") { panic("Invalid currency selection") }
#let currencies = if criteria.at(3) == "BIM" { ("MN", "US") } else { (criteria.at(3),) }
#let account-headings = headings.slice(expected.len())
#if calc.rem(account-headings.len(), currencies.len()) != 0 { panic("CTANAC04 account columns are incomplete") }
#let report-data-rows = data-rows.filter(row => row.at(0) != "criteria")
#let annex-rows = report-data-rows.filter(row => row.at(0) == "annex")
#let grand-total-rows = report-data-rows.filter(row => row.at(0) == "grand_total")
#if grand-total-rows.len() != 1 { panic("CTANAC04 needs one grand total row") }
#if report-data-rows.len() != annex-rows.len() + grand-total-rows.len() { panic("Invalid CTANAC04 record type") }
#let grand-total = grand-total-rows.first()
#let report-rows = annex-rows + (grand-total,)
#let amount-pattern = regex("^-?[0-9]+[.][0-9]{2}$")
#for row in report-rows {
  if row.len() != headings.len() or row.at(1) != "partial" {
    panic("CTANAC04 row is malformed or missing its partial marker")
  }
  if row.at(0) not in ("annex", "grand_total") { panic("Invalid CTANAC04 record type") }
  for value in (row.at(10), row.at(11), ..row.slice(expected.len())) {
    if value.match(amount-pattern) == none { panic("Invalid CTANAC04 amount " + value) }
  }
}
#let page-size = 4
#let columns-per-page = page-size * currencies.len()
#let account-pages = if account-headings.len() == 0 {
  (0,)
} else {
  range(0, account-headings.len()).filter(column => calc.rem(column, columns-per-page) == 0)
}
#let row-cells(row, first-column, last-column) = (
  [#row.at(8)],
  [#row.at(9)],
  ..currencies.map(currency => {
    let index = if currency == "MN" { 10 } else { 11 }
    [#row.at(index)]
  }),
  ..row.slice(expected.len() + first-column, expected.len() + last-column).map(value => [#value]),
)
#set document(title: "Saldos por Anexo/Cuenta en columna · CTANAC04")
#set page(paper: "a3", flipped: true, numbering: "1", margin: (x: 0.8cm, y: 0.8cm))
#set text(size: 7pt)
#align(center)[#text(size: 14pt, weight: "bold")[Saldos por Anexo/Cuenta en columna · CTANAC04]]
#align(center)[Tipo de anexo #criteria.at(2) · Anexos #criteria.at(4)–#criteria.at(5) · Cuentas #criteria.at(6)–#criteria.at(7)]
#align(center)[Moneda: #criteria.at(3)]
#v(5pt)
#text(size: 7pt)[Trabajo parcial. Se muestran saldos actuales del CTANAR. El corte del acumulador y la presentación heredada no están verificados.]
#v(7pt)
#if annex-rows.len() == 0 { align(center)[No hay saldos para los filtros seleccionados.] }
#for (page-index, first-column) in account-pages.enumerate() {
  if page-index > 0 { pagebreak() }
  let last-column = calc.min(first-column + columns-per-page, account-headings.len())
  let page-headings = account-headings.slice(first-column, last-column)
  let amount-column-count = currencies.len() + page-headings.len()
  let column-specs = (0.8fr, 2.2fr, ..range(0, amount-column-count).map(_ => 1fr))
  let alignments = (left, left, ..range(0, amount-column-count).map(_ => right))
  table(
    columns: column-specs,
    align: alignments,
    stroke: none,
    inset: (x: 2pt, y: 2pt),
    table.header(repeat: true,
      [*Anexo*], [*Descripción*],
      ..currencies.map(currency => [*Total #currency*]),
      ..page-headings.map(label => [*#label*]),
    ),
    ..annex-rows.map(row => row-cells(row, first-column, last-column)).flatten(),
    ..row-cells(grand-total, first-column, last-column),
  )
}
