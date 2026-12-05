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
#let reference-currency = index("reference_currency")
#let reference-balance = index("reference_balance")
#let other-currency = index("other_currency")
#let current-balance = index("current_balance")
#let rate-type = index("rate_type")
#let closing-rate = index("closing_rate")
#let target-balance = index("target_balance")
#let adjustment = index("adjustment")
#let gain-account = index("gain_account")
#let loss-account = index("loss_account")
#let account-pattern = regex("^[0-9]{1,8}$")
#let amount-pattern = regex("^-?[0-9]+[.][0-9]{2}$")
#let rate-pattern = regex("^[0-9]+([.][0-9]{1,7})?$")
#let zero-rate-pattern = regex("^0+([.]0{1,7})?$")
#let entries = rows.slice(1).map(row => {
  if row.len() != headings.len() { panic("CSV row has the wrong number of columns") }
  if row.at(account).match(account-pattern) == none { panic("Invalid FASB52 account") }
  if row.at(account-name) == "" { panic("FASB52 account name is required") }
  if row.at(balance-level) != "1" and row.at(balance-level) != "2" and row.at(balance-level) != "3" {
    panic("Invalid FASB52 balance level")
  }
  if row.at(reference-currency) != "MN" and row.at(reference-currency) != "US" {
    panic("Invalid FASB52 reference currency")
  }
  if ((row.at(reference-currency) == "MN" and row.at(other-currency) != "US") or (row.at(reference-currency) == "US" and row.at(other-currency) != "MN")) {
    panic("FASB52 currencies must be opposite")
  }
  if row.at(rate-type) != "M" and row.at(rate-type) != "V" {
    panic("Invalid FASB52 rate type")
  }
  if row.at(closing-rate).match(rate-pattern) == none or row.at(closing-rate).match(zero-rate-pattern) != none {
    panic("Invalid FASB52 closing rate")
  }
  for amount in (reference-balance, current-balance, target-balance, adjustment) {
    if row.at(amount).match(amount-pattern) == none { panic("Invalid FASB52 amount") }
  }
  if (row.at(gain-account).match(account-pattern) == none or row.at(loss-account).match(account-pattern) == none) {
    panic("Invalid FASB52 gain or loss account")
  }
  row
})
#let dimensions(row) = {
  let annex = if row.at(annex) == "" { "" } else {
    "Anexo " + row.at(annex-type) + " " + row.at(annex)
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
  let reference = if row.at(reference-annex) == "" { "" } else {
    "Anexo ref. " + row.at(reference-annex)
  }
  ("Nivel " + row.at(balance-level), annex, document, document-date, due-date, reference)
    .filter(item => item != "")
    .join(" · ")
}
#set document(title: "Ajuste Diferencia de Cambio FASB52")
#set page(paper: "a4", flipped: true, numbering: "1", margin: (x: 1cm, y: 1.2cm))
#set text(size: 7pt)
#align(center)[#text(size: 15pt, weight: "bold")[Ajuste Diferencia de Cambio FASB52]]
#align(center)[Mes #month · Candidatos de cálculo para revisión]
#align(center)[Los importes no registran un comprobante contable.]
#v(8pt)
#if entries.len() == 0 {
  align(center)[No hay ajustes que revisar para #month.]
} else {
  table(
    columns: (2.2fr, 1fr, 1fr, 0.85fr, 1fr, 1fr, 1.2fr),
    align: (left, right, right, left, right, right, left),
    stroke: none,
    inset: (x: 4pt, y: 4pt),
    table.header(
      repeat: true,
      [*Cuenta y dimensiones*],
      [*Saldo ref.*],
      [*Saldo actual*],
      [*Tipo / UZ*],
      [*Saldo objetivo*],
      [*Ajuste*],
      [*Cuentas G/P*],
    ),
    ..entries.map(row => (
      [#text(weight: "bold")[#row.at(account)] · #row.at(account-name) #linebreak() #text(size: 6pt)[#dimensions(row)]],
      row.at(reference-currency) + " " + row.at(reference-balance),
      row.at(other-currency) + " " + row.at(current-balance),
      row.at(rate-type) + " / " + row.at(closing-rate),
      row.at(other-currency) + " " + row.at(target-balance),
      row.at(other-currency) + " " + row.at(adjustment),
      "G " + row.at(gain-account) + " / P " + row.at(loss-account),
    )).flatten(),
  )
}
