#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/ctcost32.csv") }
#let rows = csv(source)
#if rows.len() == 0 { panic("The CSV is empty") }
#let headings = rows.first()
#let expected = (
  "record_type", "cost_center", "cost_center_name", "account", "account_name",
  "subjournal", "voucher", "date", "annex", "document_type", "document_number",
  "document_date", "principal_glosa", "movement_glosa", "us_debit", "us_credit",
  "mn_debit", "mn_credit", "filter_month", "filter_center_start", "filter_center_end",
  "filter_account_start", "filter_account_end", "filter_glosa", "filter_opposite_sign",
)
#if headings.len() != expected.len() or headings.zip(expected).any(((actual, wanted)) => actual != wanted) {
  panic("CSV columns do not match the CTCOST32 report")
}
#let index(name) = expected.position(heading => heading == name)
#let record-type = index("record_type")
#let cost-center = index("cost_center")
#let cost-center-name = index("cost_center_name")
#let account = index("account")
#let account-name = index("account_name")
#let subjournal = index("subjournal")
#let voucher = index("voucher")
#let date = index("date")
#let annex = index("annex")
#let document-type = index("document_type")
#let document-number = index("document_number")
#let document-date = index("document_date")
#let principal-glosa = index("principal_glosa")
#let movement-glosa = index("movement_glosa")
#let us-debit = index("us_debit")
#let us-credit = index("us_credit")
#let mn-debit = index("mn_debit")
#let mn-credit = index("mn_credit")
#let filter-month = index("filter_month")
#let filter-center-start = index("filter_center_start")
#let filter-center-end = index("filter_center_end")
#let filter-account-start = index("filter_account_start")
#let filter-account-end = index("filter_account_end")
#let filter-glosa = index("filter_glosa")
#let filter-opposite-sign = index("filter_opposite_sign")
#let amount-pattern = regex("^-?[0-9]+[.][0-9]{2}$")
#let month-pattern = regex("^[0-9]{4}-(0[1-9]|1[0-2])$")
#let check-amounts(row, columns) = {
  for column in columns {
    if row.at(column).match(amount-pattern) == none { panic("Invalid amount " + row.at(column)) }
  }
}
#let records = rows.slice(1)
#for row in records {
  if row.len() != expected.len() { panic("CSV row has the wrong number of columns") }
}
#if records.len() == 0 or records.first().at(record-type) != "criteria" {
  panic("The first record must hold the report criteria")
}
#let criteria = records.first()
#if criteria.at(filter-month).match(month-pattern) == none { panic("Invalid month; expected YYYY-MM") }
#if criteria.at(filter-center-start) == "" or criteria.at(filter-center-end) == "" {
  panic("Missing cost center range")
}
#if criteria.at(filter-center-start) > criteria.at(filter-center-end) { panic("Invalid cost center range") }
#if criteria.at(filter-account-start) == "" or criteria.at(filter-account-end) == "" {
  panic("Missing account range")
}
#if criteria.at(filter-account-start) > criteria.at(filter-account-end) { panic("Invalid account range") }
#let glosa = criteria.at(filter-glosa)
#if glosa not in ("principal", "movimientos", "ambas") { panic("Invalid glosa option " + glosa) }
#let opposite-sign = criteria.at(filter-opposite-sign)
#if opposite-sign != "S" and opposite-sign != "N" { panic("Invalid opposite-sign option") }
#let movements = ()
#let account-totals = ()
#let center-totals = ()
#let general-totals = ()
#for row in records.slice(1) {
  let kind = row.at(record-type)
  if kind == "movement" {
    if row.at(cost-center) == "" or row.at(account) == "" { panic("Movement without cost center or account") }
    let us = row.at(us-debit) != "" or row.at(us-credit) != ""
    let mn = row.at(mn-debit) != "" or row.at(mn-credit) != ""
    if us == mn { panic("A movement must carry exactly one currency") }
    check-amounts(row, if us { (us-debit, us-credit) } else { (mn-debit, mn-credit) })
    movements.push(row)
  } else if kind == "account_total" {
    if row.at(cost-center) == "" or row.at(account) == "" { panic("Invalid account total") }
    check-amounts(row, (us-debit, us-credit, mn-debit, mn-credit))
    account-totals.push(row)
  } else if kind == "center_total" {
    if row.at(cost-center) == "" { panic("Invalid cost center total") }
    check-amounts(row, (us-debit, us-credit, mn-debit, mn-credit))
    center-totals.push(row)
  } else if kind == "general_total" {
    check-amounts(row, (us-debit, us-credit, mn-debit, mn-credit))
    general-totals.push(row)
  } else {
    panic("Invalid record type " + kind)
  }
}
#if general-totals.len() != 1 { panic("The CSV must hold one general total") }
#let glosa-cell(row) = {
  let lines = ()
  if glosa != "movimientos" { lines.push(row.at(principal-glosa)) }
  if glosa != "principal" { lines.push(row.at(movement-glosa)) }
  lines.filter(line => line != "").join(linebreak())
}
#let total-cells(label, row) = (
  table.cell(colspan: 7)[*#label*],
  [*#row.at(us-debit)*], [*#row.at(us-credit)*], [*#row.at(mn-debit)*], [*#row.at(mn-credit)*],
)
#let glosa-label = (principal: "Principal", movimientos: "Movimientos", ambas: "Ambas").at(glosa)
#set document(title: "Movimiento mensual por centro de costo")
#set page(paper: "a4", flipped: true, numbering: "1", margin: (x: 1cm, y: 1.2cm))
#set text(size: 8pt)
#align(center)[#text(size: 15pt, weight: "bold")[Movimiento mensual por centro de costo]]
#align(center)[CTCOST32 · Mes: #criteria.at(filter-month) · Centros: #criteria.at(filter-center-start)–#criteria.at(filter-center-end) · Cuentas: #criteria.at(filter-account-start)–#criteria.at(filter-account-end)]
#align(center)[Glosa: #glosa-label · Signo contrario: #opposite-sign]
#v(8pt)
#let columns = (0.3in, 0.55in, 0.7in, 0.6in, 1.05in, 0.7in, 1fr, 0.75in, 0.75in, 0.85in, 0.85in)
#let alignment = (left, left, left, left, left, left, left, right, right, right, right)
#if movements.len() == 0 {
  align(center)[No hay movimientos en el rango de centros de costo y cuentas seleccionado.]
} else {
  for center-row in center-totals {
    let code = center-row.at(cost-center)
    v(8pt)
    text(size: 11pt, weight: "bold")[Centro de costo #code · #center-row.at(cost-center-name)]
    for account-row in account-totals.filter(row => row.at(cost-center) == code) {
      let entries = movements.filter(row => row.at(cost-center) == code and row.at(account) == account-row.at(account))
      v(4pt)
      text(size: 9pt, weight: "bold")[Cuenta #account-row.at(account) · #account-row.at(account-name)]
      table(
        columns: columns,
        align: alignment,
        inset: (x: 3pt, y: 2pt),
        stroke: none,
        table.header(
          repeat: true,
          table.cell(colspan: 7)[],
          table.cell(colspan: 2, align: center)[*Dólares*],
          table.cell(colspan: 2, align: center)[*M. Nacional*],
          [*SD*], [*Número*], [*Fecha*], [*Anexo*], [*Documento*], [*Fec. Doc.*], [*Glosa*],
          [*Debe*], [*Haber*], [*Debe*], [*Haber*],
        ),
        ..entries.map(row => (
          row.at(subjournal),
          row.at(voucher),
          row.at(date),
          row.at(annex),
          (row.at(document-type) + " " + row.at(document-number)).trim(),
          row.at(document-date),
          glosa-cell(row),
          row.at(us-debit),
          row.at(us-credit),
          row.at(mn-debit),
          row.at(mn-credit),
        )).flatten(),
        table.hline(),
        ..total-cells("Total cuenta " + account-row.at(account), account-row),
      )
    }
    table(
      columns: columns,
      align: alignment,
      inset: (x: 3pt, y: 2pt),
      stroke: none,
      ..total-cells("Total centro de costo " + code, center-row),
    )
  }
}
#v(10pt)
#table(
  columns: columns,
  align: alignment,
  inset: (x: 3pt, y: 2pt),
  stroke: none,
  table.hline(stroke: 0.6pt),
  ..total-cells("Total general", general-totals.first()),
)
#v(6pt)
#text(size: 7pt)[Trabajo parcial: los signos, la selección exacta de glosa y la presentación no se han comparado con resultados de CONCAR.]
