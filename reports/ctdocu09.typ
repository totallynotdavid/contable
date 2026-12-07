#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/CTANAR.csv") }
#let rows = csv(source)
#if rows.len() < 2 { panic("CTDOCU09 CSV needs a header and criteria row") }
#let headings = rows.first()
#let expected = (
  "record_type", "parity", "currency", "level", "account_start", "account_end",
  "page_by_account", "print_datetime", "printed_at", "account", "account_name",
  "annex", "annex_name", "prior", "movement", "current",
)
#if headings.len() != expected.len() or headings.zip(expected).any(((actual, expected)) => actual != expected) {
  panic("CSV columns do not match the CTDOCU09 contract")
}
#let records = rows.slice(1)
#let criteria-rows = records.filter(row => row.at(0) == "criteria")
#if criteria-rows.len() != 1 { panic("CTDOCU09 needs one criteria row") }
#let criteria = criteria-rows.first()
#if criteria.at(1) != "partial" { panic("CTDOCU09 criteria row is missing its partial marker") }
#if criteria.at(2) not in ("MN", "US") { panic("Invalid CTDOCU09 currency") }
#if criteria.at(3) not in ("2", "3") { panic("Invalid CTDOCU09 balance level") }
#if criteria.at(6) not in ("S", "N") or criteria.at(7) not in ("S", "N") {
  panic("Invalid CTDOCU09 report options")
}
#let data-rows = records.filter(row => row.at(0) != "criteria")
#let details = data-rows.filter(row => row.at(0) == "detail")
#let account-totals = data-rows.filter(row => row.at(0) == "account_total")
#let grand-totals = data-rows.filter(row => row.at(0) == "grand_total")
#if grand-totals.len() != 1 { panic("CTDOCU09 needs one grand total row") }
#let amount-pattern = regex("^-?[0-9]+\\.[0-9]{2}$")
#for row in data-rows {
  if row.len() != expected.len() or row.at(1) != "partial" or row.at(2) != criteria.at(2) {
    panic("CTDOCU09 row is malformed, has inconsistent currency, or is missing its partial marker")
  }
  if row.at(0) not in ("detail", "account_total", "grand_total") {
    panic("Invalid CTDOCU09 record type " + row.at(0))
  }
  for value in (row.at(13), row.at(14), row.at(15)) {
    if value.match(amount-pattern) == none { panic("Invalid CTDOCU09 amount " + value) }
  }
}
#let currency-name = if criteria.at(2) == "MN" { "Soles (MN)" } else { "Dólares (US)" }
#set document(title: "Saldos por Cuenta/Anexo Unimoneda · CTDOCU09")
#set page(paper: "a4", flipped: true, numbering: "1", margin: (x: 1.2cm, y: 1.2cm))
#set text(size: 9pt)
#align(center)[#text(size: 15pt, weight: "bold")[Saldos por Cuenta/Anexo Unimoneda · CTDOCU09]]
#align(center)[#currency-name · Nivel de saldo #criteria.at(3) · Cuentas #criteria.at(4)–#criteria.at(5)]
#if criteria.at(7) == "S" { align(right)[Fecha y hora: #criteria.at(8)] }
#v(5pt)
#if details.len() == 0 {
  align(center)[No hay saldos distintos de cero para los filtros indicados.]
} else {
  for (index, total) in account-totals.enumerate() {
    if criteria.at(6) == "S" and index > 0 { pagebreak() }
    let account = total.at(9)
    let account-name = total.at(10)
    let rows-for-account = details.filter(row => row.at(9) == account)
    align(left)[#text(size: 11pt, weight: "bold")[#account · #account-name]]
    table(
      columns: (1.1fr, 3.3fr, 1.5fr, 1.5fr, 1.5fr),
      align: (left, left, right, right, right),
      stroke: none,
      inset: (x: 3pt, y: 3pt),
      table.header(repeat: true,
        [*Anexo*], [*Descripción*], [*Saldo anterior*], [*Movimiento del mes*], [*Saldo actual*],
      ),
      ..rows-for-account.map(row => (
        [#row.at(11)], [#row.at(12)], [#row.at(13)], [#row.at(14)], [#row.at(15)],
      )).flatten(),
      [*Total cuenta*], [], [*#total.at(13)*], [*#total.at(14)*], [*#total.at(15)*],
    )
    v(6pt)
  }
  let grand = grand-totals.first()
  align(right)[#text(weight: "bold")[Total general · Anterior #grand.at(13) · Movimiento #grand.at(14) · Actual #grand.at(15)]]
}
#v(5pt)
#align(left)[#text(size: 8pt, weight: "bold")[Aviso: la paridad de cálculo y presentación con CONCAR no está verificada.]]
