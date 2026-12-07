#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/ctdocu21.csv") }
#let rows = csv(source)
#if rows.len() < 2 { panic("CTDOCU21 CSV needs a header and criteria row") }
#let headings = rows.first()
#let expected = (
  "record_type", "parity", "account", "account_name", "annex_type",
  "annex_selected", "annex_start", "annex_end", "date_start", "date_end",
  "glosa_mode", "print_datetime", "printed_at", "annex", "annex_name",
  "date", "subjournal", "voucher", "sequence", "document_type",
  "document_number", "document_date", "principal_glosa", "movement_glosa",
  "glosa", "currency", "mn_debit", "mn_credit", "mn_balance", "us_debit",
  "us_credit", "us_balance",
)
#if headings.len() != expected.len() or headings.zip(expected).any(((actual, expected)) => actual != expected) {
  panic("CSV columns do not match the CTDOCU21 contract")
}
#let data-rows = rows.slice(1)
#let criteria-rows = data-rows.filter(row => row.at(0) == "criteria")
#if criteria-rows.len() != 1 { panic("CTDOCU21 needs one criteria row") }
#let criteria = criteria-rows.first()
#if criteria.at(1) != "partial" { panic("CTDOCU21 criteria row is missing its partial marker") }
#if criteria.at(5) not in ("S", "N") { panic("Invalid annex selection") }
#if criteria.at(5) == "S" and (criteria.at(6) == "" or criteria.at(7) == "" or criteria.at(6) > criteria.at(7)) {
  panic("Invalid annex range")
}
#if criteria.at(5) == "N" and (criteria.at(6) != "-" or criteria.at(7) != "-") {
  panic("Annex bounds must be - when annex selection is disabled")
}
#let date-pattern = regex("^[0-9]{4}-[0-9]{2}-[0-9]{2}$")
#if criteria.at(8).match(date-pattern) == none or criteria.at(9).match(date-pattern) == none or criteria.at(8) > criteria.at(9) {
  panic("Invalid selected date range")
}
#if criteria.at(10) not in ("principal", "movimiento", "ambas") { panic("Invalid glosa mode") }
#if criteria.at(11) not in ("S", "N") { panic("Invalid print date option") }
#let amount-pattern = regex("^-?[0-9]+[.][0-9]{2}$")
#let report-rows = data-rows.filter(row => row.at(0) != "criteria")
#for row in report-rows {
  if row.len() != expected.len() or row.at(1) != "partial" {
    panic("CTDOCU21 row is malformed or missing its partial marker")
  }
  if row.at(0) not in ("opening", "detail", "subtotal", "grand_total") {
    panic("Invalid CTDOCU21 record type " + row.at(0))
  }
  for amount in row.slice(26, 32) {
    if amount.match(amount-pattern) == none {
      panic("Invalid CTDOCU21 amount " + amount)
    }
  }
}
#let annex-index = 13
#let annex-name-index = 14
#let date-index = 15
#let subjournal-index = 16
#let voucher-index = 17
#let document-type-index = 19
#let document-number-index = 20
#let document-date-index = 21
#let glosa-index = 24
#let report-entries = report-rows.filter(row => row.at(0) != "grand_total")
#let annex-groups = ()
#for row in report-entries {
  if annex-groups.len() == 0 or annex-groups.last().annex != row.at(annex-index) {
    annex-groups.push((
      annex: row.at(annex-index),
      name: row.at(annex-name-index),
      entries: (),
    ))
  }
  annex-groups.last().entries.push(row)
}
#let grand-total = report-rows.filter(row => row.at(0) == "grand_total")
#if grand-total.len() != 1 { panic("CTDOCU21 needs one grand total row") }
#let grand-total = grand-total.first()
#let annex-scope = if criteria.at(5) == "S" {
  "Anexos " + criteria.at(6) + "–" + criteria.at(7)
} else {
  "Todos los anexos"
}
#let annex-label(group) = if group.annex == "" {
  "Sin anexo"
} else {
  "Anexo " + group.annex + " · " + group.name
}
#let record-label(row) = if row.at(0) == "opening" {
  "Saldo anterior"
} else if row.at(0) == "subtotal" {
  "Total anexo"
} else if row.at(0) == "grand_total" {
  "Total general"
} else {
  row.at(date-index)
}
#let cells(row) = (
  [#record-label(row)],
  [#row.at(subjournal-index)-#row.at(voucher-index)],
  [#row.at(document-type-index) #row.at(document-number-index)],
  [#row.at(document-date-index)],
  [#row.at(glosa-index)],
  [#row.at(26)], [#row.at(27)], [#row.at(28)],
  [#row.at(29)], [#row.at(30)], [#row.at(31)],
)
#let columns = (0.9in, 0.72in, 0.9in, 0.8in, 2fr, 0.8in, 0.8in, 0.85in, 0.8in, 0.8in, 0.85in)
#let alignments = (left, left, left, left, left, right, right, right, right, right, right)
#set document(title: "Estado de cuenta con saldo diario · CTDOCU21")
#set page(paper: "a3", flipped: true, numbering: "1", margin: (x: 1cm, y: 1cm))
#set text(size: 8pt)
#align(center)[#text(size: 15pt, weight: "bold")[Estado de cuenta con saldo diario · CTDOCU21]]
#align(center)[Cuenta #criteria.at(2) · #criteria.at(3) · #annex-scope]
#align(center)[Fechas de comprobante #criteria.at(8)–#criteria.at(9) · Glosa: #criteria.at(10)]
#if criteria.at(11) == "S" { align(right)[Fecha y hora de emisión: #criteria.at(12)] }
#v(5pt)
#text(size: 8pt)[Trabajo parcial. Los saldos incluyen movimientos finalizados anteriores al rango. La glosa, los signos, el orden heredado y la presentación exacta siguen sin verificar.]
#v(7pt)
#if annex-groups.len() == 0 {
  align(center)[No hay movimientos para la cuenta, anexos y fechas seleccionados.]
} else {
  for group in annex-groups {
    align(left)[#text(size: 10pt, weight: "bold")[#annex-label(group)]]
    table(
      columns: columns,
      align: alignments,
      stroke: none,
      inset: (x: 2pt, y: 2pt),
      table.header(repeat: true,
        [*Fecha / saldo*], [*Comp.*], [*Documento*], [*Fecha doc.*], [*Glosa*],
        [*MN debe*], [*MN haber*], [*MN saldo*], [*US debe*], [*US haber*], [*US saldo*],
      ),
      ..group.entries.map(row => cells(row)).flatten(),
    )
    v(5pt)
  }
}
#align(left)[#text(size: 10pt, weight: "bold")[Total general]]
table(
  columns: columns,
  align: alignments,
  stroke: none,
  inset: (x: 2pt, y: 2pt),
  table.header(repeat: true,
    [*Fecha / saldo*], [*Comp.*], [*Documento*], [*Fecha doc.*], [*Glosa*],
    [*MN debe*], [*MN haber*], [*MN saldo*], [*US debe*], [*US haber*], [*US saldo*],
  ),
  ..cells(grand-total),
)
