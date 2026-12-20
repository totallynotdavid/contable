#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/ctcost14.csv") }
#let rows = csv(source)
#if rows.len() < 2 { panic("CTCOST14 CSV needs a header and criteria row") }
#let headings = rows.first()
#let expected = (
  "record_type", "parity", "currency", "period_start", "period_end",
  "account_start", "account_end", "breakdown", "consolidate_class6",
  "page_break", "group_digits", "group", "account", "account_name",
  "cost_center", "cost_center_name", "debit_destination",
  "credit_destination", "movement_debit", "movement_credit",
  "net_movement_debit", "net_movement_credit",
)
#if headings.len() != expected.len() or headings.zip(expected).any(((actual, expected)) => actual != expected) {
  panic("CSV columns do not match the CTCOST14 report")
}
#let criteria = rows.at(1)
#if criteria.len() != headings.len() or criteria.at(0) != "criteria" or criteria.at(1) != "partial" {
  panic("CTCOST14 criteria row is missing or invalid")
}
#if criteria.at(2) != "MN" and criteria.at(2) != "US" { panic("Invalid CTCOST14 currency") }
#if criteria.at(7) != "2" and criteria.at(7) != "3" and criteria.at(7) != "both" { panic("Invalid CTCOST14 breakdown") }
#if criteria.at(8) != "N" { panic("CTCOST14 class-6 consolidation must be off") }
#if criteria.at(9) != "S" and criteria.at(9) != "N" { panic("Invalid page-break option") }
#let currency = criteria.at(2)
#let period-start = criteria.at(3)
#let period-end = criteria.at(4)
#let account-start = criteria.at(5)
#let account-end = criteria.at(6)
#let breakdown = criteria.at(7)
#let page-break = criteria.at(9)
#let amount-pattern = regex("^-?[0-9]+[.][0-9]{2}$")
#let entries = rows.slice(2).map(row => {
  if row.len() != headings.len() { panic("CTCOST14 row has the wrong number of columns") }
  if row.at(1) != "partial" { panic("CTCOST14 parity marker is missing") }
  if row.at(0) != "detail" and row.at(0) != "account_total" and row.at(0) != "group_total" and row.at(0) != "view_total" {
    panic("Invalid CTCOST14 row type")
  }
  for amount in row.slice(18, 22) {
    if amount.match(amount-pattern) == none { panic("Invalid CTCOST14 amount " + amount) }
  }
  row
})
#let details = entries.filter(row => row.at(0) == "detail")
#let account-totals = entries.filter(row => row.at(0) == "account_total")
#let group-totals = entries.filter(row => row.at(0) == "group_total")
#let view-totals = entries.filter(row => row.at(0) == "view_total")
#set document(title: "Elementos de costo por periodo · CTCOST14")
#set page(paper: "a4", flipped: true, numbering: "1", margin: (x: 0.7cm, y: 0.7cm))
#set text(size: 9pt)
#align(center)[#text(size: 15pt, weight: "bold")[Elementos de costo por periodo · CTCOST14]]
#align(center)[Periodo: #period-start–#period-end · Moneda: #currency · Cuentas: #account-start–#account-end · Quiebre: #breakdown]
#v(8pt)
#if group-totals.len() == 0 {
  align(center)[No hay movimientos para la selección.]
} else {
  for (group-index, group-total) in group-totals.enumerate() {
    if page-break == "S" and group-index > 0 { pagebreak() }
    if page-break == "N" and group-index > 0 { v(8pt) }
    text(size: 10pt, weight: "bold")[Grupo #group-total.at(11) · Debe #group-total.at(18) · Haber #group-total.at(19) · Neto #group-total.at(20) / #group-total.at(21)]
    v(3pt)
    let group-accounts = account-totals.filter(row => row.at(10) == group-total.at(10) and row.at(11) == group-total.at(11))
    for (account-index, total) in group-accounts.enumerate() {
      if page-break == "S" and account-index > 0 { pagebreak() }
      if page-break == "N" and account-index > 0 { v(6pt) }
      text(size: 10pt, weight: "bold")[Cuenta #total.at(12) · #total.at(13)]
      let lines = details.filter(row => row.at(10) == total.at(10) and row.at(11) == total.at(11) and row.at(12) == total.at(12))
      table(
        columns: (1.2fr, 1fr, 1fr, 1fr, 1fr),
        align: (left, right, right, right, right),
        stroke: none,
        inset: (x: 3pt, y: 2pt),
        table.header(repeat: true,
          [*Centro de costo*], [*Debe*], [*Haber*], [*Neto debe*], [*Neto haber*],
        ),
        ..lines.map(row => (row.at(14) + " · " + row.at(15), row.at(18), row.at(19), row.at(20), row.at(21))).flatten(),
        table.hline(),
        [*Total cuenta*], [*#total.at(18)*], [*#total.at(19)*], [*#total.at(20)*], [*#total.at(21)*],
      )
    }
    text(size: 9pt, weight: "bold")[Total grupo · Debe #group-total.at(18) · Haber #group-total.at(19) · Neto #group-total.at(20) / #group-total.at(21)]
  }
  for total in view-totals {
    v(8pt)
    text(weight: "bold")[Total vista de #total.at(10) dígitos · Debe #total.at(18) · Haber #total.at(19) · Neto #total.at(20) / #total.at(21)]
  }
}
#v(8pt)
#text(size: 8pt)[Trabajo parcial: se usa la fecha del comprobante y el rango de cuentas se aplica a cuentas del plan marcadas con centro de costo. Los importes muestran movimientos del periodo, no saldos de apertura ni saldos acumulados. La consolidación de clase 6 y la paridad de cálculo y presentación con CONCAR no están verificadas.]
