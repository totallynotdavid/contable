#let source = sys.inputs.at("data", default: none)
#let period = sys.inputs.at("period", default: none)
#if source == none { panic("Provide --input data=/path/to/afpnet-period.csv") }
#if period == none { panic("Provide --input period=YYYYMM") }
#if period.match(regex("^[0-9]{6}$")) == none { panic("Period must be YYYYMM") }
#let period-month = int(period.slice(4, 6))
#if period-month < 1 or period-month > 12 { panic("Period month must be between 01 and 12") }
#let rows = csv(source)
#if rows.len() == 0 { panic("The CSV is empty") }
#let headings = rows.first()
#let expected = (
  "period", "employee_code", "afp", "cuspp", "document_type",
  "document_number", "paternal_surname", "maternal_surname", "names",
  "remuneration", "voluntary_with_pension", "voluntary_without_pension",
  "employer_contribution",
)
#if (
  headings.len() != expected.len() or
    headings.zip(expected).any(((actual, wanted)) => actual != wanted)
) {
  panic("Unexpected AFP Net CSV columns")
}
#let columns = headings.enumerate().map(
  ((index, name)) => (name: name, index: index)
)
#let index(name) = columns.filter(item => item.name == name).first().index
#let amount-pattern = regex("^[0-9]+\\.[0-9]{2}$")
#let records = rows.slice(1)
#let record-label = if records.len() == 1 { "registro" } else { "registros" }
#for (row-number, row) in records.enumerate() {
  if row.len() != headings.len() { panic("CSV row has the wrong number of columns") }
  if row.at(index("period")) != period { panic("CSV row is outside the selected period") }
  for field in (
    "remuneration",
    "voluntary_with_pension",
    "voluntary_without_pension",
    "employer_contribution",
  ) {
    if row.at(index(field)).match(amount-pattern) == none {
      panic("Invalid amount in " + field + " on row " + str(row-number + 2))
    }
  }
}

#set page(paper: "a4", flipped: true, margin: (x: 0.8cm, y: 0.8cm))
#set text(size: 7pt)
#set par(leading: 0.55em)
#align(center)[
  #text(size: 14pt, weight: "bold")[CTCUAFP01 · AFP Net Independientes]
  #linebreak()
  #text(size: 10pt)[Periodo #period · #records.len() #record-label]
]
#v(8pt)
#if records.len() == 0 {
  align(center)[No hay registros para el periodo seleccionado.]
} else {
  table(
    columns: (
      0.65in, 0.35in, 0.7in, 0.25in, 0.8in, 1fr, 0.72in, 0.72in, 0.72in, 0.72in,
    ),
    align: (left, left, left, center, left, left, right, right, right, right),
    inset: (x: 3pt, y: 2pt),
    stroke: none,
    table.header(
      repeat: true,
      [*Código*], [*AFP*], [*CUSPP*], [*Tipo*], [*Documento*], [*Prestador*],
      [*Remuneración*], [*Voluntario con pensión*], [*Voluntario sin pensión*],
      [*Aporte empleador*],
    ),
    ..records.map(row => (
      row.at(index("employee_code")),
      row.at(index("afp")),
      row.at(index("cuspp")),
      row.at(index("document_type")),
      row.at(index("document_number")),
      row.at(index("paternal_surname")) + " " +
        row.at(index("maternal_surname")) + " " + row.at(index("names")),
      row.at(index("remuneration")),
      row.at(index("voluntary_with_pension")),
      row.at(index("voluntary_without_pension")),
      row.at(index("employer_contribution")),
    )).flatten(),
  )
}
#v(8pt)
#text(size: 7pt, style: "italic")[Reporte de revisión de Contable. La paridad con la hoja Excel de CONCAR no está verificada.]
