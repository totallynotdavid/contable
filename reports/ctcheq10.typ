#let source = sys.inputs.at("data", default: none)
#if source == none { panic("Provide --input data=/path/to/bank-cheques.csv") }
#let rows = csv(source)
#if rows.len() == 0 { panic("The CSV is empty") }
#let headings = rows.first()
#let index(name) = {
  let positions = headings.enumerate().filter(((i, value)) => value == name)
  if positions.len() != 1 { panic("Expected one CSV column named " + name) }
  positions.first().first()
}
#let kind = index("record_type")
#let parity = index("parity")
#let account = index("account")
#let description = index("account_description")
#let account-currency = index("account_currency")
#let ledger-account = index("ledger_account")
#let date = index("cheque_date")
#let number = index("cheque_number")
#let amount = index("amount")
#let source-currency = index("source_currency")
#let payee = index("payee_name")
#let state = index("state")
#let filter-account = index("filter_account")
#let date-pattern = regex("^[0-9]{4}-[0-9]{2}-[0-9]{2}$")
#let amount-pattern = regex("^-?[0-9]+\\.[0-9]{2}$")
#let criteria = none
#let cheques = ()
#for row in rows.slice(1) {
  if row.len() != headings.len() { panic("CSV row has the wrong number of columns") }
  if row.at(parity) != "partial" { panic("Expected partial parity marker") }
  if row.at(kind) == "criteria" {
    if criteria != none { panic("Duplicate account criteria") }
    criteria = row
  } else if row.at(kind) == "cheque" {
    if row.at(date) != "" and row.at(date).match(date-pattern) == none {
      panic("Invalid cheque date " + row.at(date))
    }
    if row.at(amount).match(amount-pattern) == none {
      panic("Invalid cheque amount " + row.at(amount))
    }
    cheques.push(row)
  } else {
    panic("Invalid record type " + row.at(kind))
  }
}
#if criteria == none { panic("Missing bank account criteria") }
#if criteria.at(account) == "" or criteria.at(filter-account) != criteria.at(account) {
  panic("Invalid bank account criteria")
}
#if criteria.at(account-currency) != "MN" and criteria.at(account-currency) != "US" {
  panic("Invalid account currency")
}
#set document(title: "CTCHEQ10 cheque inquiry")
#set page(paper: "a4", numbering: "1", margin: (x: 1.4cm, y: 1.2cm))
#set text(size: 9pt)
#align(center)[#text(size: 15pt, weight: "bold")[Consulta Cheques por Cuenta Banco · CTCHEQ10]]
#align(center)[Cuenta #criteria.at(account) · #criteria.at(description) · #criteria.at(account-currency)]
#align(center)[Cuenta contable: #criteria.at(ledger-account)]
#align(center)[*Paridad parcial: el orden y el formato exacto de la grilla no están verificados.*]
#v(8pt)
#if cheques.len() == 0 {
  align(center)[No hay cheques para la cuenta seleccionada.]
} else {
  table(
    columns: (0.78in, 0.75in, 0.75in, 1fr, 0.8in, 0.55in, 0.45in),
    align: (left, left, right, left, left, left, left),
    inset: (x: 3pt, y: 2pt),
    stroke: none,
    table.header(repeat: true, [*Fecha*], [*Cheque*], [*Importe*], [*Beneficiario*], [*Moneda*], [*Estado*], [*Banco*]),
    ..cheques.map(row => (
      row.at(date),
      row.at(number),
      row.at(amount),
      row.at(payee),
      row.at(source-currency),
      row.at(state),
      row.at(account),
    )).flatten(),
  )
}
