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
#let subtotals = sys.inputs.at("subtotals", default: none)
#if subtotals != "rubric" and subtotals != "account" {
  panic("subtotals must be rubric or account")
}
#let paginate = sys.inputs.at("paginate", default: none)
#if paginate != "S" and paginate != "N" { panic("paginate must be S or N") }
#let selection = (month, currency, center-start, center-end, subtotals, paginate)
#let rows = csv(source)
#if rows.len() == 0 { panic("The CSV is empty") }
#let headings = rows.first()
#let expected = (
  "through_month", "currency", "center_start", "center_end", "subtotals", "paginate",
  "cost_center", "cost_center_name", "rubric", "rubric_name", "account",
  "account_name", "month", "debit", "credit",
)
#if headings.len() != expected.len() or headings.zip(expected).any(((actual, expected)) => actual != expected) {
  panic("CSV columns do not match the CTCOST30 report")
}
#let amount-pattern = regex("^-?[0-9]+[.][0-9]{2}$")
#let month-pattern = regex("^[0-9]{4}-(0[1-9]|1[0-2])$")
#let centers = (:)
#for row in rows.slice(1) {
  if row.len() != headings.len() { panic("CSV row has the wrong number of columns") }
  if row.slice(0, 6) != selection {
    panic("CSV contains a different month, currency or selection than requested")
  }
  let (center, center-name, rubric, rubric-name, account, account-name, row-month, debit, credit) = row.slice(6)
  if center.match(center-pattern) == none { panic("Invalid cost center") }
  if center < center-start or center > center-end {
    panic("CSV cost center is outside the selected range")
  }
  if center-name == "" { panic("Cost center name is required") }
  if rubric == "" { panic("Rubric code is required") }
  if account == "" { panic("Account code is required") }
  if row-month.match(month-pattern) == none or row-month.slice(0, 4) != year or int(row-month.slice(5)) > last-month {
    panic("CSV month " + row-month + " is outside the selected year-to-date range")
  }
  for amount in (debit, credit) {
    if amount.match(amount-pattern) == none { panic("Invalid cost amount " + amount) }
  }
  let group = centers.at(center, default: (name: center-name, rubrics: (:)))
  if group.name != center-name { panic("Cost center " + center + " has more than one name") }
  let rubric-group = group.rubrics.at(rubric, default: (name: rubric-name, accounts: (:)))
  if rubric-group.name != rubric-name { panic("Rubric " + rubric + " has more than one name") }
  let entry = rubric-group.accounts.at(account, default: (name: account-name, months: (:)))
  if entry.name != account-name { panic("Account " + account + " has more than one name") }
  let index = str(int(row-month.slice(5)))
  if index in entry.months { panic("Duplicate CSV row for account " + account + " in " + row-month) }
  entry.months.insert(index, (decimal(debit), decimal(credit)))
  rubric-group.accounts.insert(account, entry)
  group.rubrics.insert(rubric, rubric-group)
  centers.insert(center, group)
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
#let center-table(code, group) = {
  let center-total = (:)
  let body = ()
  if subtotals == "rubric" {
    for (rubric, rubric-group) in group.rubrics {
      body.push(table.cell(colspan: column-count)[*#rubric #rubric-group.name*])
      let subtotal = (:)
      for (account, entry) in rubric-group.accounts {
        body += pair-rows(account, entry.name, entry.months)
        subtotal = add(subtotal, entry.months)
      }
      body.push(table.hline(stroke: 0.4pt))
      body += pair-rows([], [Total rubro #rubric], subtotal, emphasis: true)
      body.push(table.hline(stroke: 0.4pt))
      center-total = add(center-total, subtotal)
    }
  } else {
    let accounts = (:)
    for (rubric, rubric-group) in group.rubrics {
      for (account, entry) in rubric-group.accounts {
        accounts.insert(account, entry)
      }
    }
    for code in accounts.keys().sorted() {
      let entry = accounts.at(code)
      body += pair-rows(code, entry.name, entry.months)
      center-total = add(center-total, entry.months)
    }
    body.push(table.hline(stroke: 0.4pt))
  }
  body += pair-rows([], [Total centro #code], center-total, emphasis: true)
  (center-total, block[
    #align(left)[*Centro de costo #code · #group.name*]
    #layout(size => block(width: calc.min(size.width, 9cm + 1.9cm * (months.len() + 1)), table(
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
    )))
  ])
}
#let grand = (:)
#let pages = ()
#for (center, group) in centers {
  let (center-total, rendered) = center-table(center, group)
  grand = add(grand, center-total)
  pages.push(rendered)
}
#let subtotals-label = if subtotals == "rubric" { "rubro" } else { "cuenta" }
#let report-header() = {
  align(center)[#text(size: 14pt, weight: "bold")[Comparativo anual de centro de costo por rubro-cuenta]]
  align(center)[CTCOST30 · Al mes: #month · Moneda: #currency · Centros: #center-start–#center-end · Subtotales: #subtotals-label]
  v(6pt)
}
#set document(title: "Comparativo anual de centro de costo por rubro-cuenta")
#set page(paper: "a4", flipped: true, numbering: "1", margin: (x: 1cm, y: 1.2cm))
#set text(size: 7.5pt)
#report-header()
#if centers.len() == 0 {
  align(center)[No hay movimientos asignados a rubros de costo en el rango seleccionado.]
} else {
  for (index, rendered) in pages.enumerate() {
    if paginate == "S" and index > 0 {
      pagebreak()
      report-header()
    }
    rendered
    if paginate == "N" and index + 1 < pages.len() { v(10pt) }
  }
  v(10pt)
  layout(size => block(width: calc.min(size.width, 9cm + 1.9cm * (months.len() + 1)), table(
    columns: (0.6in, 1fr, 0.2in) + (auto,) * (months.len() + 1),
    align: (left, left, center) + (right,) * (months.len() + 1),
    stroke: none,
    inset: (x: 3pt, y: 2pt),
    ..pair-rows([], [Total general], grand, emphasis: true),
  )))
}
#v(6pt)
#text(size: 7pt)[Trabajo parcial: la paridad de cálculos y presentación con CONCAR no está verificada. Debe (D) y haber (H) se muestran por separado; los movimientos de enero al mes seleccionado se agrupan por centro de costo, rubro de la Tabla 12 y cuenta.]
