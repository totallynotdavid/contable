#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/ctrhon01.csv") }
#let rows = csv(source)
#let expected-headings = (
  "record_type", "parity", "selection", "period", "annex_code",
  "HO_SUBDIA", "HO_COMPRO", "HO_FECCOM", "HO_FECDOC", "HO_TIPDOC",
  "HO_SERDOC", "HO_NUMDOC", "HO_CODMON", "HO_TIPCAM", "HO_USIMPO",
  "HO_MNIMPO", "HO_USCUAR", "HO_MNCUAR", "HO_USSOLI", "HO_MNSOLI",
  "HO_USOTR", "HO_MNOTR", "HO_USNETO", "HO_MNNETO", "HO_PERIODO",
  "HO_RUCTRA", "HO_PATERNO", "HO_MATERNO", "HO_NOMBRE", "HO_PORCTA",
  "HO_VANEXO", "HO_CODANE", "HO_FORMSUS",
)
#if rows.len() < 2 { panic("Honorarios query CSV needs a header and criteria row") }
#let headings = rows.first()
#if headings.len() != expected-headings.len() or headings.enumerate().any(((index, heading)) => heading != expected-headings.at(index)) {
  panic("Honorarios query columns do not match the report")
}
#let criteria-rows = rows.slice(1).filter(row => row.at(0) == "criteria")
#if criteria-rows.len() != 1 { panic("Honorarios query CSV needs one criteria row") }
#let criteria = criteria-rows.first()
#if criteria.len() != headings.len() or criteria.at(1) != "partial" {
  panic("Honorarios query criteria is malformed or missing its partial marker")
}
#if criteria.at(2) not in ("all", "period") { panic("Honorarios selection must be all or period") }
#if criteria.at(2) == "all" and criteria.at(3) != "todos" { panic("All-period selection must use todos") }
#let details = rows.slice(1).filter(row => row.at(0) == "detail")
#if rows.slice(1).any(row => row.at(0) not in ("criteria", "detail")) {
  panic("Honorarios query CSV contains an unknown record type")
}
#for row in details {
  if row.len() != headings.len() or row.at(1) != "partial" {
    panic("Honorarios detail row is malformed or missing its partial marker")
  }
  if row.at(2) != criteria.at(2) or row.at(3) != criteria.at(3) or row.at(4) != criteria.at(4) {
    panic("Honorarios detail row has a different selection")
  }
}
#let voucher-cells = details.map(row => (
  row.at(5), row.at(6), row.at(7), row.at(8), row.at(9), row.at(10),
  row.at(11), row.at(12), row.at(13), row.at(25), row.at(26) + " " + row.at(27) + " " + row.at(28),
)).flatten()
#let amount-cells = details.map(row => (
  row.at(14), row.at(15), row.at(16), row.at(17), row.at(18), row.at(19),
  row.at(20), row.at(21), row.at(22), row.at(23), row.at(29),
)).flatten()
#let selection-label = if criteria.at(2) == "all" { "Todos los períodos" } else { "Período " + criteria.at(3) }
#let annex-label = if criteria.at(4) == "" { "Todos los anexos" } else { "Anexo " + criteria.at(4) }
#set document(title: "Consulta de Recibos por Honorarios")
#set page(paper: "a3", flipped: true, numbering: "1", margin: (x: 0.8cm, y: 0.8cm))
#set text(size: 7pt)
#align(center)[#text(size: 15pt, weight: "bold")[Consulta de Recibos por Honorarios]]
#align(center)[#selection-label · #annex-label]
#v(4pt)
#block(fill: rgb("#fff1c2"), inset: 6pt)[
  *Reporte parcial.* La selección por todos los períodos o por período y el código exacto de anexo se aplica al archivo CSV de honorarios. La consulta no incluye el detalle del asiento, situación, origen, glosa, nacimiento, institución ni tipo de comisión; esos campos y la salida Excel de CONCAR aún no tienen paridad verificada.
]
#v(4pt)
#if details.len() == 0 { align(center)[No hay recibos para los filtros seleccionados.] }
*Comprobantes y proveedores*
#table(
  columns: (0.55in, 0.65in, 0.7in, 0.7in, 0.45in, 0.45in, 0.8in, 0.4in, 0.5in, 0.9in, 1.8fr),
  align: (left, left, left, left, left, left, left, left, right, left, left),
  stroke: none,
  inset: (x: 2pt, y: 3pt),
  table.header(repeat: true,
    [*Subdiario*], [*Comprobante*], [*Fecha comp.*], [*Fecha doc.*], [*Tipo*], [*Serie*], [*Número*], [*Mon.*], [*Cambio*], [*RUC*], [*Proveedor*],
  ),
  ..voucher-cells,
)
#v(6pt)
*Importes archivados*
#table(
  columns: (1fr, 1fr, 1fr, 1fr, 1fr, 1fr, 1fr, 1fr, 1fr, 1fr, 0.7fr),
  align: (right, right, right, right, right, right, right, right, right, right, right),
  stroke: none,
  inset: (x: 2pt, y: 3pt),
  table.header(repeat: true,
    [*Bruto US*], [*Bruto MN*], [*Renta US*], [*Renta MN*], [*Solid. US*], [*Solid. MN*], [*Otros US*], [*Otros MN*], [*Neto US*], [*Neto MN*], [*Retención %*],
  ),
  ..amount-cells,
)
