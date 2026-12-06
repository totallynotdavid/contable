#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/workpaper.csv") }
#let annex-type = sys.inputs.at("annex-type", default: none)
#let account-start = sys.inputs.at("account-start", default: none)
#let account-end = sys.inputs.at("account-end", default: none)
#let annex-start = sys.inputs.at("annex-start", default: none)
#let annex-end = sys.inputs.at("annex-end", default: none)
#let center-start = sys.inputs.at("center-start", default: none)
#let center-end = sys.inputs.at("center-end", default: none)
#let date-start = sys.inputs.at("date-start", default: none)
#let date-end = sys.inputs.at("date-end", default: none)
#let summarized = sys.inputs.at("summarized", default: none)
#let include-reference = sys.inputs.at("include-reference", default: none)
#let order = sys.inputs.at("order", default: none)
#if annex-type == none or annex-type == "" { panic("Select an annex type") }
#if account-start == none or account-end == none { panic("Select an account range") }
#if annex-start == none or annex-end == none { panic("Select an annex range") }
#if center-start == none or center-end == none { panic("Select a cost-center range") }
#if date-start == none or date-end == none { panic("Select an inclusive date range") }
#if summarized != "S" and summarized != "N" { panic("Summarized must be S or N") }
#if include-reference != "S" and include-reference != "N" { panic("Include reference must be S or N") }
#if order != "cuenta-anexo-centro" and order != "centro-cuenta-anexo" { panic("Invalid report order") }
#let rows = csv(source)
#if rows.len() < 2 { panic("The CSV needs a header and selection row") }
#let headings = rows.first()
#let expected = (
  "record_type", "account", "account_name", "rubric", "rubric_name", "annex_type", "annex",
  "annex_name", "cost_center", "cost_center_name", "reference_annex", "reference_annex_name",
  "date", "subjournal", "voucher", "document_type", "document_number", "document_date", "memo",
  "currency", "side", "amount", "us_debit", "us_credit", "mn_debit", "mn_credit",
  "filter_annex_type", "filter_order", "filter_summary", "filter_reference", "filter_account_start",
  "filter_account_end", "filter_annex_start", "filter_annex_end", "filter_center_start",
  "filter_center_end", "filter_date_start", "filter_date_end",
)
#if headings.len() != expected.len() or headings.zip(expected).any(((actual, expected)) => actual != expected) {
  panic("CSV columns do not match the CTPVC01 report")
}
#let criteria = rows.at(1)
#if criteria.len() != headings.len() or criteria.at(0) != "criteria" {
  panic("The CTPVC01 selection row is missing")
}
#if criteria.at(26) != annex-type or criteria.at(27) != order or criteria.at(28) != summarized or criteria.at(29) != include-reference {
  panic("CSV contains a different report selection")
}
#if criteria.at(30) != account-start or criteria.at(31) != account-end or criteria.at(32) != annex-start or criteria.at(33) != annex-end {
  panic("CSV contains a different account or annex range")
}
#if criteria.at(34) != center-start or criteria.at(35) != center-end or criteria.at(36) != date-start or criteria.at(37) != date-end {
  panic("CSV contains a different cost-center or date range")
}
#let amount-pattern = regex("^-?[0-9]+[.][0-9]{2}$")
#let entries = rows.slice(2).map(row => {
  if row.len() != headings.len() { panic("CSV row has the wrong number of columns") }
  if row.at(0) != "detail" and row.at(0) != "summary" and row.at(0) != "grand_total" {
    panic("Invalid CTPVC01 record type")
  }
  for amount in row.slice(22, 26) {
    if amount != "" and amount.match(amount-pattern) == none { panic("Invalid report amount " + amount) }
  }
  row
})
#let display(value) = if value == "" { "–" } else { value }
#let reference(row) = if include-reference == "S" {
  (row.at(10) + " " + row.at(11)).trim()
} else { "" }
#let voucher(row) = (row.at(13) + "-" + row.at(14)).trim()
#let document(row) = (row.at(15) + " " + row.at(16)).trim()
#set document(title: "Centro de costo por anexo y cuenta")
#set page(paper: "a3", flipped: true, numbering: "1", margin: (x: 0.8cm, y: 0.9cm))
#set text(size: 7pt)
#align(center)[#text(size: 14pt, weight: "bold")[Centro de costo por anexo y cuenta]]
#align(center)[CTPVC01 · Anexo: #annex-type · Cuentas: #account-start–#account-end · Anexos: #annex-start–#annex-end · Centros: #center-start–#center-end]
#align(center)[Fechas: #date-start–#date-end · Orden: #order · Resumido: #summarized · Anexo de referencia: #include-reference]
#v(6pt)
#let report-rows = entries.filter(row => row.at(0) != "grand_total")
#let totals = entries.filter(row => row.at(0) == "grand_total")
#let total = if totals.len() == 0 { none } else { totals.first() }
#if report-rows.len() == 0 {
  align(center)[No hay movimientos para los filtros seleccionados.]
} else {
  table(
    columns: (0.62in, 1.25fr, 0.42in, 0.65in, 0.9fr, 0.55in, 0.9fr, 0.62in, 0.75in, 0.78in, 1.2fr, 1.05fr, 0.58in, 0.58in, 0.58in, 0.58in),
    align: (left, left, left, left, left, left, left, left, left, left, left, left, right, right, right, right),
    stroke: none,
    inset: (x: 2pt, y: 2pt),
    table.header(repeat: true,
      [*Cuenta*], [*Descripción*], [*Rubro*], [*Anexo*], [*Nombre del anexo*], [*C.Costo*], [*Centro de costo*],
      [*FEC. DCMTO.*], [*Comprobante*], [*Documento*], [*Glosa*], [*Anexo de referencia*], [*US D*], [*US H*], [*MN D*], [*MN H*],
    ),
    ..report-rows.map(row => (
      if row.at(0) == "summary" { [*#display(row.at(1))*] } else { display(row.at(1)) },
      display(row.at(2)), display(row.at(3)), display(row.at(6)), display(row.at(7)), display(row.at(8)), display(row.at(9)),
      display(row.at(17)), voucher(row), document(row), display(row.at(18)), display(reference(row)),
      display(row.at(22)), display(row.at(23)), display(row.at(24)), display(row.at(25)),
    )).flatten(),
  )
  if total != none {
    v(2pt)
    table(
      columns: (0.62in, 1.25fr, 0.42in, 0.65in, 0.9fr, 0.55in, 0.9fr, 0.62in, 0.75in, 0.78in, 1.2fr, 1.05fr, 0.58in, 0.58in, 0.58in, 0.58in),
      align: (left, left, left, left, left, left, left, left, left, left, left, left, right, right, right, right),
      stroke: none,
      inset: (x: 2pt, y: 2pt),
      table.hline(stroke: 0.6pt),
      [*Total general*], [], [], [], [], [], [], [], [], [], [],
      display(total.at(22)), display(total.at(23)), display(total.at(24)), display(total.at(25)),
    )
  }
}
#v(6pt)
#text(size: 7pt)[Trabajo parcial: la agrupación resumida, los signos y la presentación aún no se han comparado con resultados de CONCAR.]
