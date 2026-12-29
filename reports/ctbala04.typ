#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/workpaper.csv") }
#let month = sys.inputs.at("month", default: none)
#if month == none or month.match(regex("^[0-9]{4}-(0[1-9]|1[0-2])$")) == none {
  panic("Invalid month; expected YYYY-MM")
}
#let currency = sys.inputs.at("currency", default: none)
#if currency != "MN" and currency != "US" { panic("Currency must be MN or US") }
#let format-table = sys.inputs.at("table", default: "10")
#if format-table != "10" and format-table != "20" { panic("Format must be 10 or 20") }
#let print-mode = sys.inputs.at("mode", default: "dos-columnas")
#if print-mode != "dos-columnas" and print-mode != "continuo" {
  panic("mode must be dos-columnas or continuo")
}
#let include-zero = sys.inputs.at("include-zero", default: "N")
#if include-zero != "S" and include-zero != "N" { panic("include-zero must be S or N") }
#let include-order = sys.inputs.at("include-order", default: "N")
#if include-order != "S" and include-order != "N" { panic("include-order must be S or N") }
#let page-break-passive = sys.inputs.at("page-break-passive", default: "N")
#if page-break-passive != "S" and page-break-passive != "N" {
  panic("page-break-passive must be S or N")
}
#if print-mode != "continuo" and page-break-passive == "S" {
  panic("Page break in liabilities requires continuous mode")
}
#let language = sys.inputs.at("language", default: "es")
#if language != "es" and language != "en" { panic("language must be es or en") }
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
  "format_name", "historical", "adjustment", "adjusted",
)
#if headings != expected-headings { panic("CSV columns do not match the CTBALA04 report") }
#let amount-pattern = regex("^-?[0-9]+[.][0-9]{2}$")
#let entries = rows.slice(1).map(row => {
  if row.len() != headings.len() { panic("CSV row has the wrong number of columns") }
  if row.at(0) != "partial" { panic("CTBALA04 scope must be partial") }
  if row.at(1) != month or row.at(2) != currency or row.at(3) != format-table {
    panic("CSV contains a different period, currency, or balance table")
  }
  if row.at(4) != "A" and row.at(4) != "P" and row.at(4) != "O" {
    panic("Invalid balance account type")
  }
  if row.at(5) == "" or row.at(6) == "" { panic("Rubric code and name are required") }
  for amount in row.slice(7) {
    if amount.match(amount-pattern) == none { panic("Invalid rubric amount " + amount) }
  }
  row
})
#let label(kind) = if language == "en" {
  if kind == "A" { "Assets" } else if kind == "P" { "Liabilities and equity" } else { "Order accounts" }
} else {
  if kind == "A" { "Activo" } else if kind == "P" { "Pasivo y patrimonio" } else { "Cuentas de orden" }
}
#let total-label(kind) = if language == "en" {
  if kind == "A" { "TOTAL ASSETS" } else { "TOTAL LIABILITIES AND EQUITY" }
} else {
  if kind == "A" { "TOTAL ACTIVOS" } else { "TOTAL PASIVOS Y PATRIMONIO NETO" }
}
#let formats-source = sys.inputs.at("formats", default: none)
#let section-markers = (
  A: (("1100", "1199"), ("1300", "1399")),
  P: (("2100", "2199"), ("2200", "2299"), ("3000", "3199")),
)
#let catalog = if formats-source == none { (:) } else {
  if format-table != "10" { panic("Section subtotals require Table 10") }
  let formats = csv(formats-source)
  if formats.len() == 0 { panic("The format catalog is empty") }
  let headers = formats.first()
  let table-column = headers.position(value => value == "table")
  let code-column = headers.position(value => value == "code")
  let name-column = headers.position(value => value == "name")
  if (table-column, code-column, name-column).contains(none) {
    panic("The format catalog requires table, code, and name columns")
  }

  let names = (:)
  for row in formats.slice(1) {
    if row.len() != headers.len() { panic("The format catalog row has the wrong number of columns") }
    if row.at(table-column).trim() == format-table {
      let code = row.at(code-column).trim()
      if code in names { panic("Duplicate Table 10 rubric " + code) }
      names.insert(code, row.at(name-column).trim())
    }
  }
  for marker in section-markers.values().flatten() {
    if names.at(marker, default: "") == "" { panic("Missing Table 10 section marker " + marker) }
  }
  names
}
#let detail-cells(rows) = rows.map(row => (row.at(5), row.at(6), row.at(7), row.at(8), row.at(9))).flatten()
#let total-cells(rows, title) = {
  (table.hline(stroke: 0.5pt), table.cell(colspan: 2, strong(title))) + (7, 8, 9).map(column => {
    let total = rows.fold(decimal("0.00"), (sum, row) => sum + decimal(row.at(column)))
    strong(str(total))
  })
}
#let grouped-cells(kind, rows) = {
  let markers = section-markers.at(kind)
  let groups = markers.map(((heading, subtotal)) => rows.filter(row => {
    let code = row.at(5)
    code.match(regex("^[0-9]{4}$")) != none and heading < code and code < subtotal
  }))
  for ((heading, subtotal), group) in markers.zip(groups) {
    (table.cell(colspan: 5, strong(catalog.at(heading))),)
    detail-cells(group)
    if include-zero == "S" or group.any(row => row.slice(7).any(amount => decimal(amount) != decimal("0"))) {
      total-cells(group, catalog.at(subtotal))
    }
  }

  let remaining = rows.filter(row => {
    not groups.any(group => group.contains(row)) and row.slice(7).any(amount => decimal(amount) != decimal("0"))
  })
  detail-cells(remaining)
}
#let render-section(kind) = {
  let section-rows = entries.filter(row => row.at(4) == kind)
  align(left)[*#label(kind)*]
  if section-rows.len() == 0 {
    align(center)[#if language == "en" { "No rubrics for this section." } else { "No hay rubros para esta sección." }]
  } else {
    set text(size: 7pt)
    table(
      columns: (0.55in, 1.15fr, 0.9fr, 0.9fr, 0.9fr),
      align: (left, left, right, right, right),
      stroke: none,
      inset: (x: 2pt, y: 3pt),
      table.header(repeat: true,
        [*#if language == "en" { "Rubric" } else { "Rubro" }*],
        [*#if language == "en" { "Description" } else { "Descripción" }*],
        [*#if language == "en" { "Historical" } else { "Histórico" }*],
        [*#if language == "en" { "Adjustment" } else { "Ajuste" }*],
        [*#if language == "en" { "Adjusted" } else { "Ajustado" }*],
      ),
      ..if formats-source != none and kind in section-markers {
        grouped-cells(kind, section-rows)
      } else { detail-cells(section-rows) },
      ..if kind != "O" {
        total-cells(section-rows, total-label(kind))
      } else { () },
    )
  }
}
#let title = if language == "en" { "Historical / Adjusted General Balance" } else { "Balance General Histórico / Ajustado" }
#let table-name = if format-table == "10" { "standard" } else { "alternate" }
#set document(title: title)
#set page(paper: "a4", flipped: true, numbering: "1", margin: (x: 1cm, y: 1cm))
#set text(size: 9pt)
#if report-company != "" {
  align(center)[#text(size: 11pt, weight: "bold")[#report-company]]
}
#align(center)[#text(size: 16pt, weight: "bold")[#title · CTBALA04]]
#align(center)[#month · #if language == "en" { "Currency" } else { "Moneda" }: #currency · #if language == "en" { "Format" } else { "Formato" } #format-table (#table-name) · #print-mode]
#v(8pt)
#if entries.len() == 0 {
  align(center)[#if language == "en" { "No balances for the selected month." } else { "No hay saldos para el mes seleccionado." }]
} else if print-mode == "dos-columnas" {
  grid(columns: 2, gutter: 8pt, render-section("A"), render-section("P"))
  if include-order == "S" { v(8pt); render-section("O") }
} else {
  render-section("A")
  if page-break-passive == "S" and entries.any(row => row.at(4) == "P") { pagebreak() }
  render-section("P")
  if include-order == "S" { v(8pt); render-section("O") }
}
#v(8pt)
#let parity-note = if language == "en" {
  "Partial workpaper: historical and ACM adjustment values come from the input CSV. Contable adds the supplied adjustment to the historical value and groups both by rubric. The CTFACT inflation calculation, exact legacy account selection, notes, date/time, and print layout have not been verified."
} else {
  "Trabajo parcial: los valores históricos y de ajuste ACM provienen del CSV de entrada. Contable suma el ajuste proporcionado al valor histórico y agrupa ambos por rubro. No están verificados el cálculo de inflación CTFACT, la selección exacta de cuentas, las notas, la fecha/hora ni el diseño de impresión."
}
#text(size: 7pt)[#parity-note]
