#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/workpaper.csv") }
#let month = sys.inputs.at("month", default: none)
#let month-pattern = regex("^[0-9]{4}-(0[1-9]|1[0-2])$")
#if month == none or month.match(month-pattern) == none { panic("Month must use YYYY-MM") }
#let currency = sys.inputs.at("currency", default: none)
#if currency != "MN" and currency != "US" { panic("Currency must be MN or US") }
#let format-table = sys.inputs.at("table", default: none)
#if format-table != "11" and format-table != "13" and format-table != "21" and format-table != "23" {
  panic("Table must be 11, 13, 21, or 23")
}
#let statement = if format-table == "11" or format-table == "21" { "funcion" } else { "naturaleza" }
#let columns = sys.inputs.at("columns", default: none)
#if columns != "mes" and columns != "acumulado" and columns != "ambos" {
  panic("Columns must be mes, acumulado, or ambos")
}
#let include-zero = sys.inputs.at("include-zero", default: none)
#if include-zero != "S" and include-zero != "N" { panic("include-zero must be S or N") }
#let language = sys.inputs.at("language", default: none)
#if language != "es" and language != "en" { panic("Language must be es or en") }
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
  "scope", "parity", "month", "currency", "statement", "format_table", "format_code", "format_name",
  "historical_debit", "historical_credit", "adjustment_debit", "adjustment_credit", "adjusted_debit", "adjusted_credit",
)
#if headings != expected-headings { panic("CSV columns do not match the report contract") }
#let scopes = if columns == "ambos" { ("mes", "acumulado") } else { (columns,) }
#let amount-pattern = regex("^-?[0-9]+[.][0-9]{2}$")
#let entries = rows.slice(1).map(row => {
  if row.len() != headings.len() { panic("CSV row has the wrong number of columns") }
  if not scopes.contains(row.at(0)) { panic("CSV contains an unselected scope") }
  if row.at(1) != "partial" { panic("Historical / adjusted parity must be partial") }
  if row.at(2) != month or row.at(3) != currency { panic("CSV contains a different month or currency") }
  if row.at(4) != statement or row.at(5) != format-table { panic("CSV contains a different P&L format") }
  if row.at(6) == "" or row.at(7) == "" { panic("Format code and name are required") }
  for amount in row.slice(8) {
    if amount.match(amount-pattern) == none { panic("Invalid rubric amount " + amount) }
  }
  row
})
#let title = if language == "en" { "Historical / Adjusted Profit and Loss" } else { "Ganancias y Pérdidas Histórico / Ajustado" }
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
#let no-rows = if language == "en" { "No rubric values for this scope." } else { "No hay valores de rubro para este alcance." }
#let render-section(scope) = {
  let section-rows = entries.filter(row => row.at(0) == scope)
  v(8pt)
  align(left)[*#label(scope)*]
  if section-rows.len() == 0 {
    align(center)[#no-rows]
  } else {
    set text(size: 7pt)
    table(
      columns: (0.65in, 1.2fr, 0.78in, 0.78in, 0.78in, 0.78in, 0.78in, 0.78in),
      align: (left, left, right, right, right, right, right, right),
      stroke: none,
      inset: (x: 2pt, y: 3pt),
      table.header(repeat: true,
        [*#if language == "en" { "Rubric" } else { "Rubro" }*],
        [*#if language == "en" { "Description" } else { "Descripción" }*],
        [*#if language == "en" { "Historical debit" } else { "Histórico debe" }*],
        [*#if language == "en" { "Historical credit" } else { "Histórico haber" }*],
        [*#if language == "en" { "Adjustment debit" } else { "Ajuste debe" }*],
        [*#if language == "en" { "Adjustment credit" } else { "Ajuste haber" }*],
        [*#if language == "en" { "Adjusted debit" } else { "Ajustado debe" }*],
        [*#if language == "en" { "Adjusted credit" } else { "Ajustado haber" }*],
      ),
      ..section-rows.map(row => (
        row.at(6), row.at(7), row.at(8), row.at(9), row.at(10), row.at(11), row.at(12), row.at(13),
      )).flatten(),
    )
  }
}
#set document(title: title)
#set page(paper: "a4", flipped: true, numbering: "1", margin: (x: 1cm, y: 1cm))
#set text(size: 9pt)
#if report-company != "" {
  align(center)[#text(size: 11pt, weight: "bold")[#report-company]]
}
#align(center)[#text(size: 16pt, weight: "bold")[#title]]
#align(center)[#month · #statement-label · #if language == "en" { "Table" } else { "Tabla" } #format-table (#table-label) · #if language == "en" { "Currency" } else { "Moneda" } #currency]
#for scope in scopes { render-section(scope) }
#v(8pt)
#let parity-note = if language == "en" {
  "Partial workpaper: historical activity comes from finalized journal rows, and adjustment amounts come from the supplied CSV. Debit and credit remain separate because the manual does not establish the net rubric formula. CTFACT adjustment calculations, exact account selection, and legacy print layout have not been verified."
} else {
  "Trabajo parcial: la actividad histórica proviene de asientos finalizados y los importes de ajuste del CSV proporcionado. Debe y haber se mantienen separados porque el manual no establece la fórmula neta por rubro. No están verificados el cálculo de ajustes CTFACT, la selección exacta de cuentas ni el diseño de impresión heredado."
}
#text(size: 7pt)[#parity-note]
