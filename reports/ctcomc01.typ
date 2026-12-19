#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/ctcomc01.csv") }
#let rows = csv(source)
#if rows.len() < 2 { panic("CTCOMC01 CSV needs a header and criteria row") }
#let headings = rows.first()
#let expected = (
  "record_type", "parity", "month", "date_basis", "order", "selected_date",
  "voucher_date", "subjournal", "voucher", "currency", "provider", "ruc",
  "provider_name", "document_type", "document_number", "document_date",
  "due_date", "purchase_column", "taxable_base", "unaffected_base", "igv_rate",
  "igv_amount", "isc_amount", "perception_amount", "icbper_amount",
  "other_tax_amount", "other_taxes_amount", "total_amount", "reference_annex",
  "deduction_number", "deduction_date", "deduction_amount", "payment_method",
  "purchase_count",
)
#if headings.len() != expected.len() or headings.zip(expected).any(((actual, expected)) => actual != expected) {
  panic("CSV columns do not match the CTCOMC01 contract")
}
#let data-rows = rows.slice(1)
#let criteria-rows = data-rows.filter(row => row.at(0) == "criteria")
#if criteria-rows.len() != 1 { panic("CTCOMC01 needs one criteria row") }
#let criteria = criteria-rows.first()
#if criteria.at(1) != "partial" { panic("CTCOMC01 criteria row is missing its partial marker") }
#if criteria.at(3) not in ("documento", "comprobante") { panic("Invalid date basis") }
#if criteria.at(4) not in ("proveedor", "tipo", "fecha", "subdiario") { panic("Invalid order") }
#let detail-rows = data-rows.filter(row => row.at(0) == "purchase")
#let total-rows = data-rows.filter(row => row.at(0) == "currency_total")
#if data-rows.len() != 1 + detail-rows.len() + total-rows.len() { panic("Invalid CTCOMC01 record type") }
#let amount-columns = (18, 19, 21, 22, 23, 24, 25, 26, 27, 31)
#let amount-pattern = regex("^-?[0-9]+[.][0-9]{2}$")
#for row in data-rows {
  if row.len() != headings.len() or row.at(1) != "partial" {
    panic("CTCOMC01 row is malformed or missing its partial marker")
  }
  if row.at(0) not in ("purchase", "currency_total") { panic("Invalid CTCOMC01 record type") }
  for index in amount-columns {
    if row.at(index) != "" and row.at(index).match(amount-pattern) == none {
      panic("Invalid amount " + row.at(index))
    }
  }
}
#set document(title: "Reporte de Compras Contado · CTCOMC01")
#set page(paper: "a3", flipped: true, numbering: "1", margin: (x: 0.8cm, y: 0.8cm))
#set text(size: 7pt)
#align(center)[#text(size: 14pt, weight: "bold")[Reporte de Compras Contado · CTCOMC01]]
#align(center)[Mes #criteria.at(2) · Fecha del #criteria.at(3) · Orden: #criteria.at(4)]
#v(5pt)
#text(size: 7pt)[Trabajo parcial. El detalle y los totales usan los importes guardados en el diario. La selección SQL y la presentación heredada no están verificadas.]
#v(7pt)
#if total-rows.len() > 0 {
  table(
    columns: (1.1fr, 0.8fr, 1fr, 1fr, 0.8fr, 1fr, 1fr, 1fr, 1fr, 1fr),
    align: (left, right, right, right, right, right, right, right, right, right),
    stroke: none,
    inset: (x: 2pt, y: 2pt),
    table.header(repeat: true,
      [*Moneda*], [*Documentos*], [*Base afecta*], [*Base inafecta*], [*IGV*],
      [*ISC*], [*Percepción*], [*ICBPER*], [*Otro impuesto*], [*Total*],
    ),
    ..total-rows.map(row => (
      [#row.at(9)], [#row.at(33)], [#row.at(18)], [#row.at(19)], [#row.at(21)],
      [#row.at(22)], [#row.at(23)], [#row.at(24)], [#row.at(25)], [#row.at(27)],
    )).flatten(),
  )
}
#v(8pt)
#if detail-rows.len() == 0 { align(center)[No hay compras contado para los filtros seleccionados.] }
#if detail-rows.len() > 0 {
  table(
    columns: (0.8fr, 0.7fr, 0.7fr, 2.2fr, 0.7fr, 1.1fr, 0.7fr, 1fr, 1fr, 0.9fr, 1fr),
    align: (left, left, left, left, left, left, left, right, right, right, right),
    stroke: none,
    inset: (x: 2pt, y: 2pt),
    table.header(repeat: true,
      [*Fecha*], [*Subdiario*], [*Comprobante*], [*Proveedor*], [*RUC*],
      [*Documento*], [*Moneda*], [*Base afecta*], [*Base inafecta*], [*IGV*], [*Total*],
    ),
    ..detail-rows.map(row => (
      [#row.at(5)], [#row.at(7)], [#row.at(8)], [#row.at(12)], [#row.at(11)],
      [#row.at(13) #row.at(14)], [#row.at(9)], [#row.at(18)], [#row.at(19)],
      [#row.at(21)], [#row.at(27)],
    )).flatten(),
  )
}
