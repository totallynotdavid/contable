#let source = sys.inputs.at("data", default: none)
#let month = sys.inputs.at("month", default: none)
#if source == none or source == "" { panic("Provide --input data=...") }
#if month == none or month.match(regex("^[0-9]{4}-(0[1-9]|1[0-2])$")) == none {
  panic("Provide --input month=YYYY-MM")
}
#let rows = csv(source)
#if rows.len() == 0 { panic("The CSV is empty") }
#let headings = rows.first()
#let index(name) = {
  let positions = headings.enumerate().filter(((i, item)) => item == name)
  if positions.len() != 1 { panic("Expected one CSV column named " + name) }
  positions.first().first()
}
#let subjournal = index("subjournal")
#let account = index("account")
#let account-name = index("account_name")
#let balance-level = index("balance_level")
#let annex-type = index("annex_type")
#let annex = index("annex")
#let reference-annex = index("reference_annex")
#let document-type = index("document_type")
#let document-number = index("document_number")
#let document-date = index("document_date")
#let due-date = index("due_date")
#let reference-2-type = index("document_reference_2_type")
#let reference-2-number = index("document_reference_2_number")
#let reference-2-date = index("document_reference_2_date")
#let original-currency = index("original_currency")
#let original-balance = index("original_balance")
#let other-currency = index("other_currency")
#let other-balance = index("other_balance")
#let account-pattern = regex("^[0-9]{1,8}$")
#let amount-pattern = regex("^-?[0-9]+[.][0-9]{2}$")
#let entries = rows.slice(1).map(row => {
  if row.len() != headings.len() { panic("CSV row has the wrong number of columns") }
  if row.at(subjournal) != "55" { panic("Invalid difference-change subjournal") }
  if row.at(account).match(account-pattern) == none { panic("Invalid difference-change account") }
  if row.at(account-name) == "" { panic("Difference-change account name is required") }
  if row.at(balance-level) != "1" and row.at(balance-level) != "2" and row.at(balance-level) != "3" {
    panic("Invalid difference-change balance level")
  }
  if row.at(original-currency) != "MN" and row.at(original-currency) != "US" {
    panic("Invalid difference-change reference currency")
  }
  if ((row.at(original-currency) == "MN" and row.at(other-currency) != "US") or (row.at(original-currency) == "US" and row.at(other-currency) != "MN")) {
    panic("Difference-change currencies must be opposite")
  }
  if row.at(original-balance) != "0.00" { panic("Difference-change reference balance must be zero") }
  if row.at(other-balance) == "0.00" or row.at(other-balance) == "-0.00" {
    panic("Difference-change other-currency balance must be nonzero")
  }
  for amount in (original-balance, other-balance) {
    if row.at(amount).match(amount-pattern) == none { panic("Invalid difference-change amount") }
  }
  row
})
#let dimensions(row) = {
  let level = "Nivel " + row.at(balance-level)
  let annex = if row.at(annex) == "" { "" } else {
    "Anexo " + row.at(annex-type) + " " + row.at(annex)
  }
  let reference-annex = if row.at(reference-annex) == "" { "" } else {
    "Anexo ref. " + row.at(reference-annex)
  }
  let document = if row.at(document-number) == "" { "" } else {
    "Doc. " + row.at(document-type) + " " + row.at(document-number)
  }
  let document-date = if row.at(document-date) == "" { "" } else {
    "Fecha " + row.at(document-date)
  }
  let due-date = if row.at(due-date) == "" { "" } else {
    "Vence " + row.at(due-date)
  }
  let reference-2 = if row.at(reference-2-number) == "" { "" } else {
    "Ref. 2 " + row.at(reference-2-type) + " " + row.at(reference-2-number)
  }
  let reference-2-date = if row.at(reference-2-date) == "" { "" } else {
    "Fecha ref. 2 " + row.at(reference-2-date)
  }
  (level, annex, reference-annex, document, document-date, due-date, reference-2, reference-2-date)
    .filter(item => item != "")
    .join(" · ")
}
#set document(title: "Regularización de diferencia de cambio")
#set page(paper: "a4", flipped: true, numbering: "1", margin: (x: 1cm, y: 1.2cm))
#set text(size: 8pt)
#align(center)[#text(size: 15pt, weight: "bold")[Regularización de diferencia de cambio]]
#align(center)[Mes #month · Saldos candidatos para revisión]
#align(center)[Este reporte no genera ni registra comprobantes.]
#v(8pt)
#if entries.len() == 0 {
  align(center)[No hay saldos pendientes para revisar en #month.]
} else {
  table(
    columns: (4.2fr, 1fr, 1fr),
    align: (left, right, right),
    stroke: none,
    inset: (x: 5pt, y: 4pt),
    table.header(
      repeat: true,
      [*Cuenta y dimensiones*],
      [*Saldo de referencia*],
      [*Saldo en otra moneda*],
    ),
    ..entries.map(row => (
      [#text(weight: "bold")[#row.at(account) · #row.at(account-name)] #linebreak() #text(size: 7pt)[#dimensions(row)]],
      row.at(original-currency) + " " + row.at(original-balance),
      row.at(other-currency) + " " + row.at(other-balance),
    )).flatten(),
  )
}
