#let source = sys.inputs.at("data", default: none)
#if source == none { panic("Provide --input data=/path/to/pending.csv") }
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
#let reference-annex = index("reference_annex")
#let document-type = index("document_type")
#let document-number = index("document_number")
#let document-date = index("document_date")
#let due-date = index("due_date")
#let reference-2-type = index("document_reference_2_type")
#let reference-2-number = index("document_reference_2_number")
#let reference-2-date = index("document_reference_2_date")
#let currency = index("currency")
#let debit = index("debit")
#let credit = index("credit")
#let balance = index("balance")
#let status = index("status")
#let amount-pattern = regex("^-?[0-9]+\\.[0-9]{2}$")
#let entries = rows.slice(1).map(row => {
  if row.len() != headings.len() { panic("CSV row has the wrong number of columns") }
  for value in (row.at(account), row.at(name), row.at(currency)) {
    if value == "" { panic("CSV row has an empty account, name or currency") }
  }
  if row.at(status) != "pending" and row.at(status) != "cancelled" {
    panic("Invalid document status " + row.at(status))
  }
  for value in (row.at(debit), row.at(credit), row.at(balance)) {
    if value.match(amount-pattern) == none { panic("Invalid amount " + value) }
  }
  row
})
#set document(title: "Documentos pendientes")
#set page(paper: "a4", numbering: "1", flipped: true, margin: (x: 1.1cm, y: 1.4cm))
#set text(size: 6.5pt)
#align(center)[#text(size: 14pt, weight: "bold")[Documentos pendientes]]
#align(center)[Fecha de saldo: #cutoff]
#v(6pt)
#if entries.len() == 0 {
  align(center)[No hay documentos para los filtros indicados.]
} else {
  table(
    columns: (1.35in, 0.65in, 0.7in, 1.1in, 0.68in, 0.68in, 1.1in, 0.7in, 0.4in, 0.75in, 0.75in, 0.75in, 0.65in),
    align: (left, left, left, left, center, center, left, center, center, right, right, right, center),
    stroke: none,
    inset: (x: 2pt, y: 3pt),
    table.header(
      repeat: true,
      [*Cuenta*], [*Anexo*], [*Anexo ref.*], [*Documento*], [*Fecha*], [*Vence*], [*Ref. 2*], [*Fecha ref. 2*], [*Moneda*], [*Debe*], [*Haber*], [*Saldo*], [*Estado*],
    ),
    ..entries.map(row => (
      [#text(weight: "bold")[#row.at(account)]\ #text(size: 5.5pt)[#row.at(name)]],
      [#row.at(annex-type)/#row.at(annex)],
      row.at(reference-annex),
      [#row.at(document-type) #row.at(document-number)],
      row.at(document-date),
      row.at(due-date),
      [#row.at(reference-2-type) #row.at(reference-2-number)],
      row.at(reference-2-date),
      row.at(currency),
      row.at(debit),
      row.at(credit),
      row.at(balance),
      if row.at(status) == "pending" { "Pendiente" } else { "Cancelado" },
    )).flatten(),
  )
}
