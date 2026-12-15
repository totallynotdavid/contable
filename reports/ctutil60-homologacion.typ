#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=/path/to/CTUTIL60-HOMOLOGACION.csv") }
#let rows = csv(source)
#if rows.len() < 2 { panic("CTUTIL60 homologation CSV needs a header and criteria row") }
#let headings = rows.first()
#let expected = ("record_type", "parity", "source_table", "record_key", "account_field", "source_account", "target_account")
#if headings.len() != expected.len() or headings.zip(expected).any(((actual, expected)) => actual != expected) {
  panic("CSV columns do not match the CTUTIL60 homologation contract")
}
#let data-rows = rows.slice(1)
#let criteria-rows = data-rows.filter(row => row.at(0) == "criteria")
#if criteria-rows.len() != 1 { panic("CTUTIL60 homologation needs one criteria row") }
#let criteria = criteria-rows.first()
#if criteria.len() != headings.len() or criteria.at(1) != "partial" {
  panic("CTUTIL60 criteria row is malformed or missing its partial marker")
}
#let details = data-rows.filter(row => row.at(0) == "detail")
#for row in details {
  if row.len() != headings.len() or row.at(1) != "partial" {
    panic("CTUTIL60 detail is malformed or missing its partial marker")
  }
  if row.slice(2, 7).any(value => value == "") {
    panic("CTUTIL60 detail is missing an account reference")
  }
}
#if data-rows.len() != criteria-rows.len() + details.len() {
  panic("Unexpected CTUTIL60 record type")
}
#set document(title: "Homologación de cuentas · CTUTIL60")
#set page(paper: "a4", flipped: true, margin: (x: 1cm, y: 1cm), numbering: "1")
#set text(size: 8pt)
#align(center)[#text(size: 15pt, weight: "bold")[Homologación de cuentas · CTUTIL60]]
#v(4pt)
#text(size: 8pt)[Paridad parcial. Este informe registra las sustituciones aplicadas a los campos y archivos CSV declarados en el manifiesto. No confirma las reglas completas del proceso original ni actualiza referencias que no fueron incluidas.]
#v(8pt)
#if details.len() == 0 {
  align(center)[No se aplicaron homologaciones.]
} else {
  table(
    columns: (1.2fr, 2.1fr, 1.2fr, 1.2fr, 1.2fr),
    align: (left, left, left, left, left),
    stroke: none,
    inset: (x: 3pt, y: 3pt),
    table.header(repeat: true,
      [*Tabla*], [*Clave*], [*Campo*], [*Cuenta origen*], [*Cuenta destino*],
    ),
    ..details.map(row => (
      row.at(2), row.at(3), row.at(4), row.at(5), row.at(6),
    )).flatten(),
  )
}
