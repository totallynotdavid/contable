#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/ctvenc02.csv") }
#let rows = csv(source)
#if rows.len() < 2 { panic("CTVENC02 CSV needs a header and criteria row") }
#let expected = (
  "record_type", "parity", "as_of_date", "portfolio", "period", "currency",
  "display", "group_by", "annex_start", "annex_end", "day_ranges", "account",
  "account_name", "annex_type", "annex", "annex_name", "document_type",
  "document_number", "document_date", "due_date", "overdue_days", "bucket",
  "debit", "credit", "balance", "scope", "upcoming_day_ranges",
  "days_until_due",
)
#let headings = rows.first()
#if headings.len() != expected.len() or headings.zip(expected).any(((actual, expected)) => actual != expected) {
  panic("CSV columns do not match CTVENC02")
}
#let records = rows.slice(1)
#let criteria-rows = records.filter(row => row.at(0) == "criteria")
#if criteria-rows.len() != 1 { panic("CTVENC02 needs one criteria row") }
#let criteria = criteria-rows.first()
#if criteria.at(1) != "partial" { panic("CTVENC02 criteria row is missing its partial marker") }
#let as-of = criteria.at(2)
#let period = criteria.at(4)
#let currency = criteria.at(5)
#let display = criteria.at(6)
#let group-by = criteria.at(7)
#let day-ranges = criteria.at(10)
#let scope = criteria.at(25)
#let upcoming-day-ranges = criteria.at(26)
#let date-pattern = regex("^[0-9]{4}-[0-9]{2}-[0-9]{2}$")
#let amount-pattern = regex("^-?[0-9]+\\.[0-9]{2}$")
#if as-of.match(date-pattern) == none { panic("Invalid CTVENC02 as-of date") }
#if period not in ("mensual", "trimestral", "anual") { panic("Invalid CTVENC02 period") }
#if currency not in ("MN", "US") { panic("Invalid CTVENC02 currency") }
#if display not in ("detalle", "resumen") { panic("Invalid CTVENC02 display mode") }
#if group-by not in ("cliente", "cuenta", "cuenta-cliente") { panic("Invalid CTVENC02 grouping") }
#if scope not in ("vencidos", "por-vencer", "ambos") { panic("Invalid CTVENC02 scope") }
#let entries = records.filter(row => row.at(0) == if display == "detalle" { "detail" } else { "summary" })
#let totals = records.filter(row => row.at(0) == "grand_total")
#if totals.len() != 1 { panic("CTVENC02 needs one grand total") }
#for row in records {
  if row.len() != expected.len() or row.at(1) != "partial" {
    panic("CTVENC02 row is malformed or missing its partial marker")
  }
  if row.at(0) == "detail" or row.at(0) == "summary" or row.at(0) == "grand_total" {
    for value in (row.at(22), row.at(23), row.at(24)) {
      if value.match(amount-pattern) == none { panic("Invalid CTVENC02 amount " + value) }
    }
  } else if row.at(0) != "criteria" {
    panic("Invalid CTVENC02 record type " + row.at(0))
  }
}
#let total = totals.first()
#set document(title: "Antigüedad de deuda · CTVENC02")
#set page(paper: "a4", flipped: true, numbering: "1", margin: (x: 1.2cm, y: 1.1cm))
#set text(size: 7pt)
#align(center)[#text(size: 14pt, weight: "bold")[Antigüedad de deuda · CTVENC02]]
#align(center)[Saldo al #as-of · #period · #currency · #display · #group-by · #scope]
#align(center)[Anexos: #if criteria.at(8) == "" { "inicio" } else { criteria.at(8) }–#if criteria.at(9) == "" { "fin" } else { criteria.at(9) } · #if period == "anual" { "Vencimiento por mes y estado" } else { "Tramos vencidos: " + day-ranges + " · Tramos por vencer: " + upcoming-day-ranges }]
#v(5pt)
#if entries.len() == 0 {
  align(center)[No hay documentos para los filtros indicados.]
} else if display == "detalle" {
  table(
    columns: (0.85in, 0.9in, 1.1in, 0.65in, 0.65in, 0.45in, 1.1in, 0.75in, 0.75in, 0.8in),
    align: (left, left, left, center, center, right, left, right, right, right),
    stroke: none,
    inset: (x: 2pt, y: 2pt),
    table.header(repeat: true, [*Cuenta*], [*Cliente*], [*Documento*], [*Fecha*], [*Vence*], [*Días*], [*#if period == "anual" { "Mes / estado" } else { "Antigüedad" }*], [*Debe*], [*Haber*], [*Saldo*]),
    ..entries.map(row => (
      [#text(weight: "bold")[#row.at(11)] #text(size: 5.5pt)[#row.at(12)]],
      [#row.at(14) #text(size: 5.5pt)[#row.at(15)]],
      [#row.at(16) #row.at(17)],
      row.at(18),
      row.at(19),
      if row.at(20) == "" { row.at(27) } else { row.at(20) },
      row.at(21),
      row.at(22),
      row.at(23),
      row.at(24),
    )).flatten(),
  )
} else {
  table(
    columns: (1.0in, 1.2in, 1.25in, 0.9in, 0.9in, 0.9in),
    align: (left, left, left, right, right, right),
    stroke: none,
    inset: (x: 2pt, y: 2pt),
    table.header(repeat: true, [*Cuenta*], [*Cliente*], [*#if period == "anual" { "Mes / estado" } else { "Antigüedad" }*], [*Debe*], [*Haber*], [*Saldo*]),
    ..entries.map(row => (
      [#row.at(11) #text(size: 5.5pt)[#row.at(12)]],
      [#row.at(14) #text(size: 5.5pt)[#row.at(15)]],
      row.at(21),
      row.at(22),
      row.at(23),
      row.at(24),
    )).flatten(),
  )
}
#v(5pt)
#align(right)[*Total: #total.at(22) debe · #total.at(23) haber · #total.at(24) saldo*]
#v(4pt)
#text(size: 6pt)[Paridad parcial: el reporte usa la fecha de vencimiento frente al corte indicado y recibe tramos distintos para documentos vencidos y por vencer. Las llamadas antiguas conservan el modo vencidos. El modo anual agrupa por mes de vencimiento y estado, según el selector de 12 períodos recuperado; el anclaje anual, la fecha de saldo, la selección exacta de documentos y los importes no se compararon con una salida CONCAR poblada.]
