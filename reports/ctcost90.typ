#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/ctcost90.csv") }
#let rows = csv(source)
#if rows.len() < 5 { panic("CTCOST90 CSV needs a header, metadata, detail, and totals") }
#let headings = rows.first()
#let expected = (
  "record_type", "parity", "start_date", "end_date", "center_from",
  "center_to", "currency", "rubric_table", "grouping", "primary_code",
  "primary_name", "secondary_code", "secondary_name", "account",
  "account_name", "subjournal", "voucher", "document_type",
  "document_number", "document_date", "glosa", "side", "amount",
)
#if headings != expected { panic("CSV columns do not match the CTCOST90 workpaper") }
#let meta = rows.at(1)
#if meta.len() != headings.len() or meta.at(0) != "meta" or meta.at(1) != "partial" {
  panic("CTCOST90 needs one partial metadata row")
}
#let date-pattern = regex("^[0-9]{4}-[0-9]{2}-[0-9]{2}$")
#let amount-pattern = regex("^-?[0-9]+[.][0-9]{2}$")
#if meta.at(2).match(date-pattern) == none or meta.at(3).match(date-pattern) == none {
  panic("CTCOST90 dates must use YYYY-MM-DD")
}
#if meta.at(6) not in ("MN", "US") { panic("Invalid CTCOST90 currency") }
#if meta.at(7) not in ("13", "23") { panic("Invalid CTCOST90 rubric table") }
#if meta.at(8) not in ("centro", "rubro") { panic("Invalid CTCOST90 grouping") }
#let data-rows = rows.slice(2)
#let valid-types = (
  "primary", "secondary", "account", "detail", "account_total",
  "secondary_total", "primary_total", "grand_total",
)
#for row in data-rows {
  if row.len() != headings.len() or row.at(1) != "partial" {
    panic("Malformed CTCOST90 row or missing partial marker")
  }
  if row.at(0) not in valid-types { panic("Invalid CTCOST90 record type") }
  if (row.at(0) in ("detail", "account_total", "secondary_total", "primary_total", "grand_total") and row.at(22).match(amount-pattern) == none) {
    panic("Invalid CTCOST90 signed amount")
  }
}
#if data-rows.filter(row => row.at(0) == "grand_total").len() != 1 {
  panic("CTCOST90 needs exactly one general total")
}
#let report-row(row) = {
  let kind = row.at(0)
  if kind == "primary" {
    (strong(row.at(10) + " · " + row.at(9)), "")
  } else if kind == "secondary" {
    ([#h(8pt)#strong(row.at(12) + " · " + row.at(11))], "")
  } else if kind == "account" {
    ([#h(16pt)#strong(row.at(13) + " · " + row.at(14))], "")
  } else if kind == "detail" {
    let label = row.at(15) + "-" + row.at(16) + " · " + row.at(17) + " " + row.at(18) + " · " + row.at(19) + " · " + row.at(20) + " · " + row.at(21)
    ([#h(24pt)#label], row.at(22))
  } else if kind == "account_total" {
    ([#h(16pt)#strong("Total cuenta " + row.at(13))], strong(row.at(22)))
  } else if kind == "secondary_total" {
    ([#h(8pt)#strong("Total " + row.at(11) + " " + row.at(12))], strong(row.at(22)))
  } else if kind == "primary_total" {
    (strong("Total " + row.at(9) + " " + row.at(10)), strong(row.at(22)))
  } else {
    (strong("Total general"), strong(row.at(22)))
  }
}
#let company = sys.inputs.at("company", default: "")
#set document(title: "Comparativo de costos por centro y rubro · CTCOST90")
#set page(paper: "a4", flipped: true, margin: 1.3cm)
#set text(size: 8pt)
#if company != "" { align(center)[#text(size: 11pt, weight: "bold")[#company]] }
#align(center)[#text(size: 14pt, weight: "bold")[Comparativo de costos por centro y rubro · CTCOST90]]
#align(center)[#meta.at(2)–#meta.at(3) · Centros #meta.at(4)–#meta.at(5)]
#align(center)[Moneda #meta.at(6) · Tabla de rubros #meta.at(7) · Agrupación por #meta.at(8)]
#v(6pt)
#text(size: 7pt)[Trabajo parcial: se aplican los joins de CTCOMD, CTPLAN y CTTABL recuperados para los centros y rubros seleccionados. La persistencia SQL, el orden por intercalación del servidor, las duplicidades, los totales poblados y la paridad exacta del impreso y Excel siguen sin verificarse.]
#v(6pt)
#table(
  columns: (5fr, 1fr),
  align: (left, right),
  stroke: none,
  inset: (x: 3pt, y: 2pt),
  table.header(repeat: true, [*Detalle / agrupación*], [*Importe*]),
  ..data-rows.map(report-row).flatten(),
)
