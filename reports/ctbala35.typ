#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" {
  panic("Provide --input data=/path/to/ctbala35.csv")
}

#let rows = csv(source)
#if rows.len() < 2 { panic("CTBALA35 CSV needs a header and criteria row") }
#let expected = (
  "record_type", "parity", "month", "currency", "annex_limit",
  "include_documents", "include_opening", "print_system_date", "company_name",
  "extended_company_name", "use_extended_company_name", "system_date",
  "account", "account_name", "annex_type", "annex", "annex_name",
  "document_type", "document_number", "document_date", "subjournal", "voucher",
  "date", "debit", "credit", "balance",
)
#if (
  rows.first().len() != expected.len() or
  rows.first().zip(expected).any(((actual, wanted)) => actual != wanted)
) {
  panic("CSV columns do not match the CTBALA35 report")
}

#let records = rows.slice(1)
#let criteria-rows = records.filter(row => row.at(0) == "criteria")
#if criteria-rows.len() != 1 {
  panic("CTBALA35 needs exactly one criteria row")
}
#let criteria = criteria-rows.first()
#let month-pattern = regex("^[0-9]{4}-(0[1-9]|1[0-2])$")
#if (
  criteria.len() != expected.len() or criteria.at(1) != "partial" or
  criteria.at(2).match(month-pattern) == none
) {
  panic("CTBALA35 criteria row is malformed")
}
#if criteria.at(2).slice(0, 4) > "2010" {
  panic("CTBALA35 is available only through 2010")
}
#if criteria.at(3) not in ("MN", "US") { panic("Currency must be MN or US") }
#if criteria.at(4).match(regex("^[0-9]{1,2}$")) == none {
  panic("Invalid annex detail limit")
}
#for index in (5, 6, 7, 10) {
  if criteria.at(index) not in ("S", "N") {
    panic("Invalid CTBALA35 selection flag")
  }
}
#if criteria.at(8) == "" or (criteria.at(10) == "S" and criteria.at(9) == "") {
  panic("Company name is required")
}
#if (
  criteria.at(7) == "S" and
  criteria.at(11).match(regex("^[0-9]{4}-[0-9]{2}-[0-9]{2}$")) == none
) {
  panic("System date is missing or malformed")
}

#let amount-pattern = regex("^-?[0-9]+[.][0-9]{2}$")
#let detail-rows = records.filter(row => row.at(0) != "criteria")
#for row in detail-rows {
  if row.len() != expected.len() or row.at(1) != "partial" {
    panic("CTBALA35 detail row does not match its criteria")
  }
  for index in (2, 3, 4, 5, 6, 7, 8, 9, 10, 11) {
    if row.at(index) != criteria.at(index) {
      panic("CTBALA35 detail row does not match its criteria")
    }
  }
  if (
    row.at(0) not in ("account", "annex", "document") or
    row.at(12) == "" or row.at(13) == ""
  ) {
    panic("Invalid CTBALA35 account row")
  }
  if (
    row.at(23).match(amount-pattern) == none or
    row.at(24).match(amount-pattern) == none or
    row.at(25).match(amount-pattern) == none
  ) {
    panic("Invalid CTBALA35 amount")
  }
  if row.at(0) in ("annex", "document") and row.at(15) == "" {
    panic("CTBALA35 annex row needs an annex code")
  }
  if row.at(0) == "document" and (criteria.at(5) != "S" or row.at(18) == "") {
    panic("Invalid CTBALA35 document detail")
  }
}
#let shown-company = if criteria.at(10) == "S" {
  criteria.at(9)
} else {
  criteria.at(8)
}
#let currency = criteria.at(3)
#let selected-month = criteria.at(2)
#let account-rows = detail-rows.filter(row => row.at(0) == "account")
#let row-name = row => if row.at(0) == "account" {
  "Cuenta"
} else if row.at(0) == "annex" {
  "Anexo"
} else {
  "Documento"
}
#let annex-label = row => if row.at(15) == "" { "" } else {
  row.at(14) + "/" + row.at(15) + " " + row.at(16)
}
#let document-label = row => if row.at(0) != "document" { "" } else {
  let document = row.at(17) + " " + row.at(18)
  let voucher = row.at(20) + "/" + row.at(21)
  document + " · " + row.at(19) + " · " + voucher + " · " + row.at(22)
}

#set document(title: "Libro de Inventarios y Balances · CTBALA35")
#set page(paper: "a4", flipped: true, numbering: "1", margin: (x: 1cm, y: 1cm))
#set text(size: 8pt)
#align(center)[#text(size: 15pt, weight: "bold")[
  LIBRO DE INVENTARIOS Y BALANCES · CTBALA35
]]
#align(center)[#shown-company · #selected-month · Moneda: #currency]
#if criteria.at(7) == "S" { align(right)[Fecha de emisión: #criteria.at(11)] }
#v(5pt)
#block(fill: rgb("#fff1c2"), inset: 7pt)[
  *Portación parcial del formato anterior, vigente hasta 2010.* Se usan los
  importes contabilizados en la moneda elegida. Incluir apertura conserva la
  historia anterior y los subdiarios 00 y 92; la selección de anexos por saldo
  y el detalle se deben comparar con una salida poblada de CONCAR.
]
#v(5pt)
#if account-rows.len() == 0 {
  align(center)[No hay movimientos para los filtros seleccionados.]
} else {
  table(
    columns: (0.55in, 0.55in, 1fr, 1.4fr, 1.1fr, 0.8fr, 0.8fr, 0.8fr),
    align: (left, left, left, left, left, right, right, right),
    stroke: none,
    inset: (x: 3pt, y: 2.5pt),
    table.header(repeat: true,
      [*Registro*], [*Cuenta*], [*Anexo*], [*Documento*], [*Descripción*],
      [*Debe*], [*Haber*], [*Saldo*],
    ),
    ..detail-rows.map(row => (
      row-name(row),
      row.at(12),
      annex-label(row),
      document-label(row),
      if row.at(0) == "account" {
        row.at(13)
      } else {
        row.at(16)
      },
      row.at(23), row.at(24), row.at(25),
    )).flatten(),
  )
}
