#let source = sys.inputs.at("data", default: none)
#let scope = sys.inputs.at("scope", default: none)
#let value = sys.inputs.at("value", default: none)
#let selection = sys.inputs.at("selection", default: "todos")
#let voucher-start = sys.inputs.at("voucher-start", default: none)
#let voucher-end = sys.inputs.at("voucher-end", default: none)
#for (name, item) in (("data", source), ("scope", scope), ("value", value), ("voucher-start", voucher-start), ("voucher-end", voucher-end)) {
  if item == none or item == "" { panic("Provide --input " + name + "=...") }
}
#if scope != "mes" and scope != "subdiario" { panic("Scope must be mes or subdiario") }
#if selection != "todos" and selection != "pendientes" and selection != "descuadrados" {
  panic("Selection must be todos, pendientes, or descuadrados")
}
#if voucher-start > voucher-end { panic("Invalid voucher range") }
#let rows = csv(source)
#if rows.len() == 0 { panic("The CSV is empty") }
#let headings = rows.first()
#let index(name) = {
  let positions = headings.enumerate().filter(((i, item)) => item == name)
  if positions.len() != 1 { panic("Expected one CSV column named " + name) }
  positions.first().first()
}
#let date = index("date")
#let subjournal = index("subjournal")
#let voucher = index("voucher")
#let currency = index("currency")
#let debit = index("debit_total")
#let credit = index("credit_total")
#let status = index("status")
#let balance = index("balance")
#let date-pattern = regex("^[0-9]{4}-(0[1-9]|1[0-2])-(0[1-9]|[12][0-9]|3[01])$")
#let amount-pattern = regex("^-?[0-9]+\\.[0-9]{2}$")
#let entries = rows.slice(1).map(row => {
  if row.len() != headings.len() { panic("CSV row has the wrong number of columns") }
  if row.at(date).match(date-pattern) == none { panic("Invalid voucher date") }
  if row.at(subjournal) == "" or row.at(voucher) < voucher-start or row.at(voucher) > voucher-end {
    panic("Voucher is outside the selected range")
  }
  if scope == "mes" and row.at(date).slice(0, 7) != value { panic("Voucher is outside the selected month") }
  if scope == "subdiario" and row.at(subjournal) != value { panic("Voucher is outside the selected subjournal") }
  if selection == "pendientes" and row.at(status) != "P" { panic("CSV row is not pending") }
  if row.at(status) != "P" and row.at(status) != "F" { panic("Invalid voucher status") }
  if row.at(balance) != "balanced" and row.at(balance) != "unbalanced" and row.at(balance) != "no_details" {
    panic("Invalid voucher balance")
  }
  if row.at(balance) == "no_details" {
    if row.at(currency) != "" or row.at(debit) != "" or row.at(credit) != "" {
      panic("Vouchers without details cannot have currency totals")
    }
  } else {
    if row.at(currency) != "MN" and row.at(currency) != "US" { panic("Invalid currency") }
    if row.at(debit).match(amount-pattern) == none or row.at(credit).match(amount-pattern) == none {
      panic("Invalid currency total")
    }
    if (row.at(debit) == row.at(credit)) != (row.at(balance) == "balanced") {
      panic("Voucher balance does not match its totals")
    }
  }
  row
})
#let scope-label = if scope == "mes" { "Mes contable" } else { "Subdiario" }
#let selection-label = if selection == "todos" { "Todos" } else if selection == "pendientes" { "Pendientes" } else { "Descuadrados" }
#set document(title: "Relación de comprobantes")
#set page(paper: "a4", numbering: "1", margin: (x: 1.2cm, y: 1.4cm))
#set text(size: 8pt)
#align(center)[#text(size: 15pt, weight: "bold")[Relación de comprobantes]]
#align(center)[#scope-label: #value · Selección: #selection-label · Comprobantes: #voucher-start a #voucher-end]
#v(8pt)
#if entries.len() == 0 {
  align(center)[No hay comprobantes para los filtros indicados.]
} else {
  table(
    columns: (0.9in, 0.75in, 0.85in, 0.55in, 0.95in, 0.95in, 0.75in, 0.85in),
    align: (left, center, center, center, right, right, center, center),
    stroke: none,
    inset: (x: 3pt, y: 4pt),
    table.header(
      repeat: true,
      [*Fecha*], [*Subdiario*], [*Comprobante*], [*Moneda*], [*Debe*], [*Haber*], [*Estado*], [*Balance*],
    ),
    ..entries.map(row => (
      row.at(date),
      row.at(subjournal),
      row.at(voucher),
      row.at(currency),
      row.at(debit),
      row.at(credit),
      if row.at(status) == "P" { "Pendiente" } else { "Finalizado" },
      if row.at(balance) == "balanced" { "Cuadrado" } else if row.at(balance) == "unbalanced" { "Descuadrado" } else { "Sin detalle" },
    )).flatten(),
  )
}
