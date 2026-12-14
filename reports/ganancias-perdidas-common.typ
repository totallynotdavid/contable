#let render(default_mode) = [
#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/workpaper.csv") }
#let month = sys.inputs.at("month", default: none)
#if month == none or month.match(regex("^[0-9]{4}-(0[1-9]|1[0-2])$")) == none {
  panic("Invalid month; expected YYYY-MM")
}
#let currency = sys.inputs.at("currency", default: none)
#if currency != "MN" and currency != "US" { panic("Currency must be MN or US") }
#let format-table = sys.inputs.at("table", default: none)
#if format-table != "11" and format-table != "13" and format-table != "21" and format-table != "23" {
  panic("Table must be 11, 13, 21, or 23")
}
#let columns-mode = sys.inputs.at("columns", default: none)
#if columns-mode != "mes" and columns-mode != "acumulado" and columns-mode != "ambos" {
  panic("columns must be mes, acumulado, or ambos")
}
#let report-mode = sys.inputs.at("report", default: default_mode)
#if report-mode != "mes-acumulado" and report-mode != "analisis" and report-mode != "libro-3.20" {
  panic("report must be mes-acumulado, analisis, or libro-3.20")
}
#if report-mode == "libro-3.20" and format-table != "11" {
  panic("Form 3.20 is only defined for Function/Table 11")
}
#if report-mode == "analisis" and columns-mode != "mes" {
  panic("analysis reports only support month columns")
}
#let include-acm = sys.inputs.at("include-acm", default: none)
#if report-mode == "analisis" and include-acm != "S" and include-acm != "N" {
  panic("analysis reports require include-acm=S or N")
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
#let report-company = if use-extended-company == "S" {
  company-extended
} else {
  company
}
#let rows = csv(source)
#if rows.len() == 0 { panic("The CSV is empty") }
#let headings = rows.first()
#let base-headings = ("format_table", "format_code", "format_name", "account", "account_name", "type", "currency")
#let expected-headings = if columns-mode == "mes" {
  base-headings + ("month_debit", "month_credit")
} else if columns-mode == "acumulado" {
  base-headings + ("accumulated_debit", "accumulated_credit")
} else {
  base-headings + ("month_debit", "month_credit", "accumulated_debit", "accumulated_credit")
}
#if headings.len() != expected-headings.len() or headings.zip(expected-headings).any(((actual, expected)) => actual != expected) {
  panic("CSV columns do not match the selected report columns")
}
#let account-pattern = regex("^[0-9]{1,8}$")
#let amount-pattern = regex("^[0-9]+[.][0-9]{2}$")
#let entries = rows.slice(1).map(row => {
  if row.len() != headings.len() { panic("CSV row has the wrong number of columns") }
  if row.at(0) != format-table { panic("CSV contains a different format table") }
  if row.at(1) == "" or row.at(2) == "" { panic("Format code and name are required") }
  if row.at(3).match(account-pattern) == none { panic("Invalid account code") }
  if row.at(4) == "" { panic("Account name is required") }
  if row.at(6) != currency { panic("CSV contains a different currency than selected") }
  for amount in row.slice(7) {
    if amount.match(amount-pattern) == none { panic("Invalid profit and loss amount " + amount) }
  }
  row
})
#let kind = if format-table == "11" or format-table == "21" { "function" } else { "nature" }
#let format-name = if format-table == "21" or format-table == "23" { "alternate" } else { "standard" }
#let title = if report-mode == "libro-3.20" {
  if language == "es" {
    "Libro de Inventarios y Balances · Estado de Ganancias y Pérdidas por Función · Formato 3.20"
  } else {
    "Inventory and Balance Book · Profit and Loss by Function · Form 3.20"
  }
} else if report-mode == "analisis" {
  if language == "es" { "Análisis de Ganancias y Pérdidas" } else { "Profit and Loss Analysis" }
} else if language == "es" { "Estado de Ganancias y Pérdidas" } else { "Profit and Loss Statement" }
#let period-label = if language == "es" { "Período" } else { "Period" }
#let currency-label = if language == "es" { "Moneda" } else { "Currency" }
#let table-label = if language == "es" { "Tabla" } else { "Table" }
#let kind-label = if language == "es" { if kind == "function" { "Función" } else { "Naturaleza" } } else { kind }
#let format-label = if language == "es" { if format-name == "standard" { "estándar" } else { "alternativo" } } else { format-name }
#let month-label = if language == "es" { "Mes debe" } else { "Month debit" }
#let month-credit-label = if language == "es" { "Mes haber" } else { "Month credit" }
#let accumulated-label = if language == "es" { "Acumulado debe" } else { "YTD debit" }
#let accumulated-credit-label = if language == "es" { "Acumulado haber" } else { "YTD credit" }
#let parity-note = if report-mode == "libro-3.20" {
  if language == "es" {
    "Paridad parcial: el manual identifica este reporte como formato oficial 3.20 para Función/Tabla 11; selección de cuentas, cálculos, encabezado y diseño oficial aún no se han comparado con una salida CONCAR."
  } else {
    "Partial parity: the manual identifies this report as official Form 3.20 for Function/Table 11; account selection, calculations, header, and official layout have not been compared with CONCAR output."
  }
} else if language == "es" {
  "Paridad parcial: no están verificados la selección exacta de cuentas, los subtotales ni el diseño de impresión heredados."
} else {
  "Partial parity: the exact legacy account selection, subtotals, and print layout are unverified."
}
#let rubric-label = if language == "es" { "Rubro" } else { "Rubric" }
#let rubric-name-label = if language == "es" { "Descripción rubro" } else { "Rubric name" }
#let account-label = if language == "es" { "Cuenta" } else { "Account" }
#let account-name-label = if language == "es" { "Descripción cuenta" } else { "Account name" }
#let acm-label = if language == "es" { "Cuentas ACM" } else { "ACM accounts" }
#let acm-value = if include-acm == "S" {
  if language == "es" { "incluidas" } else { "included" }
} else if include-acm == "N" {
  if language == "es" { "excluidas" } else { "excluded" }
} else { "" }
#let table-columns = if columns-mode == "ambos" {
  (0.58in, 1.15fr, 0.62in, 1.45fr, 0.72in, 0.72in, 0.78in, 0.78in)
} else {
  (0.7in, 1.35fr, 0.75in, 1.7fr, 0.9in, 0.9in)
}
#let table-align = if columns-mode == "ambos" {
  (left, left, left, left, right, right, right, right)
} else {
  (left, left, left, left, right, right)
}
#let entry-cells = entries.map(row => {
  if columns-mode == "mes" {
    (row.at(1), row.at(2), row.at(3), row.at(4), row.at(7), row.at(8))
  } else if columns-mode == "acumulado" {
    (row.at(1), row.at(2), row.at(3), row.at(4), row.at(7), row.at(8))
  } else {
    (row.at(1), row.at(2), row.at(3), row.at(4), row.at(7), row.at(8), row.at(9), row.at(10))
  }
})
#set document(title: title)
#set page(paper: "a4", flipped: true, numbering: "1", margin: (x: 0.65cm, y: 1cm))
#set text(size: 8pt)
#if report-company != "" {
  align(center)[#text(size: 11pt, weight: "bold")[#report-company]]
}
#align(center)[#text(size: 15pt, weight: "bold")[#title]]
#align(center)[#period-label: #month · #currency-label: #currency · #kind-label · #table-label #format-table (#format-label) #if report-mode == "analisis" { [· #acm-label: #acm-value] }]
#v(8pt)
#text(size: 7pt, fill: gray)[#parity-note]
#v(6pt)
#if entries.len() == 0 {
  align(center)[#if language == "es" { "No hay cuentas registrales asignadas al formato seleccionado." } else { "No register accounts are assigned to the selected format." }]
} else {
  table(
    columns: table-columns,
    align: table-align,
    stroke: none,
    inset: (x: 2pt, y: 3pt),
    table.header(
      repeat: true,
      [*#rubric-label*], [*#rubric-name-label*], [*#account-label*], [*#account-name-label*],
      ..if columns-mode == "mes" { ([*#month-label*], [*#month-credit-label*]) }
        else if columns-mode == "acumulado" { ([*#accumulated-label*], [*#accumulated-credit-label*]) }
        else { ([*#month-label*], [*#month-credit-label*], [*#accumulated-label*], [*#accumulated-credit-label*]) },
    ),
    ..entry-cells.map(row => row).flatten(),
  )
}
]
