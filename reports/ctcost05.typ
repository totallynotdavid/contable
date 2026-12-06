#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/workpaper.csv") }
#let month = sys.inputs.at("month", default: none)
#if month == none or month.match(regex("^[0-9]{4}-(0[1-9]|1[0-2])$")) == none {
  panic("Invalid month; expected YYYY-MM")
}
#let currency = sys.inputs.at("currency", default: none)
#if currency != "MN" and currency != "US" { panic("Currency must be MN or US") }
#let center-start = sys.inputs.at("center-start", default: none)
#let center-end = sys.inputs.at("center-end", default: none)
#let center-pattern = regex("^[A-Za-z0-9]{1,6}$")
#if center-start == none or center-start.match(center-pattern) == none {
  panic("Invalid starting cost center")
}
#if center-end == none or center-end.match(center-pattern) == none {
  panic("Invalid ending cost center")
}
#if center-start > center-end { panic("Starting cost center exceeds ending cost center") }
#let sign-change = sys.inputs.at("sign-change", default: none)
#if sign-change != "S" and sign-change != "N" { panic("sign-change must be S or N") }
#let selection = (month, currency, center-start, center-end, sign-change)
#let rows = csv(source)
#if rows.len() == 0 { panic("The CSV is empty") }
#let headings = rows.first()
#let expected = (
  "month", "currency", "center_start", "center_end", "sign_change", "scope",
  "cost_center", "cost_center_name", "prior_debit", "prior_credit", "month_debit",
  "month_credit", "current_debit", "current_credit",
)
#if headings.len() != expected.len() or headings.zip(expected).any(((actual, expected)) => actual != expected) {
  panic("CSV columns do not match the CTCOST05 report")
}
#let amount-pattern = regex("^-?[0-9]+[.][0-9]{2}$")
#let centers = (:)
#for row in rows.slice(1) {
  if row.len() != headings.len() { panic("CSV row has the wrong number of columns") }
  if row.slice(0, 5) != selection {
    panic("CSV contains a different month, currency or selection than requested")
  }
  if row.at(5) != "partial" { panic("CTCOST05 scope must be partial") }
  let (center, center-name) = row.slice(6, 8)
  let amounts = row.slice(8)
  if center.match(center-pattern) == none { panic("Invalid cost center") }
  if center < center-start or center > center-end {
    panic("CSV cost center is outside the selected range")
  }
  if center-name == "" { panic("Cost center name is required") }
  for amount in amounts {
    if amount.match(amount-pattern) == none { panic("Invalid cost amount " + amount) }
  }
  let (prior-debit, prior-credit, month-debit, month-credit, current-debit, current-credit) = amounts.map(decimal)
  if prior-debit + month-debit != current-debit or prior-credit + month-credit != current-credit {
    panic("CSV current balance for cost center " + center + " is not the prior balance plus the month")
  }
  if center in centers { panic("Duplicate CSV row for cost center " + center) }
  centers.insert(center, (
    name: center-name,
    prior: (prior-debit, prior-credit),
    month: (month-debit, month-credit),
    current: (current-debit, current-credit),
  ))
}
#let zero = decimal("0.00")
#let grand = centers.values().fold(
  (prior: (zero, zero), month: (zero, zero), current: (zero, zero)),
  (totals, windows) => (
    prior: (totals.prior.at(0) + windows.prior.at(0), totals.prior.at(1) + windows.prior.at(1)),
    month: (totals.month.at(0) + windows.month.at(0), totals.month.at(1) + windows.month.at(1)),
    current: (totals.current.at(0) + windows.current.at(0), totals.current.at(1) + windows.current.at(1)),
  ),
)
#let pair-rows(code, name, windows, emphasis: false) = {
  let style(content) = if emphasis { strong(content) } else { content }
  (
    style(code), style(name), [D], style(str(windows.prior.at(0))), style(str(windows.month.at(0))), style(str(windows.current.at(0))),
    [], [], [H], str(windows.prior.at(1)), str(windows.month.at(1)), str(windows.current.at(1)),
  )
}
#set document(title: "Acumulado por centro de costo")
#set page(paper: "a4", flipped: true, numbering: "1", margin: (x: 1cm, y: 1.2cm))
#set text(size: 8pt)
#align(center)[#text(size: 14pt, weight: "bold")[Acumulado por centro de costo]]
#align(center)[CTCOST05 · Mes: #month · Moneda: #currency · Centros: #center-start–#center-end · Cambio de signo: #sign-change]
#v(8pt)
#if centers.len() == 0 {
  align(center)[No hay centros de costo en el rango seleccionado.]
} else {
  let body = ()
  for (code, windows) in centers {
    body += pair-rows(code, windows.name, windows)
  }
  layout(size => block(width: calc.min(size.width, 9cm + 1.9cm * 3), table(
    columns: (0.6in, 1fr, 0.2in, auto, auto, auto),
    align: (left, left, center, right, right, right),
    stroke: none,
    inset: (x: 3pt, y: 2pt),
    table.header(
      repeat: true,
      [*C.Costo*], [*Descripción del centro*], [], [*Saldo anterior*], [*Importe mes*], [*Saldo actual*],
    ),
    table.hline(stroke: 0.6pt),
    ..body,
    table.hline(stroke: 0.6pt),
    ..pair-rows([], [Total general], grand, emphasis: true),
  )))
}
#v(6pt)
#text(size: 7pt)[Trabajo parcial: la paridad de cálculos y presentación con CONCAR no está verificada. El debe (D) y el haber (H) se muestran por separado. El saldo anterior acumula los movimientos del año anteriores al mes seleccionado; el saldo actual lo suma al movimiento del mes. Con cambio de signo todos los importes se muestran con signo contrario.]
