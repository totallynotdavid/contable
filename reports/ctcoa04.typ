#let source = sys.inputs.at("data", default: none)
#if source == none or source == "" { panic("Provide --input data=...") }
#let rows = csv(source)
#if rows.len() < 2 { panic("The CSV must contain report criteria") }
#let headings = rows.first()
#let index(name) = {
  let positions = headings.enumerate().filter(((i, item)) => item == name)
  if positions.len() != 1 { panic("Expected one CSV column named " + name) }
  positions.first().first()
}
#let record-type = index("record_type")
#let parity-index = index("parity")
#let source-index(name) = index(name)
#let records = rows.slice(1).map(row => {
  if row.len() != headings.len() { panic("CSV row has the wrong number of columns") }
  row
})
#let criteria = records.filter(row => row.at(record-type) == "criteria")
#if criteria.len() != 1 { panic("Expected one criteria row") }
#let criteria = criteria.first()
#if criteria.at(parity-index) != "partial" { panic("Expected a partial report") }
#let invoices = records.filter(row => row.at(record-type) == "invoice")
#for row in invoices {
  if row.at(parity-index) != "partial" { panic("Invoice row is not marked partial") }
}
#let column(name) = source-index(name)

#set document(title: "Consulta de archivo X58CPCOA · parcial")
#set page(paper: "a4", flipped: true, margin: (x: 0.45cm, y: 0.55cm))
#set text(size: 5.5pt)
#align(center)[#text(size: 12pt, weight: "bold")[Consulta de archivo X58CPCOA · Facturas]]
#align(center)[#text(size: 8pt)[Vista parcial · Manual CONCAR CB §11.7.4]]
#align(center)[#text(size: 7pt)[El manual marca las opciones de §11.7 como en desuso.]]
#v(5pt)
#if invoices.len() == 0 {
  align(center)[No hay facturas activas en el archivo.]
} else {
  table(
    columns: (0.45in, 0.72in, 0.42in, 0.55in, 0.28in, 0.38in, 0.78in, 0.65in, 0.62in, 0.35in, 0.3in, 0.4in, 0.4in, 0.42in, 0.42in, 0.3in),
    align: (right, left, center, center, center, center, left, right, right, center, center, center, center, center, center, center),
    stroke: none,
    inset: (x: 2pt, y: 2pt),
    table.header(repeat: true,
      [*Reg.*], [*Identif.*], [*Periodo*], [*Fecha*], [*DC*], [*TP*], [*Serie*], [*Número*],
      [*Base*], [*IGV*], [*Código*], [*Mon.*], [*Orden*], [*Subdiario*], [*Comprobante*], [*Estado*],
    ),
    ..invoices.map(row => (
      row.at(column("X58NROREG")),
      row.at(column("X58IDENT")),
      row.at(column("X58PERIODO")),
      row.at(column("X58FECHA")),
      row.at(column("X58TIPO")),
      row.at(column("X58TIPDOC")),
      row.at(column("X58SERIE")),
      row.at(column("X58NUMERO")),
      row.at(column("X58BASE")),
      row.at(column("X58IGV")),
      row.at(column("X58CODIGO")),
      row.at(column("X58FLAGMON")),
      row.at(column("X58NORDEN")),
      row.at(column("X58SUBDIA")),
      row.at(column("X58COMPRO")),
      row.at(column("X58ESTADO")),
    )).flatten(),
  )
  v(5pt)
  text(size: 6pt)[El CSV conserva los 16 campos del archivo. Este reporte no agrupa registros ni reproduce los totales y el formato ASC de CONCAR; esa paridad sigue sin verificar.]
}
