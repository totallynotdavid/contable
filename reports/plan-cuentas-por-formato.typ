#let source = sys.inputs.at("data", default: none)
#if source == none { panic("Provide --input data=/path/to/accounts-by-format.csv") }
#let rows = csv(source)
#if rows.len() == 0 { panic("The CSV is empty") }
#let headings = rows.first()
#let index(name) = {
  let positions = headings.enumerate().filter(((i, value)) => value == name)
  if positions.len() != 1 { panic("Expected one CSV column named " + name) }
  positions.first().first()
}
#let code = index("code")
#let name = index("name")
#let kind = index("type")
#let format_code = index("format_code")
#let format_name = index("format_name")
#let table_code = sys.inputs.at("table", default: "")
#let detail = sys.inputs.at("detail", default: "resumidos")
#if not (detail == "resumidos" or detail == "completos") {
  panic("detail must be resumidos or completos")
}
#let accounts = rows.slice(1).map(row => {
  if row.len() != headings.len() { panic("CSV row has the wrong number of columns") }
  row
})
#set document(title: "Plan de cuentas por formato")
#set page(numbering: "1", margin: 0.55in)
#set text(size: 9pt)
#align(center)[
  #text(size: 15pt, weight: "bold")[Plan de cuentas por formato]
  #linebreak()
  #text(size: 10pt)[Tabla #table_code · #detail]
]
#v(8pt)
#if accounts.len() == 0 {
  text("No hay cuentas asignadas a este formato.")
} else if detail == "resumidos" {
  let annex = index("annex_type")
  let center_index = index("requires_cost_center")
  table(
    columns: (0.85in, 1fr, 0.45in, 0.6in, 0.8in, 0.7in),
    align: (left, left, center, left, center, center),
    stroke: none,
    inset: (x: 4pt, y: 3pt),
    table.header(repeat: true, [*Cuenta*], [*Descripción*], [*Tipo*], [*Formato*], [*Anexo*], [*Centro*]),
    ..accounts.map(row => (
      row.at(code),
      row.at(name),
      row.at(kind),
      row.at(format_code) + (if row.at(format_name) == "" { "" } else { " · " + row.at(format_name) }),
      row.at(annex),
      row.at(center_index),
    )).flatten(),
  )
} else {
  let fields = (
    ("Formato", "format_code"),
    ("Nombre de formato", "format_name"),
    ("Tipo de cuenta", "type"),
    ("Nivel de saldo", "balance_level"),
    ("Anexo", "annex_type"),
    ("Anexo de referencia", "reference_annex_type"),
    ("Centro de costo", "requires_cost_center"),
    ("Documento de referencia", "requires_document_reference"),
    ("Fecha de vencimiento", "requires_due_date"),
    ("Área", "requires_area"),
    ("Moneda de referencia", "reference_currency"),
    ("Documento de referencia 2", "requires_document_reference_2"),
    ("Conciliación bancaria", "bank_reconciliation"),
    ("Ajuste por inflación", "inflation_adjustment"),
    ("Medio de pago", "requires_payment_method"),
    ("Tipo de tasa", "tax_rate_type"),
    ("Registro", "registration_mode"),
    ("Cuenta cargo", "debit_destination"),
    ("Cuenta abono", "credit_destination"),
  )
  for row in accounts {
    block(breakable: false)[
      #text(size: 11pt, weight: "bold")[#row.at(code) #h(7pt) #row.at(name)]
      #v(4pt)
      #table(
        columns: (1.35in, 1fr, 1.35in, 1fr),
        align: (left, left, left, left),
        stroke: none,
        inset: (x: 4pt, y: 2pt),
        ..fields.map(pair => (
          text(weight: "bold")[#pair.at(0)],
          row.at(index(pair.at(1))),
        )).flatten(),
      )
    ]
    v(5pt)
    line(length: 100%, stroke: 0.5pt + gray)
    v(5pt)
  }
}
#v(6pt)
#block(fill: rgb("#fff1c2"), inset: 6pt)[
  *Paridad parcial.* La selección de formato, la agrupación y la presentación todavía no se han comparado con CONCAR.
]
