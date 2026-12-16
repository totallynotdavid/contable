#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/ctdiar05.csv") }
#let rows = csv(source)
#if rows.len() < 2 { panic("The CSV needs a header and criteria row") }
#let headings = rows.first()
#let expected = (
  "record_type", "parity", "currency", "month", "subjournal_start",
  "subjournal_end", "digits", "heading_mode", "split_by_subjournal",
  "subjournal", "subjournal_name", "account", "account_name", "debit", "credit",
)
#if headings != expected { panic("CSV columns do not match CTDIAR05 workpaper") }
#let index(name) = {
  let positions = headings.enumerate().filter(((i, value)) => value == name)
  if positions.len() != 1 { panic("Expected one CSV column named " + name) }
  positions.first().first()
}
#let criteria = rows.at(1)
#if criteria.len() != headings.len() or criteria.at(index("record_type")) != "criteria" {
  panic("CTDIAR05 criteria row must follow the header")
}
#let month-pattern = regex("^[0-9]{4}-(0[1-9]|1[0-2])$")
#if (
  criteria.at(index("parity")) != "partial"
  or not (criteria.at(index("currency")) == "MN" or criteria.at(index("currency")) == "US")
  or criteria.at(index("month")).match(month-pattern) == none
  or not (criteria.at(index("digits")) == "2" or criteria.at(index("digits")) == "3" or criteria.at(index("digits")) == "12")
  or not (criteria.at(index("heading_mode")) == "standard" or criteria.at(index("heading_mode")) == "5.1")
  or not (criteria.at(index("split_by_subjournal")) == "S" or criteria.at(index("split_by_subjournal")) == "N")
) { panic("Invalid CTDIAR05 criteria") }
#let amount-pattern = regex("^-?[0-9]+[.][0-9]{2}$")
#let sections = ()
#let current = none
#let grand-total = none
#for row in rows.slice(2) {
  if row.len() != headings.len() or row.at(index("parity")) != "partial" {
    panic("CTDIAR05 row has an invalid shape or parity value")
  }
  for field in (
    "currency", "month", "subjournal_start", "subjournal_end", "digits",
    "heading_mode", "split_by_subjournal",
  ) {
    if row.at(index(field)) != criteria.at(index(field)) {
      panic("CTDIAR05 row differs from its criteria")
    }
  }
  for amount in (row.at(index("debit")), row.at(index("credit"))) {
    if amount.match(amount-pattern) == none { panic("Invalid CTDIAR05 amount " + amount) }
  }
  let record-type = row.at(index("record_type"))
  if record-type == "subjournal_header" {
    if row.at(index("subjournal")) == "" { panic("CTDIAR05 subjournal header needs a code") }
    if current != none {
      if current.total == none { panic("CTDIAR05 section is missing its subtotal") }
      sections.push(current)
    }
    current = (code: row.at(index("subjournal")), name: row.at(index("subjournal_name")), rows: (), total: none)
  } else if record-type == "account" {
    if current == none or row.at(index("subjournal")) != current.code or row.at(index("account")) == "" {
      panic("CTDIAR05 account row does not match a subjournal")
    }
    current.rows.push(row)
  } else if record-type == "subjournal_total" {
    if current == none or row.at(index("subjournal")) != current.code or current.total != none {
      panic("Unexpected CTDIAR05 subjournal total")
    }
    current.total = row
  } else if record-type == "grand_total" {
    if grand-total != none or row != rows.last() { panic("CTDIAR05 grand total must be final and unique") }
    grand-total = row
  } else {
    panic("Unknown CTDIAR05 row type")
  }
}
#if current != none {
  if current.total == none { panic("CTDIAR05 section is missing its subtotal") }
  sections.push(current)
}
#if grand-total == none { panic("CTDIAR05 grand total is required") }

#let currency = criteria.at(index("currency"))
#let month = criteria.at(index("month"))
#let digits = criteria.at(index("digits"))
#let heading-mode = criteria.at(index("heading_mode"))
#set document(title: "Reporte Diario Resumen")
#set page(paper: "a4", margin: (x: 1.2cm, y: 1.2cm))
#set text(size: 9pt)
#align(center)[
  #text(size: 14pt, weight: "bold")[Reporte Diario Resumen#if heading-mode == "5.1" [ · Formato 5.1]]
]
#align(center)[Período: #month · Moneda: #currency · Cuenta a #digits dígitos]
#align(center)[Subdiarios: #criteria.at(index("subjournal_start")) a #criteria.at(index("subjournal_end"))]
#v(7pt)
#text(size: 7pt, fill: gray)[
  Paridad parcial: no se verificaron la consulta SQL, el campo de fecha, los
  acumuladores, los encabezados ni el orden y diseño impresos heredados. La
  opción Hoja por Subdiario es solo pantalla en CONCAR; aquí genera saltos de
  página en Typst.
]
#v(5pt)
#if sections.len() == 0 {
  align(center)[No hay movimientos en el período seleccionado.]
} else {
  for (section-index, section) in sections.enumerate() {
    if section-index > 0 {
      if criteria.at(index("split_by_subjournal")) == "S" { pagebreak() } else { v(8pt) }
    }
    text(weight: "bold")[Subdiario #section.code#if section.name != "" [ · #section.name]]
    v(4pt)
    table(
      columns: (1fr, 3fr, 1fr, 1fr),
      align: (left, left, right, right),
      stroke: 0.4pt,
      inset: (x: 3pt, y: 2pt),
      table.header(repeat: true, [*Cuenta*], [*Descripción*], [*Debe*], [*Haber*]),
      ..section.rows.map(row => (
        row.at(index("account")),
        row.at(index("account_name")),
        row.at(index("debit")),
        row.at(index("credit")),
      )).flatten(),
      table.hline(),
      [*Total subdiario*], [], [*#section.total.at(index("debit"))*], [*#section.total.at(index("credit"))*],
    )
  }
  v(8pt)
  align(right)[*Total general* · Debe #grand-total.at(index("debit")) · Haber #grand-total.at(index("credit"))]
}
