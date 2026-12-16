#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/ctbala07.csv") }
#let rows = csv(source)
#if rows.len() < 2 { panic("CTBALA07 CSV needs a header and criteria row") }
#let headings = rows.first()
#let expected = (
  "record_type", "parity", "month", "currency", "mode", "include_order_accounts",
  "class", "subaccount", "subaccount_name", "major", "account", "account_currency",
  "account_name", "level_marker", "opening_balance", "debit", "credit", "debit_balance", "credit_balance",
  "transfer_debit", "transfer_credit", "investment_debit", "investment_credit",
  "result_debit", "result_credit", "result_format",
)
#if headings.len() != expected.len() or headings.zip(expected).any(((actual, expected)) => actual != expected) {
  panic("CSV columns do not match the CTBALA07 contract")
}
#let data-rows = rows.slice(1)
#let criteria-rows = data-rows.filter(row => row.at(0) == "criteria")
#if criteria-rows.len() != 1 or data-rows.first().at(0) != "criteria" {
  panic("CTBALA07 needs one leading criteria row")
}
#let criteria = criteria-rows.first()
#if criteria.len() != expected.len() or criteria.at(1) != "partial" {
  panic("CTBALA07 criteria row is malformed or lacks its partial marker")
}
#let form-columns = sys.inputs.at("columns", default: "132")
#if form-columns not in ("80", "132") { panic("columns must be 80 or 132") }
#if criteria.at(2).match(regex("^[0-9]{4}-(0[1-9]|1[0-2])$")) == none or criteria.at(3) not in ("MN", "US") or criteria.at(4) not in ("mensual", "acumulado") or criteria.at(5) not in ("true", "false") or criteria.at(25) not in ("funcion", "naturaleza", "no_aplica") {
  panic("CTBALA07 criteria has an invalid month, currency, mode, or order-account option")
}
#let amount-pattern = regex("^-?[0-9]+[.][0-9]{2}$")
#let report-rows = data-rows.slice(1)
#for row in report-rows {
  if row.len() != expected.len() or row.at(1) != "partial" {
    panic("CTBALA07 row is malformed or lacks its partial marker")
  }
  if row.at(0) not in ("account", "title", "exercise_result", "totals", "results", "grand_total") or row.at(2) != criteria.at(2) or row.at(3) != criteria.at(3) or row.at(4) != criteria.at(4) or row.at(5) != criteria.at(5) or row.at(25) != criteria.at(25) {
    panic("CTBALA07 row does not match the selected criteria")
  }
  let amounts = if row.at(0) in ("results", "grand_total") { row.slice(19, 25) } else { row.slice(14, 25) }
  for amount in amounts {
    if amount.match(amount-pattern) == none { panic("Invalid CTBALA07 amount " + amount) }
  }
}
#let month = criteria.at(2)
#let currency = criteria.at(3)
#let mode = criteria.at(4)
#let include-order = criteria.at(5) == "true"
#let result-format = criteria.at(25)
#let label(row) = if row.at(0) == "totals" { "TOTALES" } else if row.at(0) == "results" { "RESULTADOS" } else if row.at(0) == "grand_total" { "TOTAL GENERAL" } else if row.at(0) == "exercise_result" { "Resultado ejercicio" } else if row.at(0) == "title" { "Cuenta título" } else { "Cuenta" }
#let cells(row) = (
  [#label(row)],
  [#row.at(6)],
  [#row.at(7)],
  [#row.at(8)],
  [#row.at(9)],
  [#row.at(10)],
  [#row.at(11)],
  [#row.at(12)],
  [#row.at(13)],
  [#row.at(14)],
  [#row.at(15)],
  [#row.at(16)],
  [#row.at(17)],
  [#row.at(18)],
  [#row.at(19)],
  [#row.at(20)],
  [#row.at(21)],
  [#row.at(22)],
  [#row.at(23)],
  [#row.at(24)],
)
#let balance-cells(row) = (
  [#label(row)], [#row.at(6)], [#row.at(7)], [#row.at(8)], [#row.at(9)],
  [#row.at(10)], [#row.at(11)], [#row.at(12)], [#row.at(13)],
  [#row.at(14)], [#row.at(15)], [#row.at(16)], [#row.at(17)], [#row.at(18)],
)
#let auxiliary-cells(row) = (
  [#label(row)], [#row.at(6)], [#row.at(7)], [#row.at(8)], [#row.at(9)],
  [#row.at(10)], [#row.at(11)], [#row.at(12)], [#row.at(13)],
  [#row.at(19)], [#row.at(20)], [#row.at(21)], [#row.at(22)], [#row.at(23)],
  [#row.at(24)],
)
#let styled-cells(row) = if row.at(0) != "account" { cells(row).map(cell => strong(cell)) } else { cells(row) }
#let styled-balance-cells(row) = if row.at(0) != "account" { balance-cells(row).map(cell => strong(cell)) } else { balance-cells(row) }
#let styled-auxiliary-cells(row) = if row.at(0) != "account" { auxiliary-cells(row).map(cell => strong(cell)) } else { auxiliary-cells(row) }
#set document(title: "Balance de Comprobación · CTBALA07")
#set page(
  paper: if form-columns == "80" { "a4" } else { "a3" },
  numbering: "1",
  flipped: form-columns == "132",
  margin: if form-columns == "80" { (x: 0.55cm, y: 0.65cm) } else { (x: 0.8cm, y: 0.8cm) },
)
#set text(size: if form-columns == "80" { 5.2pt } else { 7pt }, font: if form-columns == "80" { "Liberation Mono" } else { "Libertinus Serif" })
#align(center)[#text(size: 15pt, weight: "bold")[Balance de Comprobación · CTBALA07]]
#align(center)[Periodo: #month · Moneda: #currency · Modo: #mode · Resultado: #(if result-format == "funcion" { "Función" } else if result-format == "naturaleza" { "Naturaleza" } else { "No aplica" }) · Incluir cuentas de orden: #(if include-order { "Sí" } else { "No" })]
#v(5pt)
#text(fill: red)[Paridad parcial: el nivel 2 o 3 se marca con «+», el saldo inicial se conserva por separado del Debe/Haber, los subtotales de cuentas título se calculan por prefijo y el resultado sintético usa la Tabla 13 por defecto. En US, el cálculo actual es cero y la fila se omite; la salida heredada no se ha comparado. La conversión entre ejercicios, la clasificación exacta, los saldos del mayor y la presentación heredada tampoco se han comparado. CSV y Typst reemplazan la salida Excel.]
#if form-columns == "80" {
  text(fill: red)[Vista 80 columnas: la tabla se divide entre saldos y movimientos, y columnas complementarias. La división heredada exacta no está verificada.]
}
#v(7pt)
#if report-rows.len() == 0 {
  align(center)[No hay cuentas para los criterios seleccionados.]
} else if form-columns == "80" {
  text(size: 8pt, weight: "bold")[Saldos y movimientos]
  table(
    columns: (0.55fr, 0.4fr, 0.55fr, 0.9fr, 0.5fr, 0.65fr, 0.4fr, 1.0fr, 0.35fr, 0.8fr, 0.8fr, 0.8fr, 0.8fr, 0.8fr),
    align: (left, left, left, left, left, left, center, left, center, right, right, right, right, right),
    stroke: none,
    inset: (x: 1pt, y: 1.5pt),
    table.header(repeat: true,
      [*Tipo*], [*Clase*], [*Subcta*], [*Nombre subcta*], [*Mayor*], [*Cuenta*], [*Mon.*], [*Nombre cuenta*], [*Nivel*],
      [*Saldo ini*], [*Debe*], [*Haber*], [*Deudor*], [*Acreedor*],
    ),
    ..report-rows.map(row => styled-balance-cells(row)).flatten(),
  )
  pagebreak()
  align(center)[#text(size: 11pt, weight: "bold")[Balance de Comprobación · CTBALA07]]
  align(center)[Periodo: #month · Moneda: #currency · Modo: #mode]
  text(size: 8pt, weight: "bold")[Columnas complementarias]
  table(
    columns: (0.55fr, 0.4fr, 0.55fr, 0.9fr, 0.5fr, 0.65fr, 0.4fr, 1.0fr, 0.35fr, 0.7fr, 0.7fr, 0.7fr, 0.7fr, 0.7fr, 0.7fr),
    align: (left, left, left, left, left, left, center, left, center, right, right, right, right, right, right),
    stroke: none,
    inset: (x: 1pt, y: 1.5pt),
    table.header(repeat: true,
      [*Tipo*], [*Clase*], [*Subcta*], [*Nombre subcta*], [*Mayor*], [*Cuenta*], [*Mon.*], [*Nombre cuenta*], [*Nivel*],
      [*Transf. D*], [*Transf. H*], [*Activo D*], [*Activo H*], [*Resultado D*], [*Resultado H*],
    ),
    ..report-rows.map(row => styled-auxiliary-cells(row)).flatten(),
  )
} else {
  table(
    columns: (0.8fr, 0.5fr, 0.7fr, 2.0fr, 0.6fr, 0.8fr, 0.5fr, 2.0fr, 0.35fr, 0.85fr, 0.85fr, 0.85fr, 0.85fr, 0.85fr, 0.85fr, 0.85fr, 0.85fr, 0.85fr, 0.85fr, 0.85fr),
    align: (left, left, left, left, left, left, center, left, center, right, right, right, right, right, right, right, right, right, right, right),
    stroke: none,
    inset: (x: 2pt, y: 2pt),
    table.header(repeat: true,
      [*Tipo*], [*Clase*], [*Subcta*], [*Nombre subcuenta*], [*Mayor*], [*Cuenta*], [*Mon.*], [*Nombre de cuenta*], [*Nivel*],
      [*Saldo inicial*], [*Debe*], [*Haber*], [*Deudor*], [*Acreedor*], [*Transf. D*], [*Transf. H*], [*Activo D*], [*Activo H*], [*Resultado D*], [*Resultado H*],
    ),
    ..report-rows.map(row => styled-cells(row)).flatten(),
  )
}
