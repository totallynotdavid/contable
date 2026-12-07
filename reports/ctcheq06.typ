#let source = sys.inputs.at("data", default: none)
#if source == none { panic("Provide --input data=/path/to/ctcheq06.csv") }
#let rows = csv(source)
#if rows.len() == 0 { panic("The CSV is empty") }
#let headings = rows.first()
#let index(name) = {
  let positions = headings.enumerate().filter(((i, value)) => value == name)
  if positions.len() != 1 { panic("Expected one CSV column named " + name) }
  positions.first().first()
}
#let field = index("record_type")
#let parity = index("parity")
#let bank = index("bank_account")
#let bank-description = index("bank_description")
#let bank-name = index("bank_name")
#let bank-number = index("bank_account_number")
#let bank-currency = index("bank_currency")
#let ledger-account = index("ledger_account")
#let cheque-date = index("cheque_date")
#let cheque-number = index("cheque_number")
#let cheque-amount = index("cheque_amount")
#let cheque-currency = index("cheque_currency")
#let payee = index("payee_name")
#let annex-name = index("annex_name")
#let cheque-state = index("cheque_state")
#let cheque-situation = index("cheque_situation")
#let subjournal = index("subjournal")
#let voucher = index("voucher")
#let voucher-date = index("voucher_date")
#let account = index("line_account")
#let annex = index("line_annex")
#let cost-center = index("line_cost_center")
#let area = index("line_area")
#let document-type = index("document_type")
#let document-number = index("document_number")
#let reference-type = index("reference_type")
#let reference-number = index("reference_number")
#let memo = index("line_memo")
#let currency = index("currency")
#let side = index("side")
#let amount = index("amount")
#let total-debit = index("total_debit")
#let total-credit = index("total_credit")
#let start = index("filter_cheque_start")
#let end = index("filter_cheque_end")
#let data = rows.slice(1)
#let criteria = data.filter(row => row.at(field) == "criteria")
#if criteria.len() != 1 { panic("Expected one cheque range criteria row") }
#let criteria = criteria.first()
#let cheque-pattern = regex("^-?[0-9]+\\.[0-9]{2}$")
#let cheques = data.filter(row => row.at(field) == "cheque")
#for row in data {
  if row.len() != headings.len() { panic("CSV row has the wrong number of columns") }
  if row.at(parity) != "partial" { panic("Expected partial parity marker") }
  if not (row.at(field) in ("criteria", "cheque", "detail", "total")) {
    panic("Invalid record type " + row.at(field))
  }
  if row.at(field) == "cheque" and row.at(cheque-amount).match(cheque-pattern) == none {
    panic("Invalid cheque amount")
  }
  if row.at(field) == "detail" and row.at(amount).match(cheque-pattern) == none {
    panic("Invalid journal amount")
  }
}
#if criteria.at(bank) == "" or criteria.at(start) == "" or criteria.at(end) == "" {
  panic("Incomplete bank account or cheque range")
}
#set document(title: "CTCHEQ06 cheque voucher")
#set page(paper: "a4", margin: (x: 1.2cm, y: 1.2cm), numbering: "1")
#set text(size: 8pt)
#if cheques.len() == 0 {
  align(center)[No hay cheques dentro del rango seleccionado.]
} else {
  for (position, cheque) in cheques.enumerate() {
    if position > 0 { pagebreak() }
    let matches-cheque(row) = {
      (
        row.at(bank),
        row.at(cheque-date),
        row.at(cheque-number),
        row.at(subjournal),
        row.at(voucher),
      ) == (
        cheque.at(bank),
        cheque.at(cheque-date),
        cheque.at(cheque-number),
        cheque.at(subjournal),
        cheque.at(voucher),
      )
    }
    let details = data.filter(row => row.at(field) == "detail" and matches-cheque(row))
    let totals = data.filter(row => row.at(field) == "total" and matches-cheque(row))
    align(center)[
      #text(size: 14pt, weight: "bold")[Impresión Cheque-Voucher Manual · CTCHEQ06]
      \
      #text(size: 8pt)[Paridad parcial: el diseño exacto y la interpretación de algunos campos del voucher no están verificados.]
    ]
    v(8pt)
    grid(
      columns: (1fr, 1fr),
      column-gutter: 12pt,
      [*Banco:* #cheque.at(bank-name) · #cheque.at(bank-description)\
      *Cuenta bancaria:* #cheque.at(bank) · #cheque.at(bank-number)\
      *Cuenta contable:* #cheque.at(ledger-account) · #cheque.at(bank-currency)],
      [*Cheque:* #cheque.at(cheque-number)\
      *Fecha:* #cheque.at(cheque-date)\
      *Importe:* #cheque.at(cheque-amount) #cheque.at(cheque-currency)],
    )
    v(5pt)
    text(weight: "bold")[Páguese a nombre de:]
    linebreak()
    [#cheque.at(payee)]
    if cheque.at(annex-name) != "" {
      linebreak()
      text(weight: "bold")[Proveedor: #cheque.at(annex-name)]
    }
    linebreak()
    text(weight: "bold")[Voucher: #cheque.at(subjournal)/#cheque.at(voucher)]
    if cheque.at(voucher-date) != "" { [ · Fecha: #cheque.at(voucher-date)] }
    linebreak()
    text(size: 7pt)[Estado exportado: #cheque.at(cheque-state) · Situación exportada: #cheque.at(cheque-situation)]
    v(6pt)
    if details.len() == 0 {
      text(style: "italic")[No se exportaron líneas del voucher asociado.]
    } else {
      table(
        columns: (0.62in, 0.42in, 0.48in, 0.32in, 0.6in, 0.6in, 1fr, 0.35in, 0.62in, 0.62in),
        align: (left, left, left, left, left, left, left, center, right, right),
        inset: (x: 2pt, y: 2pt),
        stroke: none,
        table.header(repeat: true,
          [*Cuenta*], [*Anexo*], [*C. Costo*], [*Área*], [*Documento*], [*Referencia*], [*Glosa*], [*Mon.*], [*Debe*], [*Haber*],
        ),
        ..details.map(row => (
          row.at(account),
          row.at(annex),
          row.at(cost-center),
          row.at(area),
          row.at(document-type) + " " + row.at(document-number),
          row.at(reference-type) + " " + row.at(reference-number),
          row.at(memo),
          row.at(currency),
          if row.at(side) == "D" { row.at(amount) } else { "" },
          if row.at(side) == "H" { row.at(amount) } else { "" },
        )).flatten(),
      )
      v(4pt)
      align(right)[
        #for total in totals {
          [*Total #total.at(currency):* Debe #total.at(total-debit) · Haber #total.at(total-credit)\
          ]
        }
      ]
    }
    v(10pt)
    grid(
      columns: (1fr, 1fr, 1fr),
      column-gutter: 10pt,
      align(center)[#line(length: 90%)\VoBo Contador],
      align(center)[#line(length: 90%)\VoBo Gerente Fin.],
      align(center)[#line(length: 90%)\VoBo Gerente Gral.],
    )
    v(8pt)
    align(center)[*RECIBÍ CONFORME*]
    linebreak()
    align(center)[Fecha: .............................. · D.N.I.: .............................. · Firma: ..............................]
    linebreak()
    align(center)[Nombre y apellidos: ................................................................................................]
  }
}
