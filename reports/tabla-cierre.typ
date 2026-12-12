#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=...") }
#let spacing = sys.inputs.at("spacing", default: "1")
#if spacing != "1" and spacing != "2" { panic("spacing must be 1 or 2") }
#let row-inset = if spacing == "1" { 3pt } else { 9pt }
#let rows = csv(source)
#if rows.len() == 0 { panic("The CSV is empty") }
#let headings = rows.first()
#let index(name) = {
  let positions = headings.enumerate().filter(((i, item)) => item == name)
  if positions.len() != 1 { panic("Expected one CSV column named " + name) }
  positions.first().first()
}
#let sequence = index("sequence")
#let rule = index("rule")
#let description = index("description")
#let voucher = index("voucher")
#let operation = index("operation")
#let account = index("account")
#let target = index("target_account")
#let sequence-pattern = regex("^[0-9]{3}$")
#let rule-pattern = regex("^[0-9]{2}$")
#let voucher-pattern = regex("^[0-9]{3}$")
#let source-account-pattern = regex("^([0-9]{1,8}|[0-9]{1,7}X)$")
#let target-account-pattern = regex("^[0-9]{1,8}$")
#let records = rows.slice(1)
#let header-only-rows = records.filter(row => row.len() == headings.len() and row.at(rule) == "00")
#let header-only = header-only-rows.len() == 1 and records.len() == 1
#if header-only-rows.len() > 0 and not header-only { panic("Header-only sequence rows cannot include posting rules") }
#if header-only {
  let row = records.at(0)
  if row.at(sequence).match(sequence-pattern) == none { panic("Invalid closing sequence") }
  if row.at(voucher).match(voucher-pattern) == none { panic("Invalid closing voucher") }
  if row.at(description) == "" { panic("Closing description is required") }
  if row.at(operation) != "" or row.at(account) != "" or row.at(target) != "" {
    panic("Header-only sequence rows cannot contain posting details")
  }
}
#let entries = if header-only { [] } else { records.map(row => {
  if row.len() != headings.len() { panic("CSV row has the wrong number of columns") }
  if row.at(sequence).match(sequence-pattern) == none { panic("Invalid closing sequence") }
  if row.at(rule).match(rule-pattern) == none { panic("Invalid closing rule") }
  if row.at(voucher).match(voucher-pattern) == none { panic("Invalid closing voucher") }
  if row.at(description) == "" { panic("Closing description is required") }
  if row.at(operation) != "T" and row.at(operation) != "S" and row.at(operation) != "X" {
    panic("Invalid closing operation")
  }
  if row.at(account).match(source-account-pattern) == none { panic("Invalid source account") }
  if row.at(operation) == "T" and row.at(target).match(target-account-pattern) == none {
    panic("Transfer requires a target account")
  }
  if row.at(operation) != "T" and row.at(target) != "" {
    panic("Only a transfer can have a target account")
  }
  row
}) }
#let operation-name(code) = if code == "T" {
  "Transferir"
} else if code == "S" {
  "Saldar"
} else {
  "Omitir"
}
#set document(title: "Tabla de Cierre")
#set page(paper: "a4", flipped: true, numbering: "1", margin: (x: 1.2cm, y: 1.4cm))
#set text(size: 8pt)
#align(center)[#text(size: 16pt, weight: "bold")[Tabla de Cierre]]
#align(center)[Secuencias, operaciones y cuentas configuradas]
#v(8pt)
#if header-only {
  let row = records.at(0)
  align(center)[*Comprobante Nro.: #row.at(voucher)* — #row.at(description)]
} else if entries.len() == 0 {
  align(center)[No hay reglas de cierre configuradas.]
} else {
  table(
    columns: (0.55fr, 0.48fr, 2.1fr, 0.55fr, 0.9fr, 1fr, 1fr),
    align: (left, left, left, left, left, left, left),
    stroke: none,
    inset: (x: 4pt, y: row-inset),
    table.header(
      repeat: true,
      [*Secuencia*],
      [*Regla*],
      [*Descripción*],
      [*Comprobante*],
      [*Operación*],
      [*Cuenta*],
      [*Cuenta destino*],
    ),
    ..entries.map(row => (
      row.at(sequence),
      row.at(rule),
      row.at(description),
      row.at(voucher),
      row.at(operation) + " · " + operation-name(row.at(operation)),
      row.at(account),
      if row.at(target) == "" { "-" } else { row.at(target) },
    )).flatten(),
  )
}
