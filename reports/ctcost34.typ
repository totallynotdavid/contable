#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/workpaper.csv") }
#let month = sys.inputs.at("month", default: none)
#if month == none or month.match(regex("^[0-9]{4}-(0[1-9]|1[0-2])$")) == none {
  panic("Invalid month; expected YYYY-MM")
}
#let year = month.slice(0, 4)
#let last-month = int(month.slice(5))
#let currency = sys.inputs.at("currency", default: none)
#if currency != "MN" and currency != "US" { panic("Currency must be MN or US") }
#let center-start = sys.inputs.at("center-start", default: "")
#let center-end = sys.inputs.at("center-end", default: "")
#let center-level = sys.inputs.at("center-level", default: none)
#let center-pattern = regex("^[A-Za-z0-9]{1,6}$")
#if center-start.match(center-pattern) == none { panic("Invalid starting cost center") }
#if center-end.match(center-pattern) == none { panic("Invalid ending cost center") }
#if center-level == none { panic("Provide center-level as 1–5") }
#if center-level.match(regex("^[1-5]$")) == none { panic("Cost-center level must be 1–5") }
#let selection = (center-start, center-end, center-level)
#let rows = csv(source)
#if rows.len() == 0 { panic("The CSV is empty") }
#let headings = rows.first()
#let expected = (
  "through_month", "currency", "center_start", "center_end", "center_level",
  "cost_center", "cost_center_name", "rubric", "rubric_name", "account",
  "account_name", "month", "debit", "credit",
)
#if headings.len() != expected.len() or headings.zip(expected).any(((actual, expected)) => actual != expected) {
  panic("CSV columns do not match the CTCOST34 report")
}
#let amount-pattern = regex("^-?[0-9]+[.][0-9]{2}$")
#let month-pattern = regex("^[0-9]{4}-(0[1-9]|1[0-2])$")
#let centers = (:)
#for row in rows.slice(1) {
  if row.len() != headings.len() { panic("CSV row has the wrong number of columns") }
  if row.at(0) != month or row.at(1) != currency {
    panic("CSV contains a different month or currency than selected")
  }
  if row.slice(2, 5) != selection { panic("CSV contains a different cost-center selection") }
  let (center-code, center-name, rubric, rubric-name, account, account-name, row-month, debit, credit) = row.slice(5)
  if center-code == "" { panic("Cost-center group code is required") }
  if rubric == "" { panic("Rubric code is required") }
  if account == "" { panic("Account code is required") }
  if row-month.match(month-pattern) == none or row-month.slice(0, 4) != year or int(row-month.slice(5)) > last-month {
    panic("CSV month " + row-month + " is outside the selected year-to-date range")
  }
  for amount in (debit, credit) {
    if amount.match(amount-pattern) == none { panic("Invalid cost amount " + amount) }
  }
  let center = centers.at(center-code, default: (name: center-name, rubrics: (:)))
  if center.name != center-name { panic("Cost center " + center-code + " has more than one name") }
  let group = center.rubrics.at(rubric, default: (name: rubric-name, accounts: (:)))
  if group.name != rubric-name { panic("Rubric " + rubric + " has more than one name") }
  let entry = group.accounts.at(account, default: (name: account-name, months: (:)))
  if entry.name != account-name { panic("Account " + account + " has more than one name") }
  let index = str(int(row-month.slice(5)))
  if index in entry.months { panic("Duplicate CSV row for account " + account + " in " + row-month) }
  entry.months.insert(index, (decimal(debit), decimal(credit)))
  group.accounts.insert(account, entry)
  center.rubrics.insert(rubric, group)
  centers.insert(center-code, center)
}
#let months = range(1, last-month + 1).map(str)
#let labels = ("Ene", "Feb", "Mar", "Abr", "May", "Jun", "Jul", "Ago", "Set", "Oct", "Nov", "Dic")
#let zero = decimal("0.00")
#let add(totals, other) = months.fold(totals, (sum, key) => {
  let (debit, credit) = other.at(key, default: (zero, zero))
  let (total-debit, total-credit) = sum.at(key, default: (zero, zero))
  sum.insert(key, (total-debit + debit, total-credit + credit))
  sum
})
#let side-total(values, side) = months.fold(zero, (sum, key) => sum + values.at(key, default: (zero, zero)).at(side))
#let amounts(values, side) = months.map(key => {
  let pair = values.at(key, default: none)
  if pair == none { [–] } else { str(pair.at(side)) }
}) + (str(side-total(values, side)),)
#let pair-rows(code, name, values, emphasis: false) = {
  let style(content) = if emphasis { strong(content) } else { content }
  (
    style(code), style(name), [D], ..amounts(values, 0).map(style),
    [], [], [H], ..amounts(values, 1).map(style),
  )
}
#let column-count = 3 + months.len() + 1
#let grand = (:)
#let body = ()
#for (center-code, center) in centers {
  let center-label = if center.name == "" {
    "Centro " + center-code
  } else {
    "Centro " + center-code + " " + center.name
  }
  body.push(table.cell(colspan: column-count)[*#center-label*])
  let center-total = (:)
  for (rubric, group) in center.rubrics {
    body.push(table.cell(colspan: column-count)[*#rubric #group.name*])
    let subtotal = (:)
    for (account, entry) in group.accounts {
      body += pair-rows(account, entry.name, entry.months)
      subtotal = add(subtotal, entry.months)
    }
    body.push(table.hline(stroke: 0.4pt))
    body += pair-rows([], [Total rubro #rubric], subtotal, emphasis: true)
    center-total = add(center-total, subtotal)
  }
  body.push(table.hline(stroke: 0.6pt))
  body += pair-rows([], [Total centro #center-code], center-total, emphasis: true)
  grand = add(grand, center-total)
}
#let selection-label = [Centros: #center-start–#center-end · nivel #center-level]
#set document(title: "Consolidado por cuenta de centros de costo")
#set page(paper: "a4", flipped: true, numbering: "1", margin: (x: 1cm, y: 1.2cm))
#set text(size: 7.5pt)
#align(center)[#text(size: 14pt, weight: "bold")[Consolidado por cuenta de centros de costo]]
#align(center)[CTCOST34 · Al mes: #month · Moneda: #currency · #selection-label]
#v(6pt)
#if centers.len() == 0 {
  align(center)[No hay movimientos asignados a rubros de costo en la selección.]
} else {
  layout(size => block(width: calc.min(size.width, 9cm + 1.9cm * (months.len() + 1)), table(
    columns: (0.6in, 1fr, 0.2in) + (auto,) * (months.len() + 1),
    align: (left, left, center) + (right,) * (months.len() + 1),
    stroke: none,
    inset: (x: 3pt, y: 2pt),
    table.header(
      repeat: true,
      [*Cuenta*], [*Descripción*], [], ..months.map(key => strong(labels.at(int(key) - 1))), [*Total*],
    ),
    table.hline(stroke: 0.6pt),
    ..body,
    table.hline(stroke: 0.6pt),
    ..pair-rows([], [Total general], grand, emphasis: true),
  )))
}
#v(6pt)
#text(size: 7pt)[Trabajo parcial: la paridad de cálculos y presentación con CONCAR no está verificada. Debe (D) y haber (H) se muestran por separado; los centros del rango se agrupan por prefijo al nivel seleccionado y se consolidan por rubro de la Tabla 12 y cuenta. La agrupación por prefijo es una interpretación nativa, no una regla de legado verificada.]
