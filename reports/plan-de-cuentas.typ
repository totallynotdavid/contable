#let source = sys.inputs.at("data", default: none)
#if source == none { panic("Provide --input data=/path/to/accounts.csv") }
#let rows = csv(source)
#if rows.len() == 0 { panic("The CSV is empty") }
#let headings = rows.first()
#let find-column(name) = headings.enumerate().filter(((i, value)) => value == name)
#let index(name) = {
  let positions = find-column(name)
  if positions.len() != 1 { panic("Expected one CSV column named " + name) }
  positions.first().first()
}
#let native = headings.contains("code") and headings.contains("name")
#let code = index(if native { "code" } else { "PCUENTA" })
#let description = index(if native { "name" } else { "PDESCRI" })
#let deleted = if native { none } else { index("_deleted") }
#let field(row, native-name, legacy-name) = {
  let positions = find-column(if native { native-name } else { legacy-name })
  if positions.len() > 1 { panic("Duplicate account field " + native-name) }
  if positions.len() == 0 { "" } else { row.at(positions.first().first()) }
}
#let yes-no(value) = if value == "true" or value == "S" {
  "Sí"
} else if value == "false" or value == "N" {
  "No"
} else if value == "" {
  "—"
} else {
  value
}
#let shown(value) = if value == "" { "—" } else { value }
#let setting-fields = (
  ("type", "PVTIPCTA", "Tipo", false),
  ("balance_level", "PVNIVEL", "Nivel saldo", false),
  ("annex_type", "PVANEXO", "Anexo", false),
  ("reference_annex_type", "PVANEXO2", "Anexo ref.", false),
  ("requires_cost_center", "PVCENCOS", "Centro costo", true),
  ("requires_document_reference", "PVDOCREF", "Doc. ref.", true),
  ("requires_due_date", "PVFECVEN", "Vencimiento", true),
  ("requires_area", "PVAREA", "Área", true),
  ("inflation_adjustment", "PVCTAAJU", "Ajuste inflación", true),
  ("reference_currency", "PMONREF", "Moneda ref.", false),
  ("bank_reconciliation", "PVCONBAN", "Conc. bancos", true),
  ("requires_document_reference_2", "PVDOCRE2", "Doc. ref. 2", true),
  ("requires_payment_method", "PVMEDPAG", "Medio pago", true),
  ("registration_mode", "PVREGCTA", "Registro", false),
  ("tax_rate_type", "PTASA", "Tasa", false),
  ("debit_destination", "PCTACAR", "Cuenta cargo", false),
  ("credit_destination", "PCTAABO", "Cuenta abono", false),
)
#let format-fields = (
  ("balance_sheet_format", "PFORBAL", "Balance"),
  ("income_function_format", "PFORGYP", "GYP función"),
  ("income_nature_format", "PFORGNA", "GYP naturaleza"),
  ("cost_format", "PFORRE1", "Costos"),
  ("alternate_income_expenses_format", "PFOR01", "Alterno ingresos/gastos"),
  ("alternate_costs_format", "PFOR02", "Alterno costos"),
  ("alternate_balance_sheet_format", "PFOR03", "Alterno balance"),
  ("alternate_income_function_format", "PFOR04", "Alterno GYP función"),
  ("alternate_income_nature_format", "PFOR05", "Alterno GYP naturaleza"),
)
#let field-text(row, fields) = fields.map(entry => {
  let value = field(row, entry.at(0), entry.at(1))
  let formatted = if entry.len() == 4 and entry.at(3) { yes-no(value) } else { shown(value) }
  entry.at(2) + ": " + formatted
}).join(" · ")
#let details(row) = {
  let settings = field-text(row, setting-fields)
  let formats = field-text(row, format-fields)
  [#text(size: 8pt)[#settings] \
   #text(size: 8pt)[Formatos: #formats]]
}
#let help-fields = (
  ("TIPO", "A: activo; P: pasivo y patrimonio; G: ganancias y pérdidas por función; X: título sin registro; V: gestión varias; O: cuentas de orden."),
  ("NIVEL SALDO", "1: saldo por cuenta; 2: saldo por cuenta y anexo; 3: saldo por cuenta, anexo y documento."),
  ("ANEXO", "Tipo de anexo de la Tabla 07: 0 bancos, C clientes, T trabajadores, H honorarios, P proveedores, V varios."),
  ("ANEXO REF.", "Segundo tipo de anexo de la Tabla 07 para subdividir el análisis de una cuenta."),
  ("CENTRO COSTO", "Solicita centro de costo configurado en la Tabla 05."),
  ("DOC. REFERENCIA", "Solicita tipo, número y fecha de documento. Usa la Tabla 15 para conciliación bancaria y la Tabla 06 para las demás cuentas."),
  ("FECHA VENC.", "Solicita fecha de vencimiento en el movimiento."),
  ("ÁREA", "Permite usar el área en el Estado de Flujos de Efectivo; el manual lo indica para cuentas del elemento 10."),
  ("CTA. AJUSTE", "Marca una cuenta de ajuste por corrección monetaria para incluirla o excluirla de estados financieros."),
  ("CONCIL. BANCOS", "Incluye la cuenta bancaria en el proceso de conciliación automática."),
  ("DOC. REFER. 2", "Referencia adicional usada, entre otros casos, para la cuenta 42XXXX de detracciones por pagar."),
  ("MEDIO DE PAGO", "Solicita el medio de pago que se muestra en el Formato 1.2 Libro Caja y Bancos."),
  ("REGISTRO", "M: comprobantes manuales; A: sólo asientos automáticos."),
  ("MONEDA REFERENCIA", "Moneda de saldo para cuentas de balance, utilizada por la regularización automática de diferencia de cambio."),
  ("TASA", "1: detracción para la cuenta 422XXX; 2: percepción para la cuenta 401XXX."),
  ("CUENTA CARGO / ABONO", "Genera un cargo o abono automático a nivel de comprobante al terminar la consolidación mensual."),
  ("FORMATOS ESTÁNDAR", "Balance: Tabla 10; GYP por función: Tabla 11; costos: Tabla 12; GYP por naturaleza: Tabla 13."),
  ("FORMATOS ALTERNOS", "Ingresos y gastos: Tabla 71; costos: Tabla 72; balance: Tabla 20; GYP por función: Tabla 21; GYP por naturaleza: Tabla 23."),
)
#let start = sys.inputs.at("start", default: "")
#let end = sys.inputs.at("end", default: "")
#if end != "" and start > end { panic("start must not be after end") }
#let help = sys.inputs.at("help", default: "N")
#if help != "S" and help != "N" { panic("help must be S or N") }
#let spacing = sys.inputs.at("spacing", default: "1")
#if spacing != "1" and spacing != "2" { panic("spacing must be 1 or 2") }
#let accounts = rows.slice(1).filter(row => {
  if row.len() != headings.len() { panic("CSV row has the wrong number of columns") }
  let active = if deleted == none { true } else {
    if row.at(deleted) != "true" and row.at(deleted) != "false" {
      panic("Invalid _deleted value")
    }
    row.at(deleted) == "false"
  }
  let number = row.at(code)
  active and (start == "" or number >= start) and (end == "" or number <= end)
}).sorted(key: row => row.at(code))
#let vertical-inset = if spacing == "1" { 2pt } else { 5pt }
#set document(title: "Plan de cuentas")
#set page(paper: "a4", flipped: true, numbering: "1", margin: (x: 1cm, y: 1cm))
#set text(size: 9pt)
#align(center)[#text(size: 15pt, weight: "bold")[Plan de cuentas]]
#align(center)[Cuentas: #if start == "" { "inicio" } else { start }–#if end == "" { "fin" } else { end } · Espaciado: #spacing línea(s)]
#v(6pt)
#if help == "S" {
  block(stroke: 0.5pt + gray, inset: 6pt)[
    #text(weight: "bold")[Ayuda del plan de cuentas · nombres de los campos]
    #v(3pt)
    #table(
      columns: (1.35in, 1fr),
      align: (left, left),
      stroke: none,
      inset: (x: 3pt, y: 2pt),
      ..help-fields.map(((name, definition)) => (strong(name), definition)).flatten(),
    )
  ]
  v(8pt)
}
#if accounts.len() == 0 {
  align(center)[No hay cuentas en el rango seleccionado.]
} else {
  table(
    columns: (0.75in, 2.2in, 1fr),
    align: (left, left, left),
    stroke: none,
    inset: (x: 4pt, y: vertical-inset),
    table.header(repeat: true, [*Cuenta*], [*Descripción*], [*Configuración y formatos*]),
    ..accounts.map(row => (row.at(code), row.at(description), details(row))).flatten(),
  )
}
#v(6pt)
#block(fill: rgb("#fff1c2"), inset: 6pt)[
  *Paridad parcial.* La selección y la presentación de este reporte todavía no se han comparado con CONCAR.
]
