#let source = sys.inputs.at("data", default: none)
#if source == none { panic("Provide --input data=/path/to/ctfoes041-statements.csv") }
#let data = csv(source)
#if data.len() == 0 { panic("The CTFOES041 CSV has no header") }
#let expected = (
  "bank", "statement", "currency", "start_date", "end_date",
  "opening_balance", "charges", "credits", "grid_balance",
  "accounting_period", "parity_status",
)
#if data.first().len() != expected.len() or data.first().zip(expected).any(((actual, expected)) => actual != expected) {
  panic("CTFOES041 columns do not match the report contract")
}
#let rows = data.slice(1)
#for row in rows {
  if row.len() != expected.len() or row.at(10) != "partial" {
    panic("Invalid CTFOES041 statement row")
  }
}
#set document(title: "Consulta de estado de cuenta · CTFOES041")
#set page(paper: "a4", flipped: true, numbering: "1", margin: (x: 0.8cm, y: 1.0cm))
#set text(size: 8pt)
#align(center)[#text(size: 13pt, weight: "bold")[Consulta de estado de cuenta · CTFOES041]]
#v(3pt)
#if rows.len() > 0 {
  text(size: 8pt)[Banco: #rows.first().at(0) · Periodo: #rows.first().at(9)]
}
#v(3pt)
#text(size: 7pt, weight: "bold")[Aviso: las fuentes recuperadas discrepan sobre el filtro y el saldo; la comparación con datos CONCAR poblados sigue pendiente.]
#v(5pt)
#if rows.len() == 0 {
  align(center)[No existen registros para el periodo ingresado.]
} else {
  table(
    columns: (0.55in, 0.62in, 0.42in, 0.82in, 0.82in, 0.9in, 0.9in, 0.9in, 0.95in),
    align: (center, center, center, center, center, right, right, right, right),
    stroke: none,
    inset: (x: 3pt, y: 3pt),
    table.header(repeat: true,
      [*Banco*], [*Número*], [*Moneda*], [*Fecha inicio*], [*Fecha fin*],
      [*Saldo inicial*], [*Cargos*], [*Abonos*], [*Saldo final*],
    ),
    ..rows.map(row => (row.at(0), row.at(1), row.at(2), row.at(3), row.at(4), row.at(5), row.at(6), row.at(7), row.at(8))).flatten(),
  )
}
