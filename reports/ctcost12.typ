#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/ctcost12.csv") }
#let month = sys.inputs.at("month", default: none)
#let currency = sys.inputs.at("currency", default: none)
#let account-start = sys.inputs.at("account-start", default: none)
#let account-end = sys.inputs.at("account-end", default: none)
#if month == none or month.len() != 7 { panic("Select a YYYY-MM month") }
#if currency != "MN" and currency != "US" { panic("Currency must be MN or US") }
#if account-start == none or account-end == none { panic("Select an account range") }
#if account-start > account-end { panic("Account range start exceeds end") }
#let rows = csv(source)
#if rows.len() < 3 { panic("The CSV needs a header, criteria row, and grand total") }
#let expected = (
  "record_type", "parity", "month", "currency", "account_start", "account_end",
  "source_account", "source_name", "destination_account", "destination_name",
  "debit", "credit", "net", "scope",
)
#if rows.first().len() != expected.len() or rows.first().zip(expected).any(((actual, expected)) => actual != expected) {
  panic("CSV columns do not match CTCOST12")
}
#let criteria = rows.at(1)
#if criteria.len() != expected.len() or criteria.at(0) != "criteria" or criteria.at(1) != "partial" {
  panic("The CTCOST12 criteria row is missing")
}
#if (criteria.at(2), criteria.at(3), criteria.at(4), criteria.at(5)) != (month, currency, account-start, account-end) {
  panic("CSV contains a different CTCOST12 selection")
}
#let entries = rows.slice(2).map(row => {
  if row.len() != expected.len() { panic("CSV row has the wrong number of columns") }
  if row.at(1) != "partial" or row.at(13) != "partial" { panic("CTCOST12 rows must mark parity partial") }
  if row.at(0) != "detail" and row.at(0) != "source_total" and row.at(0) != "grand_total" {
    panic("Invalid CTCOST12 record type")
  }
  if row.at(0) == "detail" and (row.at(6) == "" or row.at(8) == "") {
    panic("CTCOST12 detail rows need source and destination accounts")
  }
  row
})
#let details = entries.filter(row => row.at(0) == "detail")
#if entries.last().at(0) != "grand_total" { panic("CTCOST12 grand total is missing") }

#set document(title: "Cuentas de origen y destino · CTCOST12")
#set page(paper: "a4", landscape: true, numbering: "1", margin: (x: 1.5cm, y: 1.5cm))
#set text(size: 9pt)
#align(center)[#text(size: 14pt, weight: "bold")[Cuentas de origen y destino]]
#align(center)[Mes: #month · Moneda: #currency · Cuenta inicial: #account-start · Cuenta final: #account-end]
#v(10pt)
#if details.len() == 0 {
  align(center)[No se encontraron movimientos de origen y destino para esta selección.]
} else {
  table(
    columns: (0.7fr, 1.2fr, 0.7fr, 1.2fr, 0.8fr, 0.8fr, 0.8fr),
    align: (left, left, left, left, right, right, right),
    stroke: none,
    inset: (x: 4pt, y: 3pt),
    table.header(repeat: true,
      [*Origen*], [*Nombre*], [*Destino*], [*Nombre*], [*Cargos*], [*Abonos*], [*Neto*],
    ),
    ..entries.map(row => {
      let total = row.at(0) != "detail"
      let destination = if row.at(0) == "source_total" { "Total origen" }
        else if row.at(0) == "grand_total" { "Total general" }
        else { row.at(8) }
      let destination-name = if total { "" } else { row.at(9) }
      let display = value => if total { strong(value) } else { value }
      (
        display(row.at(6)), display(row.at(7)), display(destination), display(destination-name),
        display(row.at(10)), display(row.at(11)), display(row.at(12)),
      )
    }).flatten(),
  )
}
#v(6pt)
#text(size: 7pt)[Paridad parcial: el informe agrupa las partidas de destino por cuenta de origen y destino. La selección y presentación exactas de CONCAR y la comparación con datos legacy poblados siguen pendientes.]
