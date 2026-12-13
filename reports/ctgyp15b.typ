#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/ctgyp15b.csv") }
#let rows = csv(source)
#if rows.len() < 3 { panic("CTGYP15b CSV needs a header, criteria row, and total") }
#let headings = rows.first()
#let expected = (
  "record_type", "parity", "initial_month", "final_month", "currency",
  "delegation", "delegation_name", "format_table", "month", "format_code",
  "format_name", "account", "account_name", "debit", "credit",
)
#if headings != expected { panic("CSV columns do not match the CTGYP15b contract") }
#let index(name) = {
  let positions = headings.enumerate().filter(((i, value)) => value == name)
  if positions.len() != 1 { panic("Expected one CSV column named " + name) }
  positions.first().first()
}
#let month-pattern = regex("^[0-9]{4}-(0[1-9]|1[0-2])$")
#let amount-pattern = regex("^-?[0-9]+[.][0-9]{2}$")
#let report-rows = rows.slice(1)
#let criteria-rows = report-rows.filter(row => row.at(0) == "meta")
#if criteria-rows.len() != 1 { panic("CTGYP15b needs one criteria row") }
#let criteria = criteria-rows.first()
#if criteria.len() != headings.len() or criteria.at(index("parity")) != "partial" {
  panic("CTGYP15b criteria row is malformed or missing its partial marker")
}
#for field in ("initial_month", "final_month") {
  if criteria.at(index(field)).match(month-pattern) == none {
    panic("Invalid month in " + field)
  }
}
#if criteria.at(index("currency")) != "MN" and criteria.at(index("currency")) != "US" {
  panic("Invalid CTGYP15b currency")
}
#let grand-rows = report-rows.filter(row => row.at(0) == "grand_total")
#if grand-rows.len() != 1 or report-rows.last().at(0) != "grand_total" {
  panic("CTGYP15b needs one final grand total")
}
#for row in report-rows {
  if row.len() != headings.len() or row.at(index("parity")) != "partial" {
    panic("CTGYP15b row is malformed or missing its partial marker")
  }
  if row.at(0) not in ("meta", "detail", "month_total", "grand_total") {
    panic("Invalid CTGYP15b record type " + row.at(0))
  }
  if row.at(0) != "meta" {
    for field in ("debit", "credit") {
      if row.at(index(field)).match(amount-pattern) == none {
        panic("Invalid amount in " + field)
      }
    }
  }
}
#let detail-rows = report-rows.filter(row => row.at(0) == "detail")
#set document(title: "Estado de GyP por OT · CTGYP15b")
#set page(paper: "a3", flipped: true, margin: (x: 0.8cm, y: 0.8cm))
#set text(size: 8pt)
#align(center)[#text(size: 15pt, weight: "bold")[Estado de Ganancias y Pérdidas por OT · CTGYP15b]]
#align(center)[Delegación #criteria.at(index("delegation")) · #criteria.at(index("delegation_name")) · #criteria.at(index("currency"))]
#align(center)[Periodo #criteria.at(index("initial_month"))–#criteria.at(index("final_month")) · Formato de cuentas #criteria.at(index("format_table"))]
#v(5pt)
#text(size: 8pt)[Trabajo parcial. Se muestran movimientos debitados y acreditados por mes y cuenta del formato 21 para la delegación seleccionada. El filtro DVANEXO, la agrupación, los cálculos del análisis y la presentación heredada aún no se han comparado con una salida poblada de CONCAR.]
#v(7pt)
#if detail-rows.len() == 0 { align(center)[No hay movimientos para los filtros seleccionados.] }
#let cells(row) = {
  if row.at(0) == "detail" {
    (
      row.at(index("month")),
      row.at(index("delegation")) + " · " + row.at(index("delegation_name")),
      row.at(index("format_code")) + " · " + row.at(index("format_name")),
      row.at(index("account")) + " · " + row.at(index("account_name")),
      row.at(index("debit")),
      row.at(index("credit")),
    )
  } else {
    (
      row.at(index("month")),
      "",
      "",
      if row.at(0) == "grand_total" { "TOTAL GENERAL" } else { "Total mensual" },
      row.at(index("debit")),
      row.at(index("credit")),
    )
  }
}
#table(
  columns: (0.8fr, 1fr, 1.4fr, 2fr, 0.8fr, 0.8fr),
  align: (left, left, left, left, right, right),
  stroke: none,
  inset: (x: 3pt, y: 2pt),
  table.header(repeat: true,
    [*Mes*], [*Delegación*], [*Formato*], [*Cuenta*], [*Debe*], [*Haber*],
  ),
  ..report-rows.filter(row => row.at(0) != "meta").map(row => cells(row)).flatten(),
)
