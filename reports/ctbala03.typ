#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/workpaper.csv") }
#let month = sys.inputs.at("month", default: none)
#if month == none or month.match(regex("^[0-9]{4}-(0[1-9]|1[0-2])$")) == none {
  panic("Invalid month; expected YYYY-MM")
}
#let currency = sys.inputs.at("currency", default: none)
#if currency != "MN" and currency != "US" { panic("Currency must be MN or US") }
#let format-table = sys.inputs.at("table", default: none)
#if format-table != "10" and format-table != "20" and format-table != "31" {
  panic("Format must be 10, 20, or official 31")
}
#let print-mode = sys.inputs.at("mode", default: none)
#if print-mode != "dos-columnas" and print-mode != "continuo" {
  panic("mode must be dos-columnas or continuo")
}
#let include-zero = sys.inputs.at("include-zero", default: none)
#if include-zero != "S" and include-zero != "N" { panic("include-zero must be S or N") }
#let opening-only = sys.inputs.at("opening-only", default: none)
#if opening-only != "S" and opening-only != "N" { panic("opening-only must be S or N") }
#let include-acm = sys.inputs.at("include-acm", default: none)
#if include-acm != "S" and include-acm != "N" { panic("include-acm must be S or N") }
#let include-order = sys.inputs.at("include-order", default: none)
#if include-order != "S" and include-order != "N" { panic("include-order must be S or N") }
#let page-break-passive = sys.inputs.at("page-break-passive", default: none)
#if page-break-passive != "S" and page-break-passive != "N" {
  panic("page-break-passive must be S or N")
}
#if print-mode != "continuo" and page-break-passive == "S" {
  panic("Page break in liabilities requires continuous mode")
}
#let language = sys.inputs.at("language", default: "es")
#if language != "es" and language != "en" { panic("language must be es or en") }
#let print-date-time = sys.inputs.at("print-date-time", default: "N")
#if print-date-time != "S" and print-date-time != "N" {
  panic("print-date-time must be S or N")
}
#let printed-at = sys.inputs.at("printed-at", default: "")
#if print-date-time == "S" and printed-at == "" {
  panic("Provide --input printed-at when print-date-time is S")
}
#let company = sys.inputs.at("company", default: "")
#let company-extended = sys.inputs.at("company_extended", default: "")
#let use-extended-company = sys.inputs.at("use_extended_company", default: "N")
#if use-extended-company != "S" and use-extended-company != "N" {
  panic("Invalid company-name option")
}
#if use-extended-company == "S" and company-extended == "" {
  panic("Provide --input company_extended when use_extended_company is S")
}
#let report-company = if use-extended-company == "S" { company-extended } else { company }
#let rows = csv(source)
#if rows.len() == 0 { panic("The CSV is empty") }
#let headings = rows.first()
#let expected-headings = (
  "scope", "month", "currency", "format_table", "account_type", "format_code",
  "format_name", "debit_balance", "credit_balance",
)
#if headings != expected-headings { panic("CSV columns do not match the CTBALA03 report") }
#let amount-pattern = regex("^-?[0-9]+[.][0-9]{2}$")
#let amount-cents(amount) = {
  let parts = amount.split(".")
  let whole = parts.first().replace("-", "")
  let sign = if parts.first().starts-with("-") { -1 } else { 1 }
  sign * (int(whole) * 100 + int(parts.at(1)))
}
#let grouped-digits(digits) = {
  let groups = ()
  let remaining = digits
  while remaining.len() > 3 {
    groups.insert(0, remaining.slice(remaining.len() - 3))
    remaining = remaining.slice(0, remaining.len() - 3)
  }
  groups.insert(0, remaining)
  groups.join(",")
}
#let format-net-amount(row) = {
  let debit = amount-cents(row.at(7))
  let credit = amount-cents(row.at(8))
  let net = if row.at(4) == "A" { debit - credit } else { credit - debit }
  let negative = net < 0
  let absolute = if negative { -net } else { net }
  let whole = calc.div-euclid(absolute, 100)
  let cents-part = calc.rem(absolute, 100)
  let fraction = if cents-part < 10 { "0" + str(cents-part) } else { str(cents-part) }
  let value = grouped-digits(str(whole)) + "." + fraction
  if negative { "(" + value + ")" } else { value }
}
#let entries = rows.slice(1).map(row => {
  if row.len() != headings.len() { panic("CSV row has the wrong number of columns") }
  if row.at(0) != "partial" { panic("CTBALA03 scope must be partial") }
  if row.at(1) != month or row.at(2) != currency or row.at(3) != format-table {
    panic("CSV contains a different period, currency, or balance table")
  }
  if row.at(4) != "A" and row.at(4) != "P" and row.at(4) != "O" {
    panic("Invalid balance account type")
  }
  if row.at(5) == "" or row.at(6) == "" { panic("Rubric code and name are required") }
  for amount in row.slice(7) {
    if amount.match(amount-pattern) == none { panic("Invalid rubric balance " + amount) }
  }
  row
})
#let label(kind) = if language == "en" {
  if kind == "A" { "Assets" } else if kind == "P" { "Liabilities and equity" } else { "Order accounts" }
} else {
  if kind == "A" { "Activo" } else if kind == "P" { "Pasivo y patrimonio" } else { "Cuentas de orden" }
}
#let render-section(kind) = {
  let section-rows = entries.filter(row => row.at(4) == kind)
  align(left)[*#label(kind)*]
  if section-rows.len() == 0 {
    align(center)[#if language == "en" { "No rubrics for this section." } else { "No hay rubros para esta sección." }]
  } else {
    let official-net = format-table == "31" and kind != "O"
    let official-columns = if official-net {
      (0.7in, 1.6fr, 1fr)
    } else {
      (0.7in, 1.6fr, 0.9fr, 0.9fr)
    }
    let official-align = if official-net {
      (left, left, right)
    } else {
      (left, left, right, right)
    }
    let official-header = if official-net {
      (
        [*#if language == "en" { "Rubric" } else { "Rubro" }*],
        [*#if language == "en" { "Description" } else { "Descripción" }*],
        [*#if language == "en" { "Amount" } else { "Importe" }*],
      )
    } else {
      (
        [*#if language == "en" { "Rubric" } else { "Rubro" }*],
        [*#if language == "en" { "Description" } else { "Descripción" }*],
        [*#if language == "en" { "Debit" } else { "Debe" }*],
        [*#if language == "en" { "Credit" } else { "Haber" }*],
      )
    }
    let official-cells = section-rows.map(row => if official-net {
      (row.at(5), row.at(6), format-net-amount(row))
    } else {
      (row.at(5), row.at(6), row.at(7), row.at(8))
    }).flatten()
    table(
      columns: official-columns,
      align: official-align,
      stroke: none,
      inset: (x: 3pt, y: 3pt),
      table.header(repeat: true,
        ..official-header,
      ),
      ..official-cells,
    )
  }
}
#let title-options = if language == "en" {
  ("BALANCE SHEET UP", "STATEMENT OF FINANCIAL POSITION")
} else {
  ("BALANCE GENERAL", "ESTADO DE SITUACION FINANCIERA")
}
#let title = sys.inputs.at("report_title", default: title-options.first())
#if title not in title-options {
  panic("Invalid CTBALA03 title for the selected language")
}
#let table-name = if format-table == "10" { "standard" } else if format-table == "20" { "alternate" } else { "official 3.1" }
#set document(title: title)
#set page(paper: "a4", flipped: true, numbering: "1", margin: (x: 1cm, y: 1cm))
#set text(size: 9pt)
#if report-company != "" {
  align(center)[#text(size: 11pt, weight: "bold")[#report-company]]
}
#align(center)[#text(size: 16pt, weight: "bold")[#title · CTBALA03]]
#align(center)[#month · #if language == "en" { "Currency" } else { "Moneda" }: #currency · #if language == "en" { "Format" } else { "Formato" } #format-table (#table-name) · #if language == "en" { "Opening" } else { "Apertura" }: #if opening-only == "S" { "S" } else { "N" } · ACM: #if include-acm == "S" { "S" } else { "N" } · #print-mode]
#if print-date-time == "S" {
  align(right)[#if language == "en" { "Date and time" } else { "Fecha y hora" }: #printed-at]
}
#v(8pt)
#if entries.len() == 0 {
  align(center)[#if language == "en" { "No balances for the selected month." } else { "No hay saldos para el mes seleccionado." }]
} else if print-mode == "dos-columnas" {
  grid(columns: 2, gutter: 10pt, render-section("A"), render-section("P"))
  if include-order == "S" { v(8pt); render-section("O") }
} else {
  render-section("A")
  if page-break-passive == "S" and entries.any(row => row.at(4) == "P") { pagebreak() }
  render-section("P")
  if include-order == "S" { v(8pt); render-section("O") }
}
#v(8pt)
#let parity-note = if language == "en" {
  "Partial workpaper: rubric balances are aggregated from the journal. Official 3.1 prints assets as debit minus credit and liabilities/equity as credit minus debit, with negative amounts in parentheses. Opening-only uses January subjournal 00; its order-account interaction is unverified. The title choices follow the recovered form. Notes, the exact legacy date/time text and format, and legacy layout remain unverified."
} else {
  "Trabajo parcial: los saldos por rubro se agrupan desde el diario. El Formato oficial 3.1 presenta activos como debe menos haber y pasivo/patrimonio como haber menos debe, con importes negativos entre paréntesis. Solo apertura usa el subdiario 00 de enero; su interacción con cuentas de orden no está verificada. Las opciones de título siguen el formulario recuperado. Las notas, el texto y formato legacy exactos de fecha/hora y la presentación legacy aún no están verificados."
}
#text(size: 7pt)[#parity-note]
