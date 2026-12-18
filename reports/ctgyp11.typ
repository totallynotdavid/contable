#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/ctgyp11.csv") }
#let rows = csv(source)
#if rows.len() < 3 { panic("CTGYP11 CSV needs a header, metadata row, and period total") }
#let headings = rows.first()
#let expected = (
  "record_type", "parity", "initial_period", "final_period", "currency",
  "line_code", "period", "account", "debit", "credit",
)
#if headings != expected { panic("CSV columns do not match the CTGYP11 workpaper") }
#let meta = rows.at(1)
#if meta.len() != headings.len() or meta.at(0) != "meta" or meta.at(1) != "partial" {
  panic("CTGYP11 CSV needs one partial metadata row")
}
#let period-pattern = regex("^[0-9]{6}$")
#let amount-pattern = regex("^-?[0-9]+[.][0-9]{2}$")
#if meta.at(2).match(period-pattern) == none or meta.at(3).match(period-pattern) == none {
  panic("CTGYP11 periods must use YYYYMM")
}
#if meta.at(4) not in ("MN", "US") { panic("CTGYP11 currency must be MN or US") }
#if meta.at(5) == "" { panic("CTGYP11 line code is required") }
#let entries = rows.slice(2).map(row => {
  if row.len() != headings.len() or row.at(1) != "partial" {
    panic("Invalid CTGYP11 row")
  }
  if row.at(0) not in ("detail", "total") { panic("Invalid CTGYP11 row type") }
  if row.at(6).match(period-pattern) == none { panic("Invalid CTGYP11 period") }
  if row.at(8).match(amount-pattern) == none or row.at(9).match(amount-pattern) == none {
    panic("Invalid CTGYP11 amount")
  }
  if row.at(0) == "detail" and row.at(7) == "" { panic("CTGYP11 account is required") }
  if row.at(0) == "total" and row.at(7) != "" { panic("CTGYP11 total cannot name an account") }
  row
})
#let totals = entries.filter(row => row.at(0) == "total")
#if totals.len() == 0 { panic("CTGYP11 CSV has no monthly totals") }
#let company = sys.inputs.at("company", default: "")
#let month-names = ("Ene", "Feb", "Mar", "Abr", "May", "Jun", "Jul", "Ago", "Set", "Oct", "Nov", "Dic")
#let month-name(period) = month-names.at(int(period.slice(4, 6)) - 1) + " " + period.slice(0, 4)
#set document(title: "Distribución por línea · CTGYP11")
#set page(paper: "a4", flipped: true, margin: 1.4cm)
#set text(size: 9pt)
#if company != "" { align(center)[#text(size: 11pt, weight: "bold")[#company]] }
#align(center)[#text(size: 14pt, weight: "bold")[Distribución por línea · CTGYP11]]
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
#text(size: 7pt)[Trabajo parcial: se agregan débitos y créditos CTCOST por cuenta y mes para la línea seleccionada, desde enero hasta el mes de corte. Los modos CBA, la interpretación de las Tablas 22/24, las fórmulas, los resúmenes y la paridad visual con CONCAR siguen sin verificarse.]
