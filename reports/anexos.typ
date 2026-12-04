#let source = sys.inputs.at("data", default: none)
#if source == none { panic("Provide --input data=/path/to/anexos.csv") }

#let rows = csv(source)
#if rows.len() == 0 { panic("The annex CSV is empty") }
#let headings = rows.first()
#let required = ("type", "code", "name", "reference", "ruc", "currency", "status")
#let index(name) = {
  let positions = headings.enumerate().filter(((i, value)) => value == name)
  if positions.len() != 1 {
    panic("Expected one CSV column named " + name)
  }
  positions.first().first()
}
#for heading in headings {
  if required.contains(heading) or heading == "row" or heading.match(regex("^legacy_.+")) != none {
  } else {
    panic("Unexpected annex CSV column " + heading)
  }
}
#let type = index("type")
#let code = index("code")
#let name = index("name")
#let reference = index("reference")
#let ruc = index("ruc")
#let currency = index("currency")
#let status = index("status")
#let entries = rows.slice(1).map(row => {
  if row.len() != headings.len() { panic("CSV row has the wrong number of columns") }
  let row-currency = row.at(currency)
  if row-currency.match(regex("^(MN|US|-)?$")) == none {
    panic("Invalid annex currency " + row-currency)
  }
  let row-status = row.at(status)
  if row-status.match(regex("^(V|A)$")) == none {
    panic("Invalid annex status " + row-status)
  }
  row
})
#let display-currency(value) = if value == "" { "-" } else { value }

#set document(title: "Reporte de anexos")
#set page(paper: "a4", numbering: "1", flipped: true, margin: (x: 1.2cm, y: 1.5cm))
#set text(size: 8pt)
#align(center)[#text(size: 15pt, weight: "bold")[Reporte de anexos]]
#v(8pt)
#if entries.len() == 0 {
  align(center)[No hay anexos para mostrar.]
} else {
  table(
    columns: (0.55in, 1.2in, 2fr, 2.5fr, 1.4in, 0.7in, 0.7in),
    align: (center, left, left, left, left, center, center),
    stroke: none,
    inset: (x: 4pt, y: 3pt),
    table.header(
      repeat: true,
      [*Tipo*], [*Código*], [*Nombre*], [*Referencia*], [*RUC*], [*Moneda*], [*Estado*],
    ),
    ..entries.map(row => (
      row.at(type),
      row.at(code),
      row.at(name),
      row.at(reference),
      row.at(ruc),
      display-currency(row.at(currency)),
      row.at(status),
    )).flatten(),
  )
}
