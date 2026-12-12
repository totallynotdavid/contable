#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/ctpdt01.csv") }
#let rows = csv(source)
#if rows.len() < 2 { panic("CTPDT01 consistency CSV needs a header and criteria row") }
#let expected = (
  "record_type", "parity", "year", "archive_months", "foreign_provider_filter",
  "provider", "ruc", "provider_name", "person_type", "identity_conflict",
  "identity_status", "PJSR", "PNSN", "PNSDOC", "purchase_count",
)
#if rows.first().len() != expected.len() or rows.first().zip(expected).any(((actual, wanted)) => actual != wanted) {
  panic("CSV columns do not match the CTPDT01 consistency workpaper")
}
#let data = rows.slice(1)
#let criteria = data.filter(row => row.at(0) == "criteria")
#if criteria.len() != 1 { panic("CTPDT01 needs exactly one criteria row") }
#let criteria = criteria.first()
#if criteria.len() != expected.len() or criteria.at(1) != "partial" or criteria.at(3) != "12" {
  panic("CTPDT01 criteria row is malformed or missing its partial marker")
}
#let suppliers = data.filter(row => row.at(0) == "supplier")
#for row in suppliers {
  if row.len() != expected.len() or row.at(1) != "partial" or row.at(2) != criteria.at(2) {
    panic("CTPDT01 supplier row is malformed or missing its partial marker")
  }
  if row.at(10) not in ("missing-person-data", "unsupported-person-type", "needs-correction", "identity-conflict") {
    panic("Invalid CTPDT01 identity status")
  }
  for index in range(11, 14) {
    if row.at(index) not in ("", "S") { panic("Invalid CTPDT01 consistency flag") }
  }
}
#set document(title: "CTPDT01 · consistencia de anexos")
#set page(paper: "a4", flipped: true, margin: (x: 1cm, y: 1cm))
#set text(size: 8pt)
#align(center)[#text(size: 14pt, weight: "bold")[CTPDT01 · consistencia de anexos]]
#align(center)[Ejercicio #criteria.at(2) · archivos mensuales: #criteria.at(3)]
#v(4pt)
#block(fill: rgb("#fff1c2"), inset: 6pt)[
  *Revisión parcial.* El manual identifica PJSR, PNSN y PNSDOC como datos faltantes. `ATIPPRO` se conserva como dato legacy, pero su código no está confirmado y este reporte no aplica el filtro de proveedor del exterior. No produce PDTCOMP, COSTOS.TXT ni un archivo PDT 3500.
]
#v(4pt)
#if suppliers.len() == 0 {
  align(center)[No se encontraron proveedores con los datos revisados pendientes.]
} else {
  table(
    columns: (2fr, 1fr, 0.5fr, 1fr, 0.7fr, 0.7fr, 0.8fr, 0.7fr, 0.7fr),
    align: (left, left, left, left, center, center, center, center, right),
    stroke: none,
    table.header(repeat: true,
      [*Proveedor*], [*RUC*], [*Persona*], [*Identidad*], [*PJSR*], [*PNSN*], [*PNSDOC*], [*Conflicto*], [*Compras*],
    ),
    ..suppliers.map(row => (
      row.at(7) + " (" + row.at(5) + ")", row.at(6), row.at(8), row.at(10),
      row.at(11), row.at(12), row.at(13), row.at(9), row.at(14),
    )).flatten(),
  )
}
