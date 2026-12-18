#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/ctgyp10.csv") }
#let rows = csv(source)
#if rows.len() < 3 { panic("CTGYP10 CSV needs a header, metadata row, and period total") }
#let headings = rows.first()
#let expected = (
  "record_type", "parity", "initial_period", "final_period", "currency",
  "line_code", "period", "account", "debit", "credit",
)
#if headings != expected { panic("CSV columns do not match the CTGYP10 workpaper") }
#let meta = rows.at(1)
#if meta.len() != headings.len() or meta.at(0) != "meta" or meta.at(1) != "partial" {
  panic("CTGYP10 CSV needs one partial metadata row")
}
#let period-pattern = regex("^[0-9]{6}$")
#let amount-pattern = regex("^-?[0-9]+[.][0-9]{2}$")
#if meta.at(2).match(period-pattern) == none or meta.at(3).match(period-pattern) == none {
  panic("CTGYP10 periods must use YYYYMM")
}
#if meta.at(4) not in ("MN", "US") { panic("CTGYP10 currency must be MN or US") }
#if meta.at(5) == "" { panic("CTGYP10 line code is required") }
#let entries = rows.slice(2).map(row => {
  if row.len() != headings.len() or row.at(1) != "partial" {
    panic("Invalid CTGYP10 row")
  }
  if row.at(0) not in ("detail", "total") { panic("Invalid CTGYP10 row type") }
  if row.at(6).match(period-pattern) == none { panic("Invalid CTGYP10 period") }
  if row.at(8).match(amount-pattern) == none or row.at(9).match(amount-pattern) == none {
    panic("Invalid CTGYP10 amount")
  }
  if row.at(0) == "detail" and row.at(7) == "" { panic("CTGYP10 account is required") }
  if row.at(0) == "total" and row.at(7) != "" { panic("CTGYP10 total cannot name an account") }
  row
})
#let totals = entries.filter(row => row.at(0) == "total")
#if totals.len() == 0 { panic("CTGYP10 CSV has no monthly totals") }
#let company = sys.inputs.at("company", default: "")
#let month-names = ("Ene", "Feb", "Mar", "Abr", "May", "Jun", "Jul", "Ago", "Set", "Oct", "Nov", "Dic")
#let month-name(period) = month-names.at(int(period.slice(4, 6)) - 1) + " " + period.slice(0, 4)
#set document(title: "Anual por centro de costos · CTGYP10")
#set page(paper: "a4", flipped: true, margin: 1.4cm)
#set text(size: 9pt)
#if company != "" { align(center)[#text(size: 11pt, weight: "bold")[#company]] }
#align(center)[#text(size: 14pt, weight: "bold")[Anual por centro de costos · CTGYP10]]
#align(center)[#meta.at(2)–#meta.at(3) · Moneda: #meta.at(4) · Línea: #meta.at(5)]
#v(8pt)
#for total in totals {
  let month = total.at(6)
  let details = entries.filter(row => row.at(0) == "detail" and row.at(6) == month)
  text(weight: "bold", size: 11pt)[#month-name(month)]
  table(
    columns: (2fr, 1fr, 1fr),
    align: (left, right, right),
    stroke: none,
    inset: (x: 4pt, y: 3pt),
    table.header(repeat: true, [*Cuenta*], [*Debe*], [*Haber*]),
    ..details.map(row => (row.at(7), row.at(8), row.at(9))).flatten(),
    strong("Total"),
    strong(total.at(8)),
    strong(total.at(9)),
  )
  v(8pt)
}
#v(4pt)
#text(size: 7pt)[Trabajo parcial: el informe suma débitos y créditos CTCOST por cuenta y mes para la línea seleccionada. La clasificación de las Tablas 62/64, los rubros en cero, el consolidado, las fórmulas de presentación y la paridad visual con CONCAR siguen sin verificarse.]
