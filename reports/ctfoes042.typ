#let source = sys.inputs.at("data", default: none)
#if source == none { panic("Provide --input data=/path/to/ctfoes042-detail.csv") }
#let data = csv(source)
#if data.len() == 0 { panic("The CTFOES042 CSV has no header") }
#let expected = (
  "record_type", "bank", "account_number", "statement", "currency",
  "start_date", "end_date", "opening_balance", "charges", "credits",
  "final_balance", "creation_user", "creation_date", "origin", "item",
  "date", "reference", "document_type", "document_number", "charge",
  "credit", "running_balance", "parity_status",
)
#if data.first().len() != expected.len() or data.first().zip(expected).any(((actual, expected)) => actual != expected) {
  panic("CTFOES042 columns do not match the report contract")
}
#let rows = data.slice(1)
#let amount-pattern = regex("^-?[0-9]+[.][0-9]{2}$")
#let date-pattern = regex("^[0-9]{4}-(0[1-9]|1[0-2])-(0[1-9]|[12][0-9]|3[01])$")
#let statements = ()
#let movements = ()
#for row in rows {
  if row.len() != expected.len() or row.at(22) != "partial" {
    panic("CTFOES042 row has invalid shape or parity status")
  }
  if row.at(0) == "statement" {
    if row.at(1) == "" or row.at(3).match(regex("^[0-9]{6}$")) == none {
      panic("Invalid CTFOES042 statement header")
    }
    if row.at(4) != "MN" and row.at(4) != "US" { panic("Invalid statement currency") }
    for value in (row.at(5), row.at(6)) {
      if value.match(date-pattern) == none { panic("Invalid statement date " + value) }
    }
    for value in (row.at(7), row.at(8), row.at(9), row.at(10)) {
      if value.match(amount-pattern) == none { panic("Invalid statement amount " + value) }
    }
    statements.push(row)
  } else if row.at(0) == "movement" {
    if row.at(1) == "" or row.at(3).match(regex("^[0-9]{6}$")) == none {
      panic("Invalid CTFOES042 movement key")
    }
    if row.at(14).match(regex("^[0-9]+$")) == none or row.at(15).match(date-pattern) == none {
      panic("Invalid CTFOES042 movement item or date")
    }
    for value in (row.at(19), row.at(20), row.at(21)) {
      if value.match(amount-pattern) == none { panic("Invalid movement amount " + value) }
    }
    movements.push(row)
  } else {
    panic("Invalid CTFOES042 record type " + row.at(0))
  }
}
#if statements.len() != 1 { panic("CTFOES042 requires exactly one statement row") }
#let statement = statements.first()
#set document(title: "Detalle de estado de cuenta · CTFOES042")
#set page(paper: "a4", flipped: true, numbering: "1", margin: (x: 0.8cm, y: 1.0cm))
#set text(size: 8pt)
#align(center)[#text(size: 14pt, weight: "bold")[Detalle de estado de cuenta · CTFOES042]]
#align(center)[Banco #statement.at(1) · Cuenta #statement.at(2) · Estado #statement.at(3) · Moneda #statement.at(4)]
#align(center)[Período: #statement.at(5) – #statement.at(6)]
#v(5pt)
#table(
  columns: (1fr, 1fr, 1fr, 1fr),
  align: (left, left, left, left),
  stroke: none,
  inset: (x: 3pt, y: 2pt),
  [*Saldo anterior*], [*Monto cargo*], [*Monto abono*], [*Saldo final*],
  [#statement.at(7)], [#statement.at(8)], [#statement.at(9)], [#statement.at(10)],
)
#v(4pt)
#text(size: 7pt)[Usuario creación: #if statement.at(11) == "" { "No disponible en CSV" } else { statement.at(11) } · Fecha creación: #if statement.at(12) == "" { "No disponible en CSV" } else { statement.at(12) } · Origen: #if statement.at(13) == "" { "No disponible en CSV" } else { statement.at(13) }]
#v(4pt)
#text(size: 7pt, weight: "bold")[Aviso: la información de creación y la paridad de presentación con CONCAR no están verificadas.]
#v(5pt)
#if movements.len() == 0 {
  align(center)[No hay movimientos para el estado de cuenta seleccionado.]
} else {
  table(
    columns: (0.42in, 0.8in, 2fr, 0.55in, 0.8in, 0.9in, 0.9in, 0.95in),
    align: (center, center, left, center, left, right, right, right),
    stroke: none,
    inset: (x: 3pt, y: 2pt),
    table.header(repeat: true,
      [*Ítem*], [*Fecha*], [*Referencia*], [*Tipo*], [*Número*],
      [*Monto cargo (-)*], [*Monto abono (+)*], [*Saldo*],
    ),
    ..movements.map(row => (
      row.at(14), row.at(15), row.at(16), row.at(17), row.at(18),
      row.at(19), row.at(20), row.at(21),
    )).flatten(),
  )
}
