#let source = sys.inputs.at("data", default: none)
#let currency = sys.inputs.at("currency", default: none)
#let bank-start = sys.inputs.at("bank-start", default: none)
#let bank-end = sys.inputs.at("bank-end", default: none)
#for (name, value) in (("data", source), ("currency", currency), ("bank-start", bank-start), ("bank-end", bank-end)) {
  if value == none or value == "" { panic("Provide --input " + name + "=...") }
}
#if currency != "MN" and currency != "US" { panic("Currency must be MN or US") }
#if bank-start > bank-end { panic("Invalid bank range") }
#let rows = csv(source)
#if rows.len() == 0 { panic("The CSV is empty") }
#let headings = rows.first()
#let index(name) = {
  let positions = headings.enumerate().filter(((i, value)) => value == name)
  if positions.len() != 1 { panic("Expected one CSV column named " + name) }
  positions.first().first()
}
#let kind = index("record_type")
#let bank = index("bank")
#let month = index("month")
#let rubric = index("rubro")
#let rubric-name = index("rubro_name")
#let source-column = index("source")
#let date = index("movement_date")
#let document-date = index("document_date")
#let statement = index("statement")
#let document-type = index("document_type")
#let document-number = index("document_number")
#let debit = index("debit")
#let credit = index("credit")
#let match-result = index("match_result")
#let amount-pattern = regex("^[0-9]+\\.[0-9]{2}$")
#let entries = rows.slice(1).map(row => {
  if row.len() != headings.len() { panic("CSV row has the wrong number of columns") }
  if row.at(kind) != "criteria" and row.at(kind) != "detail" and row.at(kind) != "subtotal" and row.at(kind) != "bank_total" {
    panic("Invalid report row type")
  }
  if row.at(kind) == "detail" {
    if row.at(bank) < bank-start or row.at(bank) > bank-end { panic("CSV row is outside the bank range") }
    if row.at(month).match(regex("^[0-9]{4}-(0[1-9]|1[0-2])$")) == none { panic("Invalid accounting month") }
    if row.at(rubric).match(regex("^[0-9]{3}$")) == none { panic("Invalid Table 16 rubric") }
    if row.at(date).match(regex("^[0-9]{4}-[0-9]{2}-[0-9]{2}$")) == none { panic("Invalid movement date") }
    if row.at(document-date) != "" and row.at(document-date).match(regex("^[0-9]{4}-[0-9]{2}-[0-9]{2}$")) == none {
      panic("Invalid document date")
    }
    for value in (row.at(debit), row.at(credit)) {
      if value.match(amount-pattern) == none { panic("Invalid amount " + value) }
    }
  }
  row
})
#let report-rows = entries.filter(row => row.at(kind) != "criteria")
#set document(title: "Pendientes de conciliación por rubro")
#set page(paper: "a4", numbering: "1", flipped: true, margin: (x: 1cm, y: 1.2cm))
#set text(size: 8pt)
#align(center)[#text(size: 14pt, weight: "bold")[Pendientes de conciliación por rubro]]
#align(center)[Moneda: #currency · Bancos: #bank-start a #bank-end · Última conciliación definitiva por banco]
#align(center)[#text(size: 8pt, weight: "bold")[PARIDAD PARCIAL: el historial no guarda rubros ni descripciones originales y no distingue cheques cancelados (012) ni regularizaciones manuales (092).]]
#v(8pt)
#if report-rows.len() == 0 {
  align(center)[No hay documentos pendientes para los filtros indicados.]
} else {
  table(
    columns: (0.45in, 0.55in, 2.1in, 0.7in, 0.7in, 1.55in, 0.8in, 0.8in, 0.75in),
    align: (left, center, left, center, center, left, right, right, center),
    stroke: none,
    inset: (x: 3pt, y: 4pt),
    table.header(repeat: true, [*Banco*], [*Mes*], [*Rubro*], [*Fecha*], [*Origen*], [*Documento*], [*Debe*], [*Haber*], [*Resultado*]),
    ..report-rows.map(row => {
      if row.at(kind) == "detail" {
        (
          row.at(bank),
          row.at(month),
          row.at(rubric) + " · " + row.at(rubric-name),
          row.at(date),
          row.at(source-column),
          row.at(document-type) + " " + row.at(document-number) +
            (if row.at(document-date) == "" { "" } else { " · Doc. " + row.at(document-date) }) +
            " · Est. " + row.at(statement),
          row.at(debit),
          row.at(credit),
          row.at(match-result),
        )
      } else {
        (
          row.at(bank),
          row.at(month),
          row.at(rubric-name),
          "",
          "",
          "Ítems: " + row.at(index("item_count")),
          row.at(debit),
          row.at(credit),
          "",
        )
      }
    }).flatten(),
  )
}
