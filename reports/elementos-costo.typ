#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/workpaper.csv") }
#let currency = sys.inputs.at("currency", default: none)
#let account-start = sys.inputs.at("account-start", default: none)
#let account-end = sys.inputs.at("account-end", default: none)
#let page-break = sys.inputs.at("page-break", default: none)
#if currency != "MN" and currency != "US" { panic("Currency must be MN or US") }
#if account-start == none or account-end == none { panic("Select an account range") }
#if page-break != "S" and page-break != "N" { panic("Page break must be S or N") }
#let selection = (account-start, account-end, page-break)
#let rows = csv(source)
#if rows.len() < 2 { panic("The CSV needs a header and criteria row") }
#let headings = rows.first()
#let expected = (
  "record_type", "currency", "account", "account_name", "cost_center", "cost_center_name",
  "debit_destination", "credit_destination", "movement_debit", "movement_credit", "balance_debit",
  "balance_credit", "scope", "filter_account_start", "filter_account_end", "filter_page_break",
)
#if headings.len() != expected.len() or headings.zip(expected).any(((actual, expected)) => actual != expected) {
  panic("CSV columns do not match the Elementos Costo report")
}
#let criteria = rows.at(1)
#if criteria.len() != headings.len() or criteria.at(0) != "criteria" or criteria.at(1) != currency or criteria.at(12) != "partial" {
  panic("The Elementos Costo criteria row is missing")
}
#if criteria.slice(13) != selection { panic("CSV contains a different account selection") }
#let amount-pattern = regex("^-?[0-9]+[.][0-9]{2}$")
#let entries = rows.slice(2).map(row => {
  if row.len() != headings.len() { panic("CSV row has the wrong number of columns") }
  if row.at(0) != "detail" and row.at(0) != "account_total" { panic("Invalid Elementos Costo record type") }
  if row.at(1) != currency or row.at(12) != "partial" { panic("Elementos Costo row has invalid currency or scope") }
  for amount in row.slice(8, 12) {
    if amount.match(amount-pattern) == none { panic("Invalid Elementos Costo amount " + amount) }
  }
  if row.at(0) == "detail" and (row.at(2) == "" or row.at(3) == "" or row.at(4) == "" or row.at(5) == "") {
    panic("Detail rows need account and cost-center codes and names")
  }
  row
})
#let account-totals = entries.filter(row => row.at(0) == "account_total")
#set document(title: "Elementos de costo por cuenta")
#set page(paper: "a4", flipped: true, numbering: "1", margin: (x: 0.8cm, y: 0.8cm))
#set text(size: 9pt)
#align(center)[#text(size: 15pt, weight: "bold")[Elementos de costo · Cuentas amarradas a centro de costo]]
#align(center)[Moneda: #currency · Cuentas: #account-start–#account-end · Salto de página por cuenta: #page-break]
#v(8pt)
#if account-totals.len() == 0 {
  align(center)[No hay movimientos para las cuentas seleccionadas.]
} else {
  for (index, total) in account-totals.enumerate() {
    if index > 0 and page-break == "S" { pagebreak() }
    if index > 0 and page-break == "N" { v(8pt) }
    let details = entries.filter(row => row.at(0) == "detail" and row.at(2) == total.at(2))
    text(size: 11pt, weight: "bold")[Cuenta #total.at(2) · #total.at(3)]
    text(size: 8pt)[Destino debe: #if total.at(6) == "" { "–" } else { total.at(6) } · Destino haber: #if total.at(7) == "" { "–" } else { total.at(7) }]
    table(
      columns: (0.7fr, 1.5fr, 0.8fr, 0.8fr, 0.8fr, 0.8fr),
      align: (left, left, right, right, right, right),
      stroke: none,
      inset: (x: 3pt, y: 2pt),
      table.header(repeat: true,
        [*Centro*], [*Nombre del centro*], [*Mov. debe*], [*Mov. haber*], [*Saldo debe*], [*Saldo haber*],
      ),
      ..details.map(row => (row.at(4), row.at(5), row.at(8), row.at(9), row.at(10), row.at(11))).flatten(),
      table.hline(),
      [*Total cuenta*], [], [*#total.at(8)*], [*#total.at(9)*], [*#total.at(10)*], [*#total.at(11)*],
    )
  }
}
#v(8pt)
#text(size: 8pt)[Trabajo parcial: se acumulan los movimientos presentes en el CSV por cuenta y centro, y se ordenan por las cuentas de destino configuradas. El periodo, el orden exacto de CONCAR y la presentación original no se han verificado.]
