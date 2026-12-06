#let source = sys.inputs.at("data", default: none)
#if source == none { panic("Provide --input data=/path/to/ctlibr52.csv") }
#let rows = csv(source)
#if rows.len() == 0 { panic("The CSV is empty") }
#let headings = rows.first()
#let expected = (
  "record_type", "month", "currency", "subjournal_start", "subjournal_end", "date", "subjournal",
  "subjournal_name", "voucher", "account", "account_name", "glosa", "debit", "credit", "scope",
)
#if headings.len() != expected.len() or headings.zip(expected).any(((actual, expected)) => actual != expected) {
  panic("CSV columns do not match the CTLIBR52 workpaper")
}
#let column(name) = {
  let positions = headings.enumerate().filter(((index, value)) => value == name)
  if positions.len() != 1 { panic("Expected one CSV column named " + name) }
  positions.first().first()
}
#let kind = column("record_type")
#let month-column = column("month")
#let currency-column = column("currency")
#let subjournal-start-column = column("subjournal_start")
#let subjournal-end-column = column("subjournal_end")
#let date = column("date")
#let subjournal = column("subjournal")
#let subjournal-name = column("subjournal_name")
#let voucher = column("voucher")
#let account = column("account")
#let account-name = column("account_name")
#let glosa = column("glosa")
#let debit = column("debit")
#let credit = column("credit")
#let scope = column("scope")
#let criteria = none
#let entries = ()
#let month-pattern = regex("^[0-9]{4}-(0[1-9]|1[0-2])$")
#let date-pattern = regex("^[0-9]{4}-[0-9]{2}-[0-9]{2}$")
#let amount-pattern = regex("^-?[0-9]+\\.[0-9]{2}$")
#for row in rows.slice(1) {
  if row.len() != headings.len() { panic("CSV row has the wrong number of columns") }
  if row.at(kind) == "criteria" {
    if criteria != none { panic("Duplicate CTLIBR52 criteria") }
    criteria = row
  } else if row.at(kind) == "movement" {
    entries.push(row)
  } else {
    panic("Invalid CTLIBR52 record type " + row.at(kind))
  }
}
#if criteria == none { panic("Missing CTLIBR52 criteria") }
#if criteria.at(month-column).match(month-pattern) == none { panic("Invalid month filter") }
#if criteria.at(currency-column) != "MN" and criteria.at(currency-column) != "US" { panic("Invalid currency filter") }
#if criteria.at(subjournal-start-column) > criteria.at(subjournal-end-column) { panic("Invalid subjournal range") }
#for row in entries {
  if row.at(month-column) != criteria.at(month-column) or row.at(currency-column) != criteria.at(currency-column) {
    panic("CSV movement does not match the selected month and currency")
  }
  if row.at(date).match(date-pattern) == none or row.at(date).slice(0, 7) != criteria.at(month-column) {
    panic("Invalid movement date or month")
  }
  if row.at(subjournal) < criteria.at(subjournal-start-column) or row.at(subjournal) > criteria.at(subjournal-end-column) {
    panic("Movement is outside the selected subjournal range")
  }
  if row.at(voucher) == "" or row.at(account) == "" or row.at(account-name) == "" {
    panic("Movement is missing its voucher or account")
  }
  if row.at(scope) != "partial" { panic("CTLIBR52 scope must be partial") }
  for value in (row.at(debit), row.at(credit)) {
    if value.match(amount-pattern) == none { panic("Invalid movement amount " + value) }
  }
}
#set document(title: "Formato 5.2 · Libro Diario Simplificado")
#set page(paper: "a4", flipped: true, numbering: "1", margin: (x: 0.8cm, y: 1cm))
#set text(size: 8pt)
#align(center)[#text(size: 14pt, weight: "bold")[Formato 5.2 · Libro Diario Simplificado]]
#align(center)[Mes: #criteria.at(month-column) · Moneda: #criteria.at(currency-column) · Subdiarios: #criteria.at(subjournal-start-column) a #criteria.at(subjournal-end-column)]
#v(8pt)
#if entries.len() == 0 {
  align(center)[No hay movimientos para los filtros seleccionados.]
} else {
  table(
    columns: (0.65in, 0.48in, 0.62in, 0.48in, 0.75in, 1fr, 1.3fr, 0.85in, 0.85in),
    align: (left, left, left, left, left, left, left, right, right),
    inset: (x: 2pt, y: 2pt),
    stroke: none,
    table.header(repeat: true,
      [*Fecha*], [*Subdiario*], [*Nombre*], [*Comprob.*], [*Cuenta*], [*Nombre cuenta*], [*Glosa*], [*Debe*], [*Haber*],
    ),
    ..entries.map(row => (
      row.at(date),
      row.at(subjournal),
      row.at(subjournal-name),
      row.at(voucher),
      row.at(account),
      row.at(account-name),
      row.at(glosa),
      row.at(debit),
      row.at(credit),
    )).flatten(),
  )
}
#v(6pt)
#text(size: 7pt)[Trabajo parcial: esta salida CSV/Typst es un workpaper legible y conserva el orden de filas del CSV. No genera un archivo electrónico oficial PLE 5.2 ni afirma paridad con CONCAR; la agrupación y los campos de SUNAT deben contrastarse con la versión vigente y resultados originales.]
