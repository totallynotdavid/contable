#let source = sys.inputs.at("data", default: none)
#if source == none { panic("Provide --input data=/path/to/ctfoes03-preview.csv") }
#let data = csv(source)
#if data.len() < 2 { panic("The CTFOES03 preview has no movement rows") }
#let expected = ("item", "source_row", "date", "reference", "document_type", "document_number", "charge", "credit", "opening_balance", "running_balance", "bank", "format", "source_account_number", "parity_status")
#if data.first().len() != expected.len() or data.first().zip(expected).any(((actual, expected)) => actual != expected) {
  panic("CTFOES03 preview columns do not match the report contract")
}
#let rows = data.slice(1)
#for row in rows {
  if row.len() != expected.len() or row.at(13) != "partial" { panic("Invalid CTFOES03 preview row") }
}
#set document(title: "Consulta preliminar de estado de cuenta · CTFOES03")
#set page(paper: "a4", flipped: true, numbering: "1", margin: (x: 0.7cm, y: 1.0cm))
#set text(size: 7pt)
#align(center)[#text(size: 13pt, weight: "bold")[Consulta preliminar de estado de cuenta · CTFOES03]]
#v(3pt)
#text(size: 8pt)[Banco: #rows.first().at(10) · Modelo: #rows.first().at(11) · Cuenta: #rows.first().at(12)]
#text(size: 8pt)[Saldo inicial: #rows.first().at(8) · Saldo final: #rows.last().at(9)]
#v(3pt)
#text(size: 7pt, weight: "bold")[Aviso: la paridad de selección y presentación con CONCAR no está verificada.]
#v(5pt)
#table(
  columns: (0.42in, 0.56in, 0.72in, 1.45in, 0.5in, 0.62in, 0.68in, 0.68in, 0.76in),
  align: (center, center, center, left, center, center, right, right, right),
  stroke: none,
  inset: (x: 3pt, y: 2.5pt),
  table.header(repeat: true,
    [*Ítem*], [*Fila*], [*Fecha*], [*Referencia*], [*Tipo*], [*Número*], [*Cargo*], [*Abono*], [*Saldo*],
  ),
  ..rows.map(row => (row.at(0), row.at(1), row.at(2), row.at(3), row.at(4), row.at(5), row.at(6), row.at(7), row.at(9))).flatten(),
)
