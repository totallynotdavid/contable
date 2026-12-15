#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" {
  panic("Provide --input data=/path/to/ctgyp09.csv")
}
#let rows = csv(source)
#let headings = rows.first()
#let expected = (
  "record_type", "parity", "month", "currency", "line_code", "account",
  "scope", "debit", "credit",
)
#if rows.len() < 3 or headings != expected {
  panic("CSV does not match the CTGYP09 workpaper")
}
#let meta = rows.at(1)
#if meta.len() != headings.len() or meta.at(0) != "meta" or meta.at(1) != "partial" {
  panic("CTGYP09 needs one partial metadata row")
}
#let month-pattern = regex("^[0-9]{4}-(0[1-9]|1[0-2])$")
#if meta.at(2).match(month-pattern) == none { panic("Invalid CTGYP09 month") }
#if meta.at(3) != "MN" and meta.at(3) != "US" { panic("Invalid CTGYP09 currency") }
#if meta.at(6) not in ("mes", "acumulado", "ambos") { panic("Invalid CTGYP09 columns") }
#let amount-pattern = regex("^-?[0-9]+[.][0-9]{2}$")
#let entries = rows.slice(2).map(row => {
  if row.len() != headings.len() or row.at(1) != "partial" {
    panic("Invalid CTGYP09 row")
  }
  if row.at(0) not in ("detail", "total") { panic("Invalid CTGYP09 row type") }
  if row.at(6) not in ("mes", "acumulado") { panic("Invalid CTGYP09 scope") }
  if row.at(7).match(amount-pattern) == none or row.at(8).match(amount-pattern) == none {
    panic("Invalid CTGYP09 amount")
  }
  row
})
#let month-rows = entries.filter(row => row.at(6) == "mes")
#let accumulated-rows = entries.filter(row => row.at(6) == "acumulado")
#if meta.at(6) == "mes" and accumulated-rows.len() > 0 {
  panic("CTGYP09 CSV has unexpected accumulated rows")
}
#if meta.at(6) == "acumulado" and month-rows.len() > 0 {
  panic("CTGYP09 CSV has unexpected monthly rows")
}
#let company = sys.inputs.at("company", default: "")
#let ctgyp09-scope-name(scope) = if scope == "mes" { "Mes" } else { "Acumulado enero–" + meta.at(2) }
#let report-scope = if meta.at(6) == "ambos" { "Mes y acumulado" } else { ctgyp09-scope-name(meta.at(6)) }
#set document(title: "Estado de ganancias y pérdidas por línea · CTGYP09")
#set page(paper: "a4", margin: 1.6cm)
#set text(size: 9pt)
#if company != "" { align(center)[#text(size: 11pt, weight: "bold")[#company]] }
#align(center)[#text(size: 14pt, weight: "bold")[Estado de ganancias y pérdidas por línea · CTGYP09]]
#align(center)[Mes: #meta.at(2) · Moneda: #meta.at(3) · Línea: #meta.at(4) · #report-scope]
#v(8pt)
#let report-table(title, rows) = {
  if rows.len() > 0 {
    text(weight: "bold")[#title]
    table(
      columns: (2fr, 1fr, 1fr),
      align: (left, right, right),
      stroke: none,
      inset: (x: 4pt, y: 3pt),
      table.header(repeat: true, [*Cuenta*], [*Debe*], [*Haber*]),
      ..rows.map(row => (
        if row.at(0) == "total" { strong("Total") } else { row.at(5) },
        if row.at(0) == "total" { strong(row.at(7)) } else { row.at(7) },
        if row.at(0) == "total" { strong(row.at(8)) } else { row.at(8) },
      )).flatten(),
    )
    v(8pt)
  }
}
#align(center)[
  #layout(size => block(
    width: calc.min(size.width, 6.3in),
    [
      #report-table("Mes", month-rows)
      #report-table("Acumulado", accumulated-rows)
    ],
  ))
]
#v(8pt)
#text(size: 7pt)[Trabajo parcial: este reporte presenta movimientos CTCOST por cuenta para la línea seleccionada. La agrupación y fórmulas de las Tablas 62/64, los modos resumen y consolidado, y la paridad visual con CONCAR siguen sin implementarse o verificarse.]
