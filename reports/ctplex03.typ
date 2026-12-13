#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/ctplex03.csv") }
#let rows = csv(source)
#let expected = (
  "record_type", "parity", "external_code", "external_description",
  "external_type", "account_code", "account_description", "account_type",
  "start", "end", "mode",
)
#if rows.len() < 2 { panic("CTPLEX03 CSV needs a header and criteria row") }
#let headings = rows.first()
#if headings.len() != expected.len() or headings.zip(expected).any(((actual, wanted)) => actual != wanted) {
  panic("CSV columns do not match the CTPLEX03 workpaper")
}
#let data-rows = rows.slice(1)
#let criteria-rows = data-rows.filter(row => row.at(0) == "criteria")
#if criteria-rows.len() != 1 { panic("CTPLEX03 needs one criteria row") }
#let criteria = criteria-rows.first()
#if criteria.len() != headings.len() or criteria.at(1) != "partial" {
  panic("CTPLEX03 criteria row is malformed or missing its partial marker")
}
#let mode = criteria.at(10)
#if mode != "listado" and mode != "agrupado" { panic("Invalid CTPLEX03 report mode") }
#let entries = data-rows.filter(row => row.at(0) != "criteria")
#for row in entries {
  if row.len() != headings.len() or row.at(1) != "partial" {
    panic("CTPLEX03 row is malformed or missing its partial marker")
  }
  if row.at(0) != "external" and row.at(0) != "company_account" {
    panic("Unknown CTPLEX03 record type " + row.at(0))
  }
}
#if mode == "listado" and entries.any(row => row.at(0) != "external") {
  panic("Listed mode cannot contain company-account rows")
}

#let start-label = if criteria.at(8) == "-" { "Desde el inicio" } else { "Desde " + criteria.at(8) }
#let end-label = if criteria.at(9) == "-" { "hasta el final" } else { "hasta " + criteria.at(9) }
#set document(title: "Plan de cuentas exterior · CTPLEX03")
#set page(paper: "a4", margin: (x: 1cm, y: 1cm), numbering: "1")
#set text(size: 9pt)
#align(center)[#text(size: 15pt, weight: "bold")[Plan de cuentas exterior · CTPLEX03]]
#align(center)[#start-label · #end-label]
#v(6pt)
#block(fill: rgb("#fff1c2"), inset: 6pt)[
  *Reporte parcial.* El catálogo y las relaciones se muestran desde los CSV nativos. La equivalencia de los filtros y la presentación exacta de CONCAR no se han verificado.
]
#v(6pt)
#if mode == "listado" {
  if entries.len() == 0 { align(center)[No hay cuentas exteriores en el rango seleccionado.] }
  table(
    columns: (1.2fr, 3fr, 0.8fr),
    align: (left, left, center),
    stroke: none,
    table.header(repeat: true, [*Cuenta exterior*], [*Descripción*], [*Tipo*]),
    ..entries.map(row => (row.at(2), row.at(3), row.at(4))).flatten(),
  )
} else {
  if entries.len() == 0 { align(center)[No hay cuentas exteriores en el rango seleccionado.] }
  table(
    columns: (1fr, 2.2fr, 0.6fr, 1fr, 2.2fr, 0.6fr),
    align: (left, left, center, left, left, center),
    stroke: none,
    table.header(repeat: true,
      [*Cuenta exterior*], [*Descripción*], [*Tipo*],
      [*Cuenta empresa*], [*Descripción*], [*Tipo*],
    ),
    ..entries.map(row => {
      if row.at(0) == "external" {
        ([*#row.at(2)*], [*#row.at(3)*], [*#row.at(4)*], [], [], [])
      } else {
        ([#row.at(2)], [], [], [#row.at(5)], [#row.at(6)], [#row.at(7)])
      }
    }).flatten(),
  )
}
