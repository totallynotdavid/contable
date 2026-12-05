#let source = sys.inputs.at("data", default: none)
#if source == none { panic("Provide --input data=/path/to/ctdiar02.csv") }
#let rows = csv(source)
#if rows.len() == 0 { panic("The CSV is empty") }
#let headings = rows.first()
#let index(name) = {
  let positions = headings.enumerate().filter(((i, value)) => value == name)
  if positions.len() != 1 { panic("Expected one CSV column named " + name) }
  positions.first().first()
}
#let record-type = index("record_type")
#let date = index("date")
#let subjournal = index("subjournal")
#let subjournal-name = index("subjournal_name")
#let voucher = index("voucher")
#let account = index("account")
#let account-name = index("account_name")
#let glosa = index("glosa")
#let debit = index("debit")
#let credit = index("credit")
#let filter-currency = index("filter_currency")
#let filter-subjournal-start = index("filter_subjournal_start")
#let filter-subjournal-end = index("filter_subjournal_end")
#let filter-glosa = index("filter_glosa")
#let filter-voucher-totals = index("filter_voucher_totals")
#let filter-extended-name = index("filter_extended_name")
#let company = sys.inputs.at("company", default: "")
#let company-extended = sys.inputs.at("company_extended", default: "")
#let date-pattern = regex("^[0-9]{4}-[0-9]{2}-[0-9]{2}$")
#let amount-pattern = regex("^-?[0-9]+\\.[0-9]{2}$")
#let criteria = none
#let sections = ()
#let general-total = none
#for row in rows.slice(1) {
  if row.len() != headings.len() { panic("CSV row has the wrong number of columns") }
  let kind = row.at(record-type)
  if kind == "criteria" {
    if criteria != none { panic("Duplicate report criteria") }
    criteria = row
  } else if kind == "movement" {
    if row.at(date).match(date-pattern) == none {
      panic("Invalid movement date " + row.at(date))
    }
    if row.at(subjournal) == "" or row.at(voucher) == "" or row.at(account) == "" {
      panic("Movement is missing its voucher key or account")
    }
    for value in (row.at(debit), row.at(credit)) {
      if value.match(amount-pattern) == none { panic("Invalid movement amount " + value) }
    }
    if sections.len() == 0 or sections.last().subjournal != row.at(subjournal) {
      sections.push((subjournal: row.at(subjournal), name: row.at(subjournal-name), rows: ()))
    }
    sections.last().rows.push(row)
  } else if kind == "voucher_total" {
    if row.at(voucher) == "" { panic("Voucher total is missing its voucher key") }
    if sections.len() == 0 { panic("Voucher total without movements") }
    sections.last().rows.push(row)
  } else if kind == "subjournal_total" {
    if row.at(subjournal) == "" { panic("Subjournal total is missing its code") }
    if sections.len() == 0 { panic("Subjournal total without movements") }
    sections.last().total = row
  } else if kind == "general_total" {
    if general-total != none { panic("Duplicate general total") }
    general-total = row
  } else {
    panic("Invalid record type " + kind)
  }
}
#if criteria == none { panic("Missing report criteria") }
#if criteria.at(filter-currency) != "MN" and criteria.at(filter-currency) != "US" {
  panic("Invalid currency filter")
}
#if criteria.at(filter-subjournal-start) > criteria.at(filter-subjournal-end) {
  panic("Invalid subjournal range")
}
#if criteria.at(filter-glosa) != "principal" and criteria.at(filter-glosa) != "movimientos" {
  panic("Invalid glosa filter")
}
#for name in (filter-voucher-totals, filter-extended-name) {
  if criteria.at(name) != "S" and criteria.at(name) != "N" {
    panic("Invalid report option " + criteria.at(name))
  }
}
#let title-name = if criteria.at(filter-extended-name) == "S" and company-extended != "" {
  company-extended
} else {
  company
}
#set document(title: "CTDIAR02 Libro diario")
#set page(paper: "a4", numbering: "1", margin: (x: 1cm, y: 1.2cm))
#set text(size: 8pt)
#if title-name != "" { align(center)[#text(size: 11pt, weight: "bold")[#title-name]] }
#align(center)[#text(size: 15pt, weight: "bold")[CTDIAR02 · Libro diario]]
#align(center)[Moneda: #criteria.at(filter-currency) · Subdiarios: #criteria.at(filter-subjournal-start) a #criteria.at(filter-subjournal-end) · Glosa: #criteria.at(filter-glosa) · Total por comprobante: #criteria.at(filter-voucher-totals)]
#v(8pt)
#if sections.len() == 0 {
  align(center)[No journal movements matched the filters.]
} else {
  for section in sections {
    v(8pt)
    text(size: 11pt, weight: "bold")[
      Subdiario #section.subjournal#if section.name != "" [ · #section.name]
    ]
    v(3pt)
    table(
      columns: (0.78in, 0.95in, 0.55in, 1.7in, 1fr, 0.85in, 0.85in),
      align: (left, left, left, left, left, right, right),
      inset: (x: 3pt, y: 2pt),
      stroke: none,
      table.header(
        repeat: true,
        [*Fecha*], [*Comprobante*], [*Cuenta*], [*Nombre*], [*Glosa*], [*Debe*], [*Haber*],
      ),
      ..section.rows.map(row => {
        if row.at(record-type) == "movement" {
          (
            row.at(date),
            row.at(voucher),
            row.at(account),
            row.at(account-name),
            row.at(glosa),
            row.at(debit),
            row.at(credit),
          )
        } else {
          (
            "",
            text(weight: "bold")[Total #row.at(voucher)],
            "",
            "",
            "",
            text(weight: "bold")[#row.at(debit)],
            text(weight: "bold")[#row.at(credit)],
          )
        }
      }).flatten(),
      table.hline(),
      ..if "total" in section {
        (
          "",
          "",
          "",
          text(weight: "bold")[Total subdiario #section.subjournal],
          "",
          text(weight: "bold")[#section.total.at(debit)],
          text(weight: "bold")[#section.total.at(credit)],
        )
      } else { () },
    )
  }
  if general-total != none {
    v(12pt)
    table(
      columns: (0.78in, 0.95in, 0.55in, 1.7in, 1fr, 0.85in, 0.85in),
      align: (left, left, left, left, left, right, right),
      inset: (x: 3pt, y: 2pt),
      stroke: none,
      "",
      "",
      "",
      text(weight: "bold")[Total general],
      "",
      text(weight: "bold")[#general-total.at(debit)],
      text(weight: "bold")[#general-total.at(credit)],
    )
  }
}
