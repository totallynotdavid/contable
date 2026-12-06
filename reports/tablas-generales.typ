#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/general-tables.csv") }
#let rows = csv(source)
#if rows.len() == 0 { panic("The CSV is empty") }
#let headings = rows.first()
#let expected = ("table", "code", "name")
#if headings.len() != expected.len() or headings.zip(expected).any(((actual, expected)) => actual != expected) {
  panic("CSV columns do not match the general-table report")
}
#let entries = rows.slice(1).map(row => {
  if row.len() != headings.len() { panic("CSV row has the wrong number of columns") }
  row
})
#set document(title: "Tablas generales")
#set page(paper: "a4", numbering: "1", margin: (x: 1.5cm, y: 1.2cm))
#set text(size: 9pt)
#align(center)[#text(size: 15pt, weight: "bold")[Tablas generales]]
#v(8pt)
#if entries.len() == 0 {
  align(center)[No hay registros activos en la selección.]
} else {
  table(
    columns: (0.9in, 1.1in, 1fr),
    align: (left, left, left),
    stroke: none,
    inset: (x: 4pt, y: 3pt),
    table.header(repeat: true, [*Tabla*], [*Clave*], [*Descripción*]),
    ..entries
      .map(row => (row.at(0), row.at(1), row.at(2).replace(regex(" +"), " ")))
      .flatten(),
  )
}
#v(6pt)
#text(size: 7pt)[Trabajo parcial: se listan los registros activos del CSV en orden de origen; la paridad del formato de pantalla, impresión y texto con CONCAR no se ha verificado.]
