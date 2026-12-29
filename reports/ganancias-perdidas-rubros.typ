#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/workpaper.csv") }
#let month = sys.inputs.at("month", default: none)
#if month == none or month.match(regex("^[0-9]{4}-(0[1-9]|1[0-2])$")) == none {
  panic("Month must use YYYY-MM")
}
#let currency = sys.inputs.at("currency", default: none)
#if currency != "MN" and currency != "US" { panic("Currency must be MN or US") }
#let format-table = sys.inputs.at("table", default: none)
#if format-table != "11" and format-table != "13" and format-table != "21" and format-table != "23" {
  panic("Table must be 11, 13, 21, or 23")
}
#let report = sys.inputs.at("report", default: "rubros")
#if report != "rubros" and report != "ctgyp01" and report != "libro-3.20" {
  panic("Report must be rubros, ctgyp01, or libro-3.20")
}
#if report == "ctgyp01" and format-table != "11" {
  panic("CTGYP01 rubric presentation is only defined for Function/Table 11")
}
#if report == "libro-3.20" and format-table != "11" {
  panic("Form 3.20 is only defined for Function/Table 11")
}
#let formats-source = sys.inputs.at("formats", default: none)
#let catalog = if formats-source == none { (:) } else {
  if report != "ctgyp01" { panic("The format catalog requires report=ctgyp01") }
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
      if not code.ends-with("F") {
        if code in names { panic("Duplicate Table 11 rubric " + code) }
        let name = row.at(name-column)
        // The recovered Table 11 places a print marker in position 40.
        let label = if name.codepoints().len() == 40 and name.ends-with("-") {
          name.trim("-", at: end).trim()
        } else { name.trim() }
        if label == "" { panic("Missing label for Table 11 rubric " + code) }
        names.insert(code, label)
      }
    }
  }
  if names.len() == 0 { panic("The format catalog has no Table 11 rubrics") }
  names
}
#let columns = sys.inputs.at("columns", default: none)
#if columns != "mes" and columns != "acumulado" and columns != "ambos" {
  panic("Columns must be mes, acumulado, or ambos")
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
#let report-company = if use-extended-company == "S" {
  company-extended
} else {
  company
}
#let rows = csv(source)
#if rows.len() == 0 { panic("The CSV is empty") }
#let headings = rows.first()
#let expected-headings = (
  "scope", "month", "currency", "statement", "format_table", "format_code", "format_name", "amount", "parity",
)
#if headings != expected-headings { panic("CSV columns do not match the report contract") }
#let scopes = if columns == "ambos" { ("mes", "acumulado") } else { (columns,) }
#let statement = if format-table == "11" or format-table == "21" { "funcion" } else { "naturaleza" }
#let code-pattern = regex("^[A-Za-z0-9]+$")
#let amount-pattern = regex("^-?[0-9]+[.][0-9]{2}$")
#let entries = rows.slice(1).map(row => {
  if row.len() != headings.len() { panic("CSV row has the wrong number of columns") }
  if not scopes.contains(row.at(0)) { panic("CSV contains an unselected scope") }
  if row.at(1) != month or row.at(2) != currency { panic("CSV contains a different month or currency") }
  if row.at(3) != statement or row.at(4) != format-table { panic("CSV contains a different P&L format") }
  if row.at(5).match(code-pattern) == none { panic("Invalid rubric code") }
  if row.at(7).match(amount-pattern) == none { panic("Invalid rubric amount") }
  if row.at(8) != "partial" { panic("P&L rubric output must be marked partial") }
  row
})
#let language = sys.inputs.at("language", default: "es")
#if language != "es" and language != "en" { panic("Language must be es or en") }
#let title = if report == "libro-3.20" {
  if language == "en" {
    "Inventory and Balance Book · Profit and Loss by Function · Form 3.20"
  } else {
    "Libro de Inventarios y Balances · Estado de Ganancias y Pérdidas por Función · Formato 3.20"
  }
} else if report == "ctgyp01" {
  if language == "en" { "Profit and Loss Statement" } else { "Estado de Ganancias y Pérdidas" }
} else if language == "en" { "Profit and Loss by Rubric" } else { "Ganancias y Pérdidas por Rubro" }
#let statement-label = if statement == "funcion" {
  if language == "en" { "Function" } else { "Función" }
} else {
  if language == "en" { "Nature" } else { "Naturaleza" }
}
#let table-label = if format-table == "11" or format-table == "13" {
  if language == "en" { "standard" } else { "estándar" }
} else {
  if language == "en" { "alternate" } else { "alternativa" }
}
#let label(scope) = if scope == "mes" {
  if language == "en" { "Selected month" } else { "Mes seleccionado" }
} else {
  if language == "en" { "Accumulated through selected month" } else { "Acumulado hasta el mes seleccionado" }
}
#let no-rows = if language == "en" { "No rubric rows." } else { "No hay rubros." }
#let display-amount(amount) = {
  if report != "ctgyp01" { return amount }

  let has-credit-balance = amount.starts-with("-")
  let magnitude = if has-credit-balance { amount.slice(1) } else { amount }
  let (whole, fraction) = magnitude.split(".")
  let first = calc.rem(whole.len() - 1, 3) + 1
  let groups = (whole.slice(0, first),) + range(first, whole.len(), step: 3).map(
    start => whole.slice(start, start + 3),
  )
  let formatted = groups.join(",") + "." + fraction
  if has-credit-balance or magnitude == "0.00" { formatted } else { "(" + formatted + ")" }
}
#let rubric-cells(rows) = {
  if formats-source == none {
    return rows.map(row => (row.at(5), row.at(6), display-amount(row.at(7)))).flatten()
  }

  let amounts = (:)
  for row in rows {
    let code = row.at(5)
    if code not in catalog { panic("Missing Table 11 rubric " + code) }
    if code in amounts { panic("Duplicate workpaper rubric " + code) }
    amounts.insert(code, row.at(7))
  }
  for code in catalog.keys().sorted() {
    if code.ends-with("00") {
      (table.cell(colspan: 3, strong(catalog.at(code))),)
    } else if code in amounts {
      (code, catalog.at(code), display-amount(amounts.at(code)))
    }
  }
}
#let render-section(scope) = {
  let section-rows = entries.filter(row => row.at(0) == scope)
  v(8pt)
  align(left)[*#label(scope)*]
  if section-rows.len() == 0 {
    align(center)[#no-rows]
  } else {
    table(
      columns: (0.85in, 2fr, 1fr),
      align: (left, left, right),
      stroke: none,
      inset: (x: 2pt, y: 3pt),
      table.header(repeat: true,
        [*#if language == "en" { "Rubric" } else { "Rubro" }*],
        [*#if language == "en" { "Description" } else { "Descripción" }*],
        [*#if language == "en" { "Amount" } else { "Importe" }*],
      ),
      ..rubric-cells(section-rows),
    )
  }
}
#set document(title: title)
#set page(paper: "a4", numbering: "1", margin: (x: 1.5cm, y: 1.5cm))
#set text(size: 9pt)
#if report-company != "" {
  align(center)[#text(size: 11pt, weight: "bold")[#report-company]]
}
#align(center)[#text(size: 16pt, weight: "bold")[#title]]
#align(center)[#month · #statement-label · #if language == "en" { "Table" } else { "Tabla" } #format-table (#table-label) · #if language == "en" { "Currency" } else { "Moneda" } #currency]
#v(6pt)
#let parity-note = if report == "libro-3.20" {
  if language == "en" {
    "Partial parity: the manual identifies this as official Form 3.20 for Function/Table 11; account selection, calculations, official headings, and print layout have not been compared with CONCAR output."
  } else {
    "Paridad parcial: el manual identifica este reporte como formato oficial 3.20 para Función/Tabla 11; selección de cuentas, cálculos, encabezado y diseño oficial aún no se han comparado con una salida CONCAR."
  }
} else if report == "ctgyp01" {
  if language == "en" {
    "Partial parity: Table 11 amount display was compared with the May 2013 manual example. Original account assignments, journal entries, and page layout remain unverified."
  } else {
    "Paridad parcial: la presentación de importes de la Tabla 11 se comparó con el ejemplo de mayo de 2013 del manual. Quedan por verificar las cuentas, los asientos originales y el diseño de página."
  }
} else if language == "en" {
  "Partial workpaper: it applies same-prefix xx99 subtotals and F rubric formulas to net debit-minus-credit amounts. Subtotal grouping, sign rules, account selection, and exact legacy report parity remain unverified."
} else {
  "Trabajo parcial: aplica subtotales xx99 por prefijo y fórmulas de rubro F a importes netos de debe menos haber. La agrupación de subtotales, los signos, la selección de cuentas y la paridad exacta del reporte heredado siguen sin verificar."
}
#text(size: 7pt, fill: gray)[#parity-note]
#for scope in scopes { render-section(scope) }
