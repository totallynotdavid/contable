#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/ctpdt02.csv") }
#let rows = csv(source)
#if rows.len() < 2 { panic("CTPDT02 consistency CSV needs a header and criteria row") }
#let expected = (
  "record_type", "parity", "year", "archive_months", "foreign_customer_filter",
  "annex_type", "customer_code", "ruc", "customer_name", "person_type",
  "identity_conflict", "identity_status", "PJSR", "PNSN", "PNSDOC", "document_count",
)
#if rows.first().len() != expected.len() or rows.first().zip(expected).any(((actual, wanted)) => actual != wanted) {
  panic("CSV columns do not match the CTPDT02 consistency workpaper")
}
#let data = rows.slice(1)
#let criteria = data.filter(row => row.at(0) == "criteria")
#if criteria.len() != 1 { panic("CTPDT02 needs exactly one criteria row") }
#let criteria = criteria.first()
#if criteria.len() != expected.len() or criteria.at(1) != "partial" or criteria.at(3) != "12" {
  panic("CTPDT02 criteria row is malformed or missing its partial marker")
}
#let customers = data.filter(row => row.at(0) == "customer")
#for row in customers {
  if row.len() != expected.len() or row.at(1) != "partial" or row.at(2) != criteria.at(2) {
    panic("CTPDT02 customer row is malformed or missing its partial marker")
  }
  if row.at(11) not in ("missing-person-data", "unsupported-person-type", "needs-correction", "identity-conflict") {
    panic("Invalid CTPDT02 identity status")
  }
  for index in range(12, 15) {
    if row.at(index) not in ("", "S") { panic("Invalid CTPDT02 consistency flag") }
  }
}
#set document(title: "CTPDT02 · consistencia de anexos")
#set page(paper: "a4", flipped: true, margin: (x: 1cm, y: 1cm))
#set text(size: 8pt)
#align(center)[#text(size: 14pt, weight: "bold")[CTPDT02 · consistencia de anexos]]
#align(center)[Ejercicio #criteria.at(2) · archivos mensuales: #criteria.at(3)]
#v(4pt)
#block(fill: rgb("#fff1c2"), inset: 6pt)[
  *Revisión parcial.* El manual identifica PJSR, PNSN y PNSDOC como datos faltantes. `ATIPPRO` se conserva como dato legacy, pero su código no está confirmado y este reporte no aplica el filtro de cliente del exterior. No produce PDTVENT, INGRESOS.TXT ni un archivo PDT 3500.
]
#v(4pt)
#if customers.len() == 0 {
  align(center)[No se encontraron clientes con los datos revisados pendientes.]
} else {
  table(
    columns: (2fr, 0.9fr, 1fr, 0.5fr, 1fr, 0.7fr, 0.7fr, 0.8fr, 0.7fr),
    align: (left, left, left, left, left, center, center, center, right),
    stroke: none,
    table.header(repeat: true,
      [*Cliente*], [*Código*], [*RUC*], [*Persona*], [*Identidad*], [*PJSR*], [*PNSN*], [*PNSDOC*], [*Documentos*],
    ),
    ..customers.map(row => (
      row.at(8), row.at(6), row.at(7), row.at(9), row.at(11),
      row.at(12), row.at(13), row.at(14), row.at(15),
    )).flatten(),
  )
}
