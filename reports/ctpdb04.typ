#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=ctpdb04.csv") }
#let rows = csv(source)
#let expected = (
  "record_type", "parity", "period", "company_ruc", "pdb_filename", "date",
  "currency", "buy", "sell",
)
#if rows.len() < 2 { panic("CTPDB04 CSV needs a header and criteria row") }
#let headings = rows.first()
#if headings.len() != expected.len() or headings.zip(expected).any(((actual, wanted)) => actual != wanted) {
  panic("CSV columns do not match the CTPDB04 workpaper")
}
#let data-rows = rows.slice(1)
#let criteria-rows = data-rows.filter(row => row.at(0) == "criteria")
#if criteria-rows.len() != 1 { panic("CTPDB04 needs one criteria row") }
#let criteria = criteria-rows.first()
#if criteria.len() != headings.len() or criteria.at(1) != "partial" {
  panic("CTPDB04 criteria row is malformed or missing its partial marker")
}
#let rates = data-rows.filter(row => row.at(0) == "rate")
#for row in data-rows {
  if row.len() != headings.len() or row.at(1) != "partial" or row.at(0) not in ("criteria", "rate") {
    panic("CTPDB04 row is malformed or missing its partial marker")
  }
  if row.at(0) == "rate" and row.at(6) != "US" {
    panic("CTPDB04 rate rows must use US currency")
  }
}
#set document(title: "PDB Tipos de Cambio · CTPDB04")
#set page(paper: "a4", margin: (x: 1.5cm, y: 1.5cm))
#set text(size: 9pt)
#align(center)[
  #text(size: 14pt, weight: "bold")[PDB Tipos de Cambio · CTPDB04]
  #linebreak()
  Periodo #criteria.at(2) · RUC #criteria.at(3) · Archivo previsto #criteria.at(4)
]
#v(7pt)
#block(fill: rgb("#fff1c2"), inset: 8pt)[
  *Vista parcial de revisión.* La salida conserva las tasas de compra y venta
  almacenadas para US en el mes seleccionado. Este CSV no es el archivo `.tc`
  de SUNAT: el formato de sus registros aún no se ha verificado. La fecha de
  mantenimiento `XDATE` tampoco está disponible en el CSV de tipos de cambio.
]
#v(7pt)
#table(
  columns: (1.2fr, 0.8fr, 1fr, 1fr),
  align: (left, center, right, right),
  stroke: none,
  table.header(repeat: true, [*Fecha*], [*Moneda*], [*Compra*], [*Venta*]),
  ..rates.map(row => (row.at(5), row.at(6), row.at(7), row.at(8))).flatten(),
)
