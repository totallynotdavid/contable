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
#let month-index = index("month")
#let form-order-index = index("form_order")
#let constancia-index = index("constancia")
#let subdia-index = index("subdia")
#let compro-index = index("compro")
#let serdoc-index = index("serdoc")
#let numdoc-index = index("numdoc")
#let fecdoc-index = index("fecdoc")
#let ruc-index = index("ruc")
#let nombre-index = index("nombre")
#let usafec-index = index("usafec_raw")
#let tipcam-index = index("tipcam_raw")
#let dimport-index = index("dimport_raw")
#let mnigv-index = index("mnigv_raw")
#let rubro-index = index("rubro")
#let cuenta-index = index("cuenta")
#let cencos-index = index("cencos")
#let dxglosa-index = index("dxglosa")
#let tipdoc-index = index("tipdoc")
#let records = rows.slice(1).map(row => {
  if row.len() != headings.len() { panic("CSV row has the wrong number of columns") }
  row
})
#let criteria = records.filter(row => row.at(record-type) == "criteria")
#if criteria.len() != 1 { panic("Expected one criteria row") }
#let criteria = criteria.first()
#if criteria.at(parity-index) != "partial" { panic("Expected partial report criteria") }
#let month = criteria.at(month-index)
#if month.match(regex("^[0-9]{4}-(0[1-9]|1[0-2])$")) == none { panic("Invalid month") }
#let form-order = criteria.at(form-order-index)
#let constancia = criteria.at(constancia-index)
#let purchases = records.filter(row => row.at(record-type) == "purchase")
#for row in purchases {
  if row.at(parity-index) != "partial" or row.at(month-index) != month {
    panic("Purchase row does not match report criteria")
  }
}

#set document(title: "Reporte de Compras PRA · CTREGC36 · vista parcial")
#set page(paper: "a4", flipped: true, numbering: "1", margin: (x: 0.55cm, y: 0.55cm))
#set text(size: 5pt)
#align(center)[#text(size: 12pt, weight: "bold")[Reporte de Compras PRA · CTREGC36]]
#align(center)[Mes de registro: #month · Orden de formulario: #form-order · Constancia: #constancia]
#align(center)[*Vista parcial. El manual indica que Reportes Varios no es para uso en el Perú.*]
#v(5pt)
#if purchases.len() == 0 {
  align(center)[No hay filas para el mes seleccionado.]
} else {
  table(
    columns: (0.36in, 0.42in, 0.32in, 0.55in, 0.52in, 0.52in, 0.8fr, 0.75fr, 0.55in, 0.42in, 0.55in, 0.55in, 0.5in, 0.5in, 0.9fr, 0.32in),
    align: (center, center, center, left, center, left, left, left, right, right, right, right, left, left, left, center),
    stroke: none,
    inset: (x: 2pt, y: 2pt),
    table.header(repeat: true,
      [*Sub.*], [*Comp.*], [*Ser.*], [*Número*], [*Fecha*], [*RUC*], [*Proveedor*], [*Glosa*],
      [*USAFEC raw*], [*TIPCAM raw*], [*DIMPORT raw*], [*MNIGV raw*], [*Rubro*], [*Cuenta*],
      [*Centro*], [*TD*],
    ),
    ..purchases.map(row => (
      row.at(subdia-index),
      row.at(compro-index),
      row.at(serdoc-index),
      row.at(numdoc-index),
      row.at(fecdoc-index),
      row.at(ruc-index),
      row.at(nombre-index),
      row.at(dxglosa-index),
      row.at(usafec-index),
      row.at(tipcam-index),
      row.at(dimport-index),
      row.at(mnigv-index),
      row.at(rubro-index),
      row.at(cuenta-index),
      row.at(cencos-index),
      row.at(tipdoc-index),
    )),
  )
  v(4pt)
  text(size: 5pt)[Las filas conservan los valores normalizados del archivo de entrada. No se calculan asignaciones ni subtotales. La selección, el mapeo de cuentas y centros, y la presentación de CONCAR siguen sin verificarse.]
}
