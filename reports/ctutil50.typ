#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/ctutil50.csv") }
#let rows = csv(source)
#if rows.len() < 2 { panic("CTUTIL50 CSV needs a header and criteria row") }
#let headings = rows.first()
#let expected = (
  "record_type", "parity", "parameter_group", "record_key", "parameter_field",
  "source_account", "source_name",
)
#if headings.len() != expected.len() or headings.zip(expected).any(((actual, expected)) => actual != expected) {
  panic("CSV columns do not match the CTUTIL50 contract")
}
#let data-rows = rows.slice(1)
#let criteria-rows = data-rows.filter(row => row.at(0) == "criteria")
#if criteria-rows.len() != 1 { panic("CTUTIL50 needs one criteria row") }
#let criteria = criteria-rows.first()
#if criteria.len() != headings.len() or criteria.at(1) != "partial" {
  panic("CTUTIL50 criteria row is malformed or missing its partial marker")
}
#let group-labels = (
  "purchases_53": "Compras · Tabla General 53",
  "sales_56": "Ventas · Tabla General 56",
  "honorarios_54": "Honorarios · Tabla General 54",
  "fasb52_58": "Ajuste de cambio FASB52 · Tabla General 58",
  "exchange_regularization_55": "Regularización de diferencia de cambio · Tabla General 55",
  "bank_accounts": "Tabla de bancos",
  "transfers": "Tabla de transferencias",
  "retentions_57": "Retenciones · Tabla General 57",
  "cash_purchases_59": "Compras al contado · Tabla General 59",
  "automatic_cheques_60": "Cheques automáticos · Tabla General 60",
  "bank_movements": "Tabla de movimientos de bancos",
  "perceptions": "Percepciones",
  "non_domiciled_purchases_n3": "Compras de no domiciliados · Tabla General N3",
)
#let details = data-rows.filter(row => row.at(0) == "detail")
#for row in details {
  if row.len() != headings.len() or row.at(1) != "partial" {
    panic("CTUTIL50 detail is malformed or missing its partial marker")
  }
  if row.at(2) not in group-labels { panic("Unknown CTUTIL50 parameter group " + row.at(2)) }
  if row.slice(2, 7).any(value => value == "") {
    panic("CTUTIL50 detail is missing a parameter reference")
  }
}
#if data-rows.len() != criteria-rows.len() + details.len() {
  panic("Unexpected CTUTIL50 record type")
}
#set document(title: "Revisión de equivalencias de parámetros · CTUTIL50")
#set page(paper: "a4", flipped: true, margin: (x: 1cm, y: 1cm), numbering: "1")
#set text(size: 9pt)
#align(center)[#text(size: 15pt, weight: "bold")[Revisión de equivalencias de parámetros · CTUTIL50]]
#v(4pt)
#text(size: 8pt)[Revisión parcial. El manual §2.3 indica que el reporte debe quedar sin hallazgos cuando las equivalencias estén completas. Esta salida revisa referencias CSV normalizadas; no reproduce la lectura de las trece tablas DBF ni su actualización automática.]
#v(8pt)
#if details.len() == 0 {
  align(center)[No faltan equivalencias entre las referencias normalizadas suministradas.]
} else {
  table(
    columns: (2.1fr, 1.5fr, 1.5fr, 1.2fr, 2fr),
    align: (left, left, left, left, left),
    stroke: none,
    inset: (x: 3pt, y: 3pt),
    table.header(repeat: true,
      [*Grupo de parámetros*], [*Clave*], [*Campo*], [*Cuenta origen*], [*Descripción*],
    ),
    ..details.map(row => (
      group-labels.at(row.at(2)), row.at(3), row.at(4), row.at(5), row.at(6),
    )).flatten(),
  )
}
