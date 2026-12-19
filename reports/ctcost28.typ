#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/workpaper.csv") }
#let month = sys.inputs.at("month", default: none)
#let currency = sys.inputs.at("currency", default: none)
#let center-start = sys.inputs.at("center-start", default: none)
#let center-end = sys.inputs.at("center-end", default: none)
#let detail-mode = sys.inputs.at("detail-mode", default: none)
#let date-basis = sys.inputs.at("date-basis", default: none)
#let annex-type-start = sys.inputs.at("annex-type-start", default: "")
#let annex-code-start = sys.inputs.at("annex-code-start", default: "")
#let annex-type-end = sys.inputs.at("annex-type-end", default: "")
#let annex-code-end = sys.inputs.at("annex-code-end", default: "")
#if month == none or month == "" { panic("Select a month") }
#if currency != "MN" and currency != "US" { panic("Currency must be MN or US") }
#if center-start == none or center-end == none { panic("Select a cost-center range") }
#if detail-mode != "detallado" and detail-mode != "resumen" { panic("Detail mode must be detallado or resumen") }
#if date-basis != "voucher" and date-basis != "document" { panic("Date basis must be voucher or document") }
#let rows = csv(source)
#if rows.len() < 2 { panic("The CSV needs a header and selection row") }
#let headings = rows.first()
#let expected = (
  "record_type", "parity", "month", "currency", "date_basis", "cost_center",
  "cost_center_name", "annex_type", "annex", "annex_name", "rubric", "rubric_name",
  "account", "account_name", "voucher_date", "document_date", "subjournal", "voucher",
  "document_type", "document_number", "memo", "debit", "credit", "filter_center_start",
  "filter_center_end", "filter_detail_mode", "filter_annex_type_start",
  "filter_annex_code_start", "filter_annex_type_end", "filter_annex_code_end",
)
#if headings.len() != expected.len() or headings.zip(expected).any(((actual, expected)) => actual != expected) {
  panic("CSV columns do not match the CTCOST28 report")
}
#let criteria = rows.at(1)
#if criteria.len() != headings.len() or criteria.at(0) != "criteria" or criteria.at(1) != "partial" {
  panic("The CTCOST28 selection row is missing")
}
#if criteria.at(2) != month or criteria.at(3) != currency or criteria.at(4) != date-basis {
  panic("CSV contains a different period, currency, or date basis")
}
#if criteria.at(23) != center-start or criteria.at(24) != center-end or criteria.at(25) != detail-mode {
  panic("CSV contains a different cost-center range or detail mode")
}
#if criteria.at(26) != annex-type-start or criteria.at(27) != annex-code-start or criteria.at(28) != annex-type-end or criteria.at(29) != annex-code-end {
  panic("CSV contains a different annex range")
}
#let amount-pattern = regex("^-?[0-9]+[.][0-9]{2}$")
#let entries = rows.slice(2).map(row => {
  if row.len() != headings.len() { panic("CSV row has the wrong number of columns") }
  if row.at(0) != "detail" and row.at(0) != "rubric_summary" and row.at(0) != "grand_total" {
    panic("Invalid CTCOST28 record type")
  }
  for amount in row.slice(21, 23) {
    if amount != "" and amount.match(amount-pattern) == none { panic("Invalid amount " + amount) }
  }
  row
})
#let display(value) = if value == "" { "–" } else { value }
#let report-date(row) = if date-basis == "voucher" { row.at(14) } else { row.at(15) }
#let report-rows = entries.filter(row => row.at(0) != "grand_total")
#let totals = entries.filter(row => row.at(0) == "grand_total")
#let total = if totals.len() == 0 { none } else { totals.first() }
#set document(title: "Mensual por Anexo-Rubro-Cuenta")
#set page(paper: "a3", flipped: true, margin: (x: 0.8cm, y: 0.9cm), numbering: "1")
#set text(size: 7.5pt)
#align(center)[#text(size: 14pt, weight: "bold")[Mensual por Anexo-Rubro-Cuenta]]
#align(center)[CTCOST28 · #month · #currency · Centros: #center-start–#center-end]
#align(center)[#detail-mode · fecha de #date-basis · paridad de cálculo y presentación pendiente de verificar]
#v(4pt)
#rect(fill: luma(245), inset: 5pt, width: 100%)[
  Aviso: esta salida es parcial. El SQL legado y los resultados de comparación no están disponibles. El filtro de fecha, la selección de cuentas, las agrupaciones, los signos y el formato exacto requieren comparación con CONCAR.
]
#v(6pt)
#if report-rows.len() == 0 {
  align(center)[No hay movimientos para los filtros seleccionados.]
} else {
  table(
    columns: (0.72fr, 0.56fr, 0.52fr, 0.65fr, 0.58fr, 0.62fr, 0.58fr, 1.0fr, 0.58fr, 0.58fr),
    align: (left, left, left, left, left, left, left, left, right, right),
    stroke: none,
    inset: (x: 2pt, y: 2pt),
    table.header(repeat: true,
      [*Centro*], [*T. Anexo*], [*Anexo*], [*Rubro*], [*Cuenta*], [*Fecha*], [*Comprobante*], [*Documento / Glosa*], [*Debe*], [*Haber*],
    ),
    ..report-rows.map(row => (
      if row.at(0) == "rubric_summary" { [*#display(row.at(5))*] } else { display(row.at(5)) },
      display(row.at(7)),
      display((row.at(8) + " " + row.at(9)).trim()),
      display((row.at(10) + " " + row.at(11)).trim()),
      display((row.at(12) + " " + row.at(13)).trim()),
      display(report-date(row)),
      display((row.at(16) + "-" + row.at(17)).trim()),
      display((row.at(18) + " " + row.at(19) + " " + row.at(20)).trim()),
      display(row.at(21)),
      display(row.at(22)),
    )).flatten(),
  )
  if total != none {
    v(3pt)
    align(right)[*Totales: Debe #display(total.at(21)) · Haber #display(total.at(22))*]
  }
}
