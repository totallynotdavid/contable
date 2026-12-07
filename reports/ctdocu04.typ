#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/ctdocu04.csv") }
#let rows = csv(source)
#if rows.len() < 2 { panic("CTDOCU04 CSV needs a header and criteria row") }
#let headings = rows.first()
#let expected = (
  "record_type", "parity", "account_mode", "large_format", "glosa_mode",
  "print_datetime", "printed_at", "date_start", "date_end", "account_start",
  "account_end", "annex_start", "annex_end", "account", "account_name",
  "annex_type", "annex", "annex_name", "date", "subjournal", "voucher",
  "sequence", "document_type", "document_number", "document_date", "due_date",
  "reference_annex", "reference_2_type", "reference_2_number", "reference_2_date",
  "cost_center", "area", "currency", "principal_glosa", "movement_glosa",
  "mn_debit", "mn_credit", "mn_balance", "us_debit", "us_credit", "us_balance",
)
#if headings.len() != expected.len() or headings.zip(expected).any(((actual, expected)) => actual != expected) {
  panic("CSV columns do not match the CTDOCU04 contract")
}
#let records = rows.slice(1)
#let criteria_rows = records.filter(row => row.at(0) == "criteria")
#if criteria_rows.len() != 1 { panic("CTDOCU04 needs one criteria row") }
#let criteria = criteria_rows.first()
#if criteria.at(1) != "partial" { panic("CTDOCU04 criteria row is missing its partial marker") }
#let account_mode = criteria.at(2)
#let large = criteria.at(3) == "S"
#let glosa_mode = criteria.at(4)
#if account_mode not in ("cuenta", "cuenta-anexo") { panic("Invalid CTDOCU04 account mode") }
#if glosa_mode not in ("principal", "movimientos", "ambas") { panic("Invalid CTDOCU04 glosa mode") }
#if criteria.at(5) not in ("S", "N") { panic("Invalid CTDOCU04 print-date option") }
#if criteria.at(3) not in ("S", "N") { panic("Invalid CTDOCU04 large-format option") }
#let date-pattern = regex("^[0-9]{4}-[0-9]{2}-[0-9]{2}$")
#if criteria.at(7).match(date-pattern) == none or criteria.at(8).match(date-pattern) == none {
  panic("Invalid CTDOCU04 date range")
}
#let amount-pattern = regex("^-?[0-9]+\\.[0-9]{2}$")
#let data-rows = records.filter(row => row.at(0) != "criteria")
#for row in data-rows {
  if row.len() != expected.len() or row.at(1) != "partial" {
    panic("CTDOCU04 row is malformed or missing its partial marker")
  }
  if row.at(0) not in ("opening", "detail", "subtotal", "grand_total") {
    panic("Invalid CTDOCU04 record type " + row.at(0))
  }
  for value in (row.at(35), row.at(36), row.at(37), row.at(38), row.at(39), row.at(40)) {
    if value.match(amount-pattern) == none { panic("Invalid CTDOCU04 amount " + value) }
  }
}
#let details = data-rows.filter(row => row.at(0) == "detail")
#let totals = data-rows.filter(row => row.at(0) in ("opening", "subtotal", "grand_total"))
#let account = 13
#let account-name = 14
#let annex-type = 15
#let annex = 16
#let annex-name = 17
#let date = 18
#let voucher = 20
#let sequence = 21
#let document-type = 22
#let document-number = 23
#let cost-center = 30
#let area = 31
#let reference-annex = 26
#let reference-2-type = 27
#let reference-2-number = 28
#let principal = 33
#let movement = 34
#let mn-debit = 35
#let mn-credit = 36
#let mn-balance = 37
#let us-debit = 38
#let us-credit = 39
#let us-balance = 40
#let label(row) = if row.at(0) == "opening" { "Saldo anterior" } else if row.at(0) == "subtotal" { "Subtotal" } else if row.at(0) == "grand_total" { "Total general" } else { row.at(date) }
#let glosa(row) = {
  if glosa_mode == "principal" { row.at(principal) }
  else if glosa_mode == "movimientos" { row.at(movement) }
  else { row.at(principal) + " / " + row.at(movement) }
}
#set document(title: "Estado de cuenta · CTDOCU04")
#set page(paper: if large { "a3" } else { "a4" }, flipped: true, numbering: "1", margin: (x: 1cm, y: 1cm))
#set text(size: if large { 7pt } else { 6pt })
#align(center)[#text(size: 14pt, weight: "bold")[Estado de cuenta por Cuenta-Anexo · CTDOCU04]]
#align(center)[#criteria.at(7) — #criteria.at(8) · #if account_mode == "cuenta" { "Cuenta" } else { "Cuenta / Anexo" }]
#align(center)[Cuentas #criteria.at(9)–#criteria.at(10) · Anexos #if criteria.at(11) == "" { "inicio" } else { criteria.at(11) }–#if criteria.at(12) == "" { "fin" } else { criteria.at(12) }]
#if criteria.at(5) == "S" { align(right)[Fecha de emisión: #criteria.at(6)] }
#v(5pt)
#if details.len() == 0 and totals.filter(row => row.at(0) == "opening").len() == 0 {
  align(center)[No hay movimientos para los filtros indicados.]
} else {
  let cells(row) = {
    let base = (
      [#text(weight: "bold")[#row.at(account)]\ #text(size: 5pt)[#row.at(account-name)]],
      [#row.at(annex-type)/#row.at(annex)\ #text(size: 5pt)[#row.at(annex-name)]],
      [#label(row)],
      [#row.at(voucher)\ #row.at(sequence)],
      [#row.at(document-type) #row.at(document-number)],
      [#glosa(row)],
      [#row.at(mn-debit)], [#row.at(mn-credit)], [#row.at(mn-balance)],
      [#row.at(us-debit)], [#row.at(us-credit)], [#row.at(us-balance)],
    )
    if large {
      (
        base.at(0), base.at(1), base.at(2), base.at(3), base.at(4),
        [#row.at(cost-center)], [#row.at(area)], [#row.at(reference-annex)],
        [#row.at(reference-2-type) #row.at(reference-2-number)], base.at(5),
        base.at(6), base.at(7), base.at(8), base.at(9), base.at(10), base.at(11),
      )
    } else { base }
  }
  let columns = if large {
    (0.9in, 0.8in, 0.65in, 0.55in, 0.8in, 0.45in, 0.45in, 0.7in, 0.9in, 1.05in, 0.7in, 0.7in, 0.7in, 0.7in, 0.7in, 0.7in)
  } else {
    (0.9in, 0.8in, 0.65in, 0.58in, 0.8in, 1.05in, 0.65in, 0.65in, 0.65in, 0.65in, 0.65in, 0.65in)
  }
  let alignments = if large {
    (left, left, center, left, left, center, center, center, left, left, right, right, right, right, right, right)
  } else {
    (left, left, center, left, left, left, right, right, right, right, right, right)
  }
  let headers = if large {
    ([*Cuenta*], [*Anexo*], [*Fecha / tipo*], [*Comprobante*], [*Documento*], [*Centro*], [*Área*], [*Anexo ref.*], [*Doc. ref. 2*], [*Glosa*], [*MN Debe*], [*MN Haber*], [*MN Saldo*], [*US Debe*], [*US Haber*], [*US Saldo*])
  } else {
    ([*Cuenta*], [*Anexo*], [*Fecha / tipo*], [*Comprobante*], [*Documento*], [*Glosa*], [*MN Debe*], [*MN Haber*], [*MN Saldo*], [*US Debe*], [*US Haber*], [*US Saldo*])
  }
  table(
    columns: columns,
    align: alignments,
    stroke: none,
    inset: (x: 2pt, y: 2pt),
    table.header(repeat: true, ..headers),
    ..data-rows.map(row => cells(row)).flatten(),
  )
}
#v(6pt)
#align(left)[#text(size: 8pt, weight: "bold")[Aviso: la paridad de cálculos y presentación con CONCAR no está verificada.]]
