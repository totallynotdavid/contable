#let source = sys.inputs.at("data", default: none)
#if source == none { panic("Provide --input data=/path/to/ctfoes02-issues.csv") }
#let rows = csv(source)
#if rows.len() == 0 { panic("The issue CSV is empty") }
#let expected = ("code", "source_column", "source_row", "description")
#if rows.first().len() != expected.len() or rows.first().zip(expected).any(((actual, expected)) => actual != expected) {
  panic("CTFOES02 issue columns do not match the report contract")
}
#let issues = rows.slice(1)
#for row in issues {
  if row.len() != expected.len() { panic("CTFOES02 issue row has the wrong number of columns") }
}
#set document(title: "Inconsistencias de carga de estado de cuenta · CTFOES02")
#set page(paper: "a4", flipped: true, numbering: "1", margin: (x: 1.0cm, y: 1.2cm))
#set text(size: 8pt)
#align(center)[#text(size: 14pt, weight: "bold")[Inconsistencias de carga de estado de cuenta · CTFOES02]]
#v(4pt)
#text(size: 7pt)[La validación de libro conserva las columnas y filas de las celdas CTFESC. La validación de CSV identifica columnas y registros del archivo normalizado.]
#v(3pt)
#text(size: 7pt, weight: "bold")[Aviso: la paridad de cálculos, presentación y persistencia SQL con CONCAR no está verificada.]
#v(6pt)
#if issues.len() == 0 {
  align(center)[No se encontraron inconsistencias de importación.]
} else {
  table(
    columns: (0.55in, 1.15in, 0.7in, 1fr),
    align: (center, left, center, left),
    stroke: none,
    inset: (x: 3pt, y: 3pt),
    table.header(repeat: true,
      [*Código*], [*Columna*], [*Fila*], [*Descripción*],
    ),
    ..issues.map(row => (row.at(0), row.at(1), row.at(2), row.at(3))).flatten(),
  )
}
