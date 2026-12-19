#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/ctcost13.csv") }
#let rows = csv(source)
#if rows.len() < 2 { panic("CTCOST13 CSV needs a header and criteria row") }
#let headings = rows.first()
#let expected = (
  "record_type", "parity", "period", "center_account_start", "center_account_end", "breakdown", "page_break",
  "group_digits", "group", "center_account", "center_name", "cost_account", "cost_name",
  "debit_us", "credit_us", "net_us", "debit_mn", "credit_mn", "net_mn",
)
#if headings.len() != expected.len() or headings.zip(expected).any(((actual, expected)) => actual != expected) {
  panic("CSV columns do not match the CTCOST13 report")
}
#let criteria = rows.at(1)
#if criteria.len() != headings.len() or criteria.at(0) != "criteria" or criteria.at(1) != "partial" {
  panic("CTCOST13 criteria row is missing or invalid")
}
#let period = criteria.at(2)
#let center-start = criteria.at(3)
#let center-end = criteria.at(4)
#let breakdown = criteria.at(5)
#let page-break = criteria.at(6)
#if breakdown != "2" and breakdown != "3" and breakdown != "both" { panic("Invalid account breakdown") }
#if page-break != "S" and page-break != "N" { panic("Invalid page-break option") }
#let amount-pattern = regex("^-?[0-9]+[.][0-9]{2}$")
#let entries = rows.slice(2).map(row => {
  if row.len() != headings.len() { panic("CTCOST13 row has the wrong number of columns") }
  if row.at(1) != "partial" { panic("CTCOST13 parity marker is missing") }
  if row.at(0) != "detail" and row.at(0) != "center_total" and row.at(0) != "group_total" and row.at(0) != "view_total" {
    panic("Invalid CTCOST13 row type")
  }
  for amount in row.slice(13, 19) {
    if amount.match(amount-pattern) == none { panic("Invalid CTCOST13 amount " + amount) }
  }
  row
})
#let details = entries.filter(row => row.at(0) == "detail")
#let center-totals = entries.filter(row => row.at(0) == "center_total")
#let group-totals = entries.filter(row => row.at(0) == "group_total")
#let view-totals = entries.filter(row => row.at(0) == "view_total")
#set document(title: "Elementos de costo · CTCOST13")
#set page(paper: "a4", flipped: true, numbering: "1", margin: (x: 0.7cm, y: 0.7cm))
#set text(size: 9pt)
#align(center)[#text(size: 15pt, weight: "bold")[Elementos de costo por centro · CTCOST13]]
#align(center)[Periodo: #period · Centro-cuentas: #center-start–#center-end · Quiebre: #breakdown · Salto por cuenta: #page-break]
#v(8pt)
#if group-totals.len() == 0 {
  align(center)[No hay movimientos para la selección.]
} else {
  for (group-index, group-total) in group-totals.enumerate() {
    if group-index > 0 and page-break == "S" { pagebreak() }
    if group-index > 0 and page-break == "N" { v(8pt) }
    text(size: 10pt, weight: "bold")[Grupo #group-total.at(8) · US #group-total.at(13) / #group-total.at(14) / #group-total.at(15) · MN #group-total.at(16) / #group-total.at(17) / #group-total.at(18)]
    v(3pt)
    let centers = center-totals.filter(row => row.at(7) == group-total.at(7) and row.at(8) == group-total.at(8))
    for (center-index, center-total) in centers.enumerate() {
      if page-break == "S" and center-index > 0 { pagebreak() }
      if page-break == "N" and center-index > 0 { v(6pt) }
      text(size: 10pt, weight: "bold")[Centro #center-total.at(9) · #center-total.at(10)]
      let center-details = details.filter(row => row.at(7) == center-total.at(7) and row.at(8) == center-total.at(8) and row.at(9) == center-total.at(9))
      table(
        columns: (0.8fr, 1.4fr, 1fr, 1fr, 1fr, 1fr, 1fr, 1fr),
        align: (left, left, right, right, right, right, right, right),
        stroke: none,
        inset: (x: 3pt, y: 2pt),
        table.header(repeat: true,
          [*Costo*], [*Cuenta*], [*US Debe*], [*US Haber*], [*US Neto*], [*MN Debe*], [*MN Haber*], [*MN Neto*],
        ),
        ..center-details.map(row => (row.at(11), row.at(12), row.at(13), row.at(14), row.at(15), row.at(16), row.at(17), row.at(18))).flatten(),
        table.hline(),
        [*Total centro*], [], [*#center-total.at(13)*], [*#center-total.at(14)*], [*#center-total.at(15)*], [*#center-total.at(16)*], [*#center-total.at(17)*], [*#center-total.at(18)*],
      )
    }
  }
  for total in view-totals {
    v(8pt)
    text(weight: "bold")[Total vista de #total.at(7) dígitos · US #total.at(13) / #total.at(14) / #total.at(15) · MN #total.at(16) / #total.at(17) / #total.at(18)]
  }
}
#v(8pt)
#text(size: 8pt)[Trabajo parcial: muestra cuentas centro (DCUENTA) y cuentas de costo de origen (DCTAORI), con el mes de la fecha del comprobante. El rango por cuenta centro, el quiebre por su prefijo y los netos debe menos haber son interpretaciones nativas; la consulta SQL y el formato impreso de CONCAR no se han verificado.]
