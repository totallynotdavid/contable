#let source = sys.inputs.at("data", default: none)
#if source == none { panic("Provide --input data=/path/to/ledger.csv") }
#let rows = csv(source)
#if rows.len() == 0 { panic("The CSV is empty") }
#let headings = rows.first()
#let index(name) = {
  let positions = headings.enumerate().filter(((i, value)) => value == name)
  if positions.len() != 1 { panic("Expected one CSV column named " + name) }
  positions.first().first()
}
#let account = index("account")
#let name = index("name")
#let currency = index("currency")
#let date = index("date")
#let subjournal = index("subjournal")
#let voucher = index("voucher")
#let debit = index("debit")
#let credit = index("credit")
#let running = index("running_movement")
#let amount-pattern = regex("^-?[0-9]+\\.[0-9]{2}$")
#let magnitude(digits) = {
  let trimmed = digits.trim(regex("^0+"), at: start)
  if trimmed == "" { "0" } else { trimmed }
}
#let amount(value) = {
  if value.match(amount-pattern) == none { panic("Invalid amount " + value) }
  let negative = value.starts-with("-")
  let unsigned = if negative { value.slice(1) } else { value }
  let parts = unsigned.split(".")
  let digits = magnitude(parts.at(0) + parts.at(1))
  (negative and digits != "0", digits)
}
#let add-magnitude(a, b) = {
  let da = a.codepoints().map(int)
  let db = b.codepoints().map(int)
  let result = ()
  let carry = 0
  for i in range(calc.max(da.len(), db.len())) {
    let s = (
      (if i < da.len() { da.at(da.len() - 1 - i) } else { 0 })
        + (if i < db.len() { db.at(db.len() - 1 - i) } else { 0 })
        + carry
    )
    carry = if s >= 10 { 1 } else { 0 }
    result.push(s - 10 * carry)
  }
  if carry == 1 { result.push(1) }
  result.rev().map(str).join()
}
#let sub-magnitude(a, b) = {
  let da = a.codepoints().map(int)
  let db = b.codepoints().map(int)
  let result = ()
  let borrow = 0
  for i in range(da.len()) {
    let x = da.at(da.len() - 1 - i) - borrow
    let y = if i < db.len() { db.at(db.len() - 1 - i) } else { 0 }
    borrow = if x < y { 1 } else { 0 }
    result.push(if borrow == 1 { x + 10 - y } else { x - y })
  }
  magnitude(result.rev().map(str).join())
}
#let add(a, b) = {
  let (na, ma) = a
  let (nb, mb) = b
  let (n, m) = if na == nb {
    (na, add-magnitude(ma, mb))
  } else if ma.len() < mb.len() or (ma.len() == mb.len() and ma < mb) {
    (nb, sub-magnitude(mb, ma))
  } else {
    (na, sub-magnitude(ma, mb))
  }
  (n and m != "0", m)
}
#let money(value) = {
  let (negative, digits) = value
  let padded = "0" * calc.max(0, 3 - digits.len()) + digits
  (
    if negative { "-" } else { "" }
      + padded.slice(0, padded.len() - 2)
      + "."
      + padded.slice(padded.len() - 2)
  )
}
#let groups = (:)
#let order = ()
#let names = (:)
#for row in rows.slice(1) {
  for value in (row.at(account), row.at(name), row.at(currency), row.at(date)) {
    if value == "" { panic("CSV row has an empty account, name, currency or date") }
  }
  let code = row.at(account)
  let known = names.at(code, default: none)
  if known == none {
    names.insert(code, row.at(name))
  } else if known != row.at(name) {
    panic("Conflicting names for account " + code)
  }
  let key = code + "\u{0}" + row.at(currency)
  let group = groups.at(
    key,
    default: (
      name: row.at(name),
      rows: (),
      debit: (false, "0"),
      credit: (false, "0"),
      last: (false, "0"),
    ),
  )
  group.rows.push(row)
  group.debit = add(group.debit, amount(row.at(debit)))
  group.credit = add(group.credit, amount(row.at(credit)))
  group.last = amount(row.at(running))
  if key not in groups { order.push(key) }
  groups.insert(key, group)
}
#set document(title: "Libro mayor")
#set page(numbering: "1", flipped: true, margin: (x: 1.5cm, y: 2.5cm))
#set text(size: 9pt)
#align(center)[#text(size: 15pt, weight: "bold")[Libro mayor]]
#v(8pt)
#for key in order {
  let group = groups.at(key)
  let (code, unit) = key.split("\u{0}")
  v(10pt)
  table(
    columns: (0.95in, 0.75in, 0.9in, 1fr, 1fr, 1fr),
    align: (left, left, left, right, right, right),
    stroke: none,
    inset: (x: 4pt, y: 3pt),
    table.header(
      repeat: true,
      table.cell(colspan: 6, align: left)[
        #text(size: 11pt, weight: "bold")[#code #h(4pt) #group.name #h(4pt) (#unit)]
      ],
      [*Fecha*], [*Subdiario*], [*Comprobante*], [*Debe*], [*Haber*], [*Movimiento*],
    ),
    ..group
      .rows
      .map(row => (
        row.at(date),
        row.at(subjournal),
        row.at(voucher),
        row.at(debit),
        row.at(credit),
        row.at(running),
      ))
      .flatten(),
    table.hline(),
    table.footer(
      [*Total*], [], [], [*#money(group.debit)*], [*#money(group.credit)*], [*#money(group.last)*],
    ),
  )
}
