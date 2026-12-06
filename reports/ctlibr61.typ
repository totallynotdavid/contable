#let source = sys.inputs.at("data", default: none)
#if source == none { panic("Provide --input data=/path/to/ctlibr61.csv") }
#let rows = csv(source)
#if rows.len() == 0 { panic("The CSV is empty") }
#let headings = rows.first()
#let index(name) = {
  let positions = headings.enumerate().filter(((i, value)) => value == name)
  if positions.len() != 1 { panic("Expected one CSV column named " + name) }
  positions.first().first()
}
#let record-type = index("record_type")
#let period = index("period")
#let currency = index("currency")
#let account-start = index("account_start")
#let account-end = index("account_end")
#let glosa = index("glosa")
#let extended-name = index("extended_name")
#let print-date = index("print_date")
#let report-date = index("report_date")
#let account = index("account")
#let account-name = index("account_name")
#let date = index("date")
#let subjournal = index("subjournal")
#let voucher = index("voucher")
#let memo = index("memo")
#let debit = index("debit")
#let credit = index("credit")
#let running-balance = index("running_balance")
#let scope = index("scope")
#let date-pattern = regex("^[0-9]{4}-[0-9]{2}-[0-9]{2}$")
#let amount-pattern = regex("^-?[0-9]+\\.[0-9]{2}$")
#let criteria = none
#let groups = (:)
#let order = ()
#let account-totals = (:)
#let general-total = none
#for row in rows.slice(1) {
  if row.len() != headings.len() { panic("CSV row has the wrong number of columns") }
  if row.at(scope) != "partial" { panic("Expected partial legacy scope") }
  if row.at(record-type) == "criteria" {
    if criteria != none { panic("Duplicate report criteria") }
    criteria = row
  } else if row.at(record-type) == "movement" {
    if row.at(date).match(date-pattern) == none { panic("Invalid movement date " + row.at(date)) }
    if row.at(account) == "" or row.at(subjournal) == "" or row.at(voucher) == "" {
      panic("Movement is missing its account or voucher key")
    }
    for value in (row.at(debit), row.at(credit), row.at(running-balance)) {
      if value.match(amount-pattern) == none { panic("Invalid amount " + value) }
    }
    let code = row.at(account)
    let group = groups.at(code, default: (name: row.at(account-name), rows: ()))
    if group.name != row.at(account-name) { panic("Conflicting account name for " + code) }
    group.rows.push(row)
    if code not in groups { order.push(code) }
    groups.insert(code, group)
  } else if row.at(record-type) == "account_total" {
    account-totals.insert(row.at(account), row)
  } else if row.at(record-type) == "general_total" {
    if general-total != none { panic("Duplicate general total") }
    general-total = row
  } else {
    panic("Invalid record type " + row.at(record-type))
  }
}
#if criteria == none { panic("Missing report criteria") }
#if criteria.at(currency) != "MN" and criteria.at(currency) != "US" { panic("Invalid currency") }
#if criteria.at(glosa) != "principal" and criteria.at(glosa) != "movimientos" {
  panic("Invalid glosa")
}
#for value in (criteria.at(extended-name), criteria.at(print-date)) {
  if value != "S" and value != "N" { panic("Invalid report option " + value) }
}
#if criteria.at(print-date) == "S" and criteria.at(report-date).match(date-pattern) == none {
  panic("Invalid report date")
}
#let company = sys.inputs.at("company", default: "")
#let company-extended = sys.inputs.at("company_extended", default: "")
#let title-name = if criteria.at(extended-name) == "S" and company-extended != "" {
  company-extended
} else {
  company
}
#set document(title: "CTLIBR61 Libro Mayor")
#set page(paper: "a4", numbering: "1", flipped: true, margin: (x: 1cm, y: 1.2cm))
#set text(size: 8pt)
#if title-name != "" { align(center)[#text(size: 11pt, weight: "bold")[#title-name]] }
#align(center)[#text(size: 15pt, weight: "bold")[CTLIBR61 · Libro Mayor]]
#align(center)[Período: #criteria.at(period) · Moneda: #criteria.at(currency) · Cuentas: #criteria.at(account-start) a #criteria.at(account-end) · Glosa: #criteria.at(glosa)]
#if criteria.at(print-date) == "S" { align(right)[Fecha: #criteria.at(report-date)] }
#v(6pt)
#set text(fill: red)
#align(center)[Paridad con el archivo oficial SUNAT y con CONCAR no verificada.]
#set text(fill: black)
#if order.len() == 0 {
  #v(12pt)
  [No journal movements matched the filters.]
} else {
  #for code in order {
    let group = groups.at(code)
    let total = account-totals.at(code)
    v(8pt)
    text(size: 10pt, weight: "bold")[#code · #group.name]
    table(
      columns: (0.85in, 0.85in, 0.65in, 1.1fr, 0.8fr, 0.8fr, 0.8fr),
      align: (left, left, left, left, right, right, right),
      inset: (x: 3pt, y: 2pt),
      stroke: none,
      table.header(
        repeat: true,
        [*Fecha*], [*Subdiario*], [*Comprobante*], [*Glosa*], [*Debe*], [*Haber*], [*Saldo*],
      ),
      ..group.rows.map(row => (
        row.at(date), row.at(subjournal), row.at(voucher), row.at(memo),
        row.at(debit), row.at(credit), row.at(running-balance),
      )).flatten(),
      table.hline(),
      [*Total*], [], [], [],
      [*#total.at(debit)*], [*#total.at(credit)*], [*#total.at(running-balance)*],
    )
  }
}
#if general-total != none {
  #v(12pt)
  #table(
    columns: (1fr, 0.8fr, 0.8fr, 0.8fr),
    align: (left, right, right, right),
    inset: (x: 3pt, y: 2pt),
    stroke: none,
    [*Total general*],
    [*#general-total.at(debit)*],
    [*#general-total.at(credit)*],
    [*#general-total.at(running-balance)*],
  )
}
