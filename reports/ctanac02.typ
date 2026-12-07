#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/ctanac02.csv") }
#let rows = csv(source)
#if rows.len() < 2 { panic("CTANAC02 CSV needs a header and criteria row") }
#let headings = rows.first()
#let expected = (
  "record_type", "parity", "annex_type", "annex", "annex_name", "cost_title",
  "cost_title_name", "cost_center", "cost_center_name", "account", "account_name",
  "document_date", "document_type", "document_number", "voucher_date", "subjournal",
  "voucher", "sequence", "glosa", "mn_amount", "us_amount", "filter_annex_type",
  "filter_annex", "filter_cost_title", "filter_cost_start", "filter_cost_end",
  "filter_account_start", "filter_account_end", "filter_date_start", "filter_date_end",
  "glosa_mode",
)
#if headings.len() != expected.len() or headings.zip(expected).any(((actual, expected)) => actual != expected) {
  panic("CSV columns do not match the CTANAC02 contract")
}
#let records = rows.slice(1)
#let criteria-rows = records.filter(row => row.at(0) == "criteria")
#if criteria-rows.len() != 1 { panic("CTANAC02 needs one criteria row") }
#let criteria = criteria-rows.first()
#if criteria.at(1) != "partial" { panic("CTANAC02 criteria row needs its partial marker") }
#if criteria.at(21) != criteria.at(2) or criteria.at(22) != criteria.at(3) {
  panic("CTANAC02 criteria does not match the selected annex")
}
#if criteria.at(30) not in ("principal", "movimiento") { panic("Invalid CTANAC02 glosa mode") }
#let data-rows = records.filter(row => row.at(0) != "criteria")
#let details = data-rows.filter(row => row.at(0) == "detail")
#let grand-totals = data-rows.filter(row => row.at(0) == "grand_total")
#if grand-totals.len() != 1 { panic("CTANAC02 needs one grand total row") }
#let amount-pattern = regex("^-?[0-9]+\\.[0-9]{2}$")
#for row in data-rows {
  if row.len() != expected.len() or row.at(1) != "partial" {
    panic("CTANAC02 row is malformed or missing its partial marker")
  }
  if row.at(0) not in ("detail", "account_total", "center_total", "grand_total") {
    panic("Invalid CTANAC02 record type " + row.at(0))
  }
  for value in (row.at(19), row.at(20)) {
    if value.match(amount-pattern) == none { panic("Invalid CTANAC02 amount " + value) }
  }
}
#if details.any(row => row.at(3) != criteria.at(3) or row.at(2) != criteria.at(2)) {
  panic("CTANAC02 detail annex does not match its criteria")
}
#let currency-name = "Soles (MN) y dólares (US), importes firmados por debe/haber"
#set document(title: "Estado de Cuenta por Anexo/C.Costo/Cuenta · CTANAC02")
#set page(paper: "a4", flipped: true, numbering: "1", margin: (x: 0.7cm, y: 0.9cm))
#set text(size: 8pt)
#align(center)[#text(size: 14pt, weight: "bold")[Estado de Cuenta por Anexo/C.Costo/Cuenta · CTANAC02]]
#align(center)[Anexo #criteria.at(2) / #criteria.at(3) · Título de costo #criteria.at(5) / #criteria.at(6)]
#align(center)[Centros #criteria.at(24)–#criteria.at(25) · Cuentas #criteria.at(26)–#criteria.at(27)]
#align(center)[Fechas de comprobante #criteria.at(28)–#criteria.at(29) · Glosa: #criteria.at(30)]
#v(4pt)
#text(size: 7pt)[#currency-name. La fecha del rango es la fecha del comprobante; la fecha de documento se muestra en el detalle.]
#v(3pt)
#text(size: 7pt, weight: "bold")[Aviso: la paridad de selección, cálculo y presentación con CONCAR no está verificada.]
#v(6pt)
#if details.len() == 0 {
  align(center)[No hay movimientos que coincidan con los filtros seleccionados.]
} else {
  table(
    columns: (1.2fr, 1.6fr, 0.8in, 1.1fr, 0.8in, 2.2fr, 0.85in, 0.85in),
    align: (left, left, left, left, left, left, right, right),
    stroke: none,
    inset: (x: 2pt, y: 2pt),
    table.header(repeat: true,
      [*Centro de costo*], [*Cuenta · descripción*], [*Fec. doc.*],
      [*Documento*], [*Comprobante*], [*Glosa*], [*MN*], [*US*],
    ),
    ..data-rows.map(row => {
      let kind = row.at(0)
      if kind == "detail" {
        (
          row.at(7) + " · " + row.at(8), row.at(9) + " · " + row.at(10),
          row.at(11), row.at(12) + " " + row.at(13),
          row.at(15) + "-" + row.at(16), row.at(18), row.at(19), row.at(20),
        )
      } else if kind == "account_total" {
        (
          "", "Subtotal " + row.at(9) + " " + row.at(10), "", "", "", "",
          row.at(19), row.at(20),
        )
      } else if kind == "center_total" {
        (
          "Total " + row.at(7) + " " + row.at(8), "", "", "", "", "",
          row.at(19), row.at(20),
        )
      } else {
        (
          "Total general", "", "", "", "", "", row.at(19), row.at(20),
        )
      }
    }).flatten(),
  )
}
