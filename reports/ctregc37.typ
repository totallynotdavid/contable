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
#let account-index = index("selected_account")
#let date-index = index("dfeccom2")
#let subjournal-index = index("dsubdia")
#let voucher-index = index("dcompro")
#let account-code-index = index("dcuenta")
#let annex-index = index("dcodane")
#let annex-reference-index = index("dcodane2")
#let document-number-index = index("dnumdoc")
#let document-type-index = index("dtipdoc")
#let currency-index = index("dcodmon")
#let import-index = index("dimport_raw")
#let rate-index = index("ctipcam_raw")
#let local-amount-index = index("dmnimport_raw")
#let debit-credit-index = index("ddh")
#let glosa-index = index("dxglosa")
#let cheque-name-index = index("ch_cnomche")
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
#let account = criteria.at(account-index)
#let details = records.filter(row => row.at(record-type) == "detail")
#for row in details {
  if row.at(parity-index) != "partial" or row.at(month-index) != month or row.at(account-index) != account {
    panic("Detail row does not match report criteria")
  }
}

#set document(title: "Registro de Control Financiero y Presupuestal · CTREGC37 · vista parcial")
#set page(paper: "a4", flipped: true, numbering: "1", margin: (x: 0.55cm, y: 0.55cm))
#set text(size: 5pt)
#align(center)[#text(size: 12pt, weight: "bold")[Registro de Control Financiero y Presupuestal · CTREGC37]]
#align(center)[Mes: #month · Cuenta: #account]
#align(center)[*Vista parcial. El manual indica que Reportes Varios no es para uso en el Perú.*]
#v(5pt)
#if details.len() == 0 {
  align(center)[No hay filas para el mes y la cuenta seleccionados.]
} else {
  table(
    columns: (0.58in, 0.3in, 0.48in, 0.5in, 0.5in, 0.5in, 0.28in, 0.7fr, 0.32in, 0.48in, 0.42in, 0.52in, 0.28in, 1fr, 0.75fr),
    align: (center, center, center, left, left, left, center, left, center, right, right, right, center, left, left),
    stroke: none,
    inset: (x: 2pt, y: 2pt),
    table.header(repeat: true,
      [*Fecha*], [*Sub.*], [*Comp.*], [*Cuenta*], [*Anexo*], [*Ref. anexo*], [*TD*], [*Documento*],
      [*Mon.*], [*DIMPORT raw*], [*CTIPCAM raw*], [*DMNIMPOR raw*], [*D/H*], [*Glosa*], [*Cheque*],
    ),
    ..details.map(row => (
      row.at(date-index),
      row.at(subjournal-index),
      row.at(voucher-index),
      row.at(account-code-index),
      row.at(annex-index),
      row.at(annex-reference-index),
      row.at(document-type-index),
      row.at(document-number-index),
      row.at(currency-index),
      row.at(import-index),
      row.at(rate-index),
      row.at(local-amount-index),
      row.at(debit-credit-index),
      row.at(glosa-index),
      row.at(cheque-name-index),
    )),
  )
  v(4pt)
  text(size: 5pt)[Las filas mantienen el orden del CSV de entrada y los importes, tipo de cambio y marcas D/H sin transformar. No se calculan saldos ni totales. La selección de subdiarios, la conversión de moneda y el diseño de salida de CONCAR siguen sin verificarse.]
}
