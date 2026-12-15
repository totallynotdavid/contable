#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/ctutil60.csv") }
#let rows = csv(source)
#if rows.len() < 2 { panic("CTUTIL60 CSV needs a header and criteria row") }
#let headings = rows.first()
#let expected = ("record_type", "parity", "source_table", "record_key", "account_field", "account_code")
#if headings.len() != expected.len() or headings.zip(expected).any(((actual, expected)) => actual != expected) {
  panic("CSV columns do not match the CTUTIL60 contract")
}
#let data-rows = rows.slice(1)
#let criteria-rows = data-rows.filter(row => row.at(0) == "criteria")
#if criteria-rows.len() != 1 { panic("CTUTIL60 needs one criteria row") }
#let criteria = criteria-rows.first()
#if criteria.len() != headings.len() or criteria.at(1) != "partial" {
  panic("CTUTIL60 criteria row is malformed or missing its partial marker")
}
#let details = data-rows.filter(row => row.at(0) == "detail")
#for row in details {
  if row.len() != headings.len() or row.at(1) != "partial" {
    panic("CTUTIL60 detail is malformed or missing its partial marker")
  }
  if row.slice(2, 6).any(value => value == "") {
    panic("CTUTIL60 detail is missing a reference")
  }
}
#if data-rows.len() != criteria-rows.len() + details.len() {
  panic("Unexpected CTUTIL60 record type")
}
#set document(title: "Cuentas no existentes en PCGE 2026 · CTUTIL60")
#set page(paper: "a4", flipped: true, margin: (x: 1cm, y: 1cm), numbering: "1")
#set text(size: 9pt)
#align(center)[#text(size: 15pt, weight: "bold")[Cuentas no existentes en PCGE 2026 · CTUTIL60]]
#v(4pt)
#text(size: 8pt)[Revisión parcial. La salida compara las referencias normalizadas proporcionadas con las filas no eliminadas del catálogo PCGE suministrado. No reproduce el recorrido completo de tablas ni las acciones de crear u homologar cuentas. La versión objetivo no está confirmada.]
#v(8pt)
#if details.len() == 0 {
  align(center)[No hay cuentas ausentes entre las referencias proporcionadas.]
} else {
  table(
    columns: (1.6fr, 2fr, 1.8fr, 1.2fr),
    align: (left, left, left, left),
    stroke: none,
    inset: (x: 3pt, y: 3pt),
    table.header(repeat: true,
      [*Tabla fuente*], [*Clave*], [*Campo*], [*Cuenta*],
    ),
    ..details.map(row => (
      row.at(2), row.at(3), row.at(4), row.at(5),
    )).flatten(),
  )
}
