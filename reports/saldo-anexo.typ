#let source = sys.inputs.at("data", default: none)
#if source == none { panic("Provide --input data=/path/to/annex-balances.csv") }
#let cutoff = sys.inputs.at("cutoff", default: none)
#if cutoff == none { panic("Provide --input cutoff=YYYY-MM-DD") }
#if cutoff.match(regex("^[0-9]{4}-[0-9]{2}-[0-9]{2}$")) == none {
  panic("Invalid cutoff date; expected YYYY-MM-DD")
}
#let rows = csv(source)
#if rows.len() == 0 { panic("The CSV is empty") }
#let headings = rows.first()
#let index(name) = {
  let positions = headings.enumerate().filter(((i, value)) => value == name)
  if positions.len() != 1 { panic("Expected one CSV column named " + name) }
  positions.first().first()
}
#let account = index("account")
#let name = index("name")
#let annex-type = index("annex_type")
#let annex = index("annex")
#let currency = index("currency")
#let debit = index("debit")
#let credit = index("credit")
#let balance = index("balance")
#let amount-pattern = regex("^-?[0-9]+\\.[0-9]{2}$")
#let entries = rows.slice(1).map(row => {
  if row.len() != headings.len() { panic("CSV row has the wrong number of columns") }
  for value in (row.at(account), row.at(name), row.at(currency)) {
    if value == "" { panic("CSV row has an empty account, name or currency") }
  }
  for value in (row.at(debit), row.at(credit), row.at(balance)) {
    if value.match(amount-pattern) == none { panic("Invalid amount " + value) }
  }
  row
})
#set document(title: "Saldo por anexo-cuenta")
#set page(paper: "a4", numbering: "1", flipped: true, margin: (x: 2cm, y: 2cm))
#set text(size: 8pt)
#align(center)[#text(size: 15pt, weight: "bold")[Saldo por anexo-cuenta]]
#align(center)[Fecha de saldo: #cutoff]
#v(8pt)
#if entries.len() == 0 {
  align(center)[No hay anexos para los filtros indicados.]
} else {
  table(
    columns: (1.1in, 2fr, 0.75in, 1.2in, 0.6in, 1.2in, 1.2in, 1.2in),
    align: (left, left, left, left, center, right, right, right),
    stroke: none,
    inset: (x: 4pt, y: 3pt),
    table.header(
      repeat: true,
      [*Cuenta*], [*Descripción*], [*Tipo anexo*], [*Anexo*], [*Moneda*], [*Debe*], [*Haber*], [*Saldo*],
    ),
    ..entries.map(row => (
      row.at(account),
      row.at(name),
      row.at(annex-type),
      row.at(annex),
      row.at(currency),
      row.at(debit),
      row.at(credit),
      row.at(balance),
    )).flatten(),
  )
}
