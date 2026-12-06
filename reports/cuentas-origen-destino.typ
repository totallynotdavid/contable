#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/workpaper.csv") }
#let currency = sys.inputs.at("currency", default: none)
#let account-start = sys.inputs.at("account-start", default: none)
#let account-end = sys.inputs.at("account-end", default: none)
#if currency != "MN" and currency != "US" { panic("Currency must be MN or US") }
#if account-start == none or account-end == none { panic("Select an account range") }
#if account-start > account-end { panic("Account range start exceeds end") }
#let selection = (currency, account-start, account-end)
#let rows = csv(source)
#if rows.len() < 2 { panic("The CSV needs a header and criteria row") }
#let headings = rows.first()
#let expected = (
  "record_type", "currency", "source_account", "source_name", "destination_side",
  "destination_account", "destination_name", "scope", "filter_currency",
  "filter_account_start", "filter_account_end",
)
#if headings.len() != expected.len() or headings.zip(expected).any(((actual, expected)) => actual != expected) {
  panic("CSV columns do not match the accounts-origin-destination report")
}
#let criteria = rows.at(1)
#if criteria.len() != headings.len() or criteria.at(0) != "criteria" or criteria.at(7) != "partial" {
  panic("The accounts-origin-destination criteria row is missing")
}
#if (criteria.at(8), criteria.at(9), criteria.at(10)) != selection {
  panic("CSV contains a different account selection")
}
#let entries = rows.slice(2).map(row => {
  if row.len() != headings.len() { panic("CSV row has the wrong number of columns") }
  if row.at(0) != "mapping" and row.at(0) != "unmapped" { panic("Invalid mapping record type") }
  if row.at(1) != currency or row.at(7) != "partial" { panic("CSV contains a different currency or scope") }
  if row.at(2) < account-start or row.at(2) > account-end { panic("Source account is outside the selected range") }
  if row.at(3) == "" { panic("Source account name is required") }
  if row.at(0) == "mapping" and (row.at(4) == "" or row.at(5) == "" or row.at(6) == "") {
    panic("Mapped rows need a side and destination account and name")
  }
  row
})
#set document(title: "Cuentas de origen y destino")
#set page(paper: "a4", numbering: "1", margin: (x: 1.5cm, y: 1.5cm))
#set text(size: 10pt)
#align(center)[#text(size: 14pt, weight: "bold")[Cuentas de origen y destino]]
#align(center)[Moneda: #currency · Cuenta inicial: #account-start · Cuenta final: #account-end]
#v(10pt)
#if entries.len() == 0 {
  align(center)[No hay cuentas de origen con destino en el rango seleccionado.]
} else {
  table(
    columns: (0.7fr, 1.5fr, 0.55fr, 0.7fr, 1.5fr),
    align: (left, left, center, left, left),
    stroke: none,
    inset: (x: 4pt, y: 3pt),
    table.header(repeat: true, [*Cuenta origen*], [*Nombre*], [*Lado*], [*Cuenta destino*], [*Nombre*]),
    ..entries.map(row => (
      row.at(2), row.at(3), if row.at(0) == "unmapped" { "—" } else { row.at(4) },
      if row.at(0) == "unmapped" { "Sin destino" } else { row.at(5) },
      if row.at(0) == "unmapped" { "—" } else { row.at(6) },
    )).flatten(),
  )
}
#v(6pt)
#text(size: 7pt)[Trabajo parcial: el reporte lista los destinos fijos del plan de cuentas. No calcula importes ni destinos generados por la tabla de transferencias; la moneda solo identifica la selección legacy.]
