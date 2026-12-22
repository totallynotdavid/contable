use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    sync::atomic::{AtomicU64, Ordering},
};

static NEXT_FIXTURE_ID: AtomicU64 = AtomicU64::new(0);

struct Fixture(PathBuf);

impl Fixture {
    fn new() -> Self {
        loop {
            let id = NEXT_FIXTURE_ID.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!(
                "contable-sql-mass-import-{}-{id}",
                std::process::id()
            ));
            match fs::create_dir(&path) {
                Ok(()) => return Self(path),
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(error) => panic!("create fixture directory: {error}"),
            }
        }
    }

    fn path(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(args)
        .output()
        .expect("run Contable CLI")
}

fn csv_records(output: &Output) -> Vec<csv::StringRecord> {
    csv::ReaderBuilder::new()
        .has_headers(false)
        .from_reader(output.stdout.as_slice())
        .records()
        .collect::<Result<_, _>>()
        .expect("parse CSV output")
}

fn write_purchase_tables(path: &Path, subjournal_marker: char) {
    let subjournal_description = format!("{:<59}{subjournal_marker}", "01");
    let mut writer = csv::Writer::from_path(path).unwrap();
    writer.write_record(["table", "code", "name"]).unwrap();
    for row in [
        ["02", "01", "Purchase journal"],
        ["03", "MN", "National currency"],
        ["05", "CC01", "Cost center"],
        ["06", "01", "Invoice"],
        ["53", "SUB01", subjournal_description.as_str()],
        ["53", "DOC01", "01       H"],
        ["53", "CTA01", "MN       401001"],
        ["59", "CTA01", "601001"],
    ] {
        writer.write_record(row).unwrap();
    }
    writer.flush().unwrap();
}

#[test]
fn ctmovi61_cli_emits_the_purchase_import_template() {
    let output = run(&["ctmovi61", "plantilla"]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );

    let rows = csv_records(&output);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].len(), 36);
    assert_eq!(rows[0].get(0), Some("SubDiario"));
    assert_eq!(rows[0].get(31), Some("Número de cuenta contable Inafecta"));
    assert_eq!(rows[0].get(32), Some("Centro de costo Inafecta"));
    assert_eq!(rows[0].get(35), Some("Sin Derecho a Crédito Fiscal"));
}

#[test]
fn ctmovi61_prepares_recovered_inaffected_and_no_credit_fields() {
    let fixture = Fixture::new();
    let purchase_path = fixture.path("purchases.csv");
    let tables_path = fixture.path("general-tables.csv");
    let accounts_path = fixture.path("accounts.csv");

    let template = run(&["ctmovi61", "plantilla"]);
    assert!(template.status.success());
    let headers = csv_records(&template).pop().expect("template header");
    let mut row = vec![String::new(); headers.len()];
    for (name, value) in [
        ("SubDiario", "01"),
        ("Comprobante", "010001"),
        ("Fecha de comprobante", "2024-01-02"),
        ("Fecha de documento", "2024-01-02"),
        ("Fecha de vencimiento o fecha de pago", "2024-01-02"),
        ("Tipo de Documento", "01"),
        ("Número de Documento", "F001"),
        ("Tipo de documento de identidad", "6"),
        ("Número de documento de identidad", "20123456789"),
        (
            "Apellidos y Nombres, denominación o razón social del proveedor",
            "Proveedor de prueba",
        ),
        ("Moneda", "MN"),
        ("Base imponible", "100.00"),
        ("IGV", "18.00"),
        ("Valor de las adquisiciones no gravadas", "10.00"),
        ("Importe total", "128.00"),
        ("Tipo de Conversión", "M"),
        ("Número de cuenta contable de costo o gasto", "601001"),
        ("Número de cuenta contable Inafecta", "602001"),
        ("Centro de costo Inafecta", "CC01"),
        ("Tasa IGV", "18"),
        ("Sin Derecho a Crédito Fiscal", "S"),
    ] {
        let index = headers
            .iter()
            .position(|header| header == name)
            .expect("template field");
        row[index] = value.to_owned();
    }
    let mut purchases = csv::Writer::from_path(&purchase_path).unwrap();
    purchases.write_record(headers.iter()).unwrap();
    purchases.write_record(row).unwrap();
    purchases.flush().unwrap();

    write_purchase_tables(&tables_path, '4');
    fs::write(
        &accounts_path,
        concat!(
            "code,name,type,requires_cost_center\n",
            "401001,Payable,P,false\n",
            "601001,Expense,G,false\n",
            "602001,Inaffected expense,G,true\n",
        ),
    )
    .unwrap();

    let output = run(&[
        "ctmovi61",
        "preparar",
        purchase_path.to_str().unwrap(),
        tables_path.to_str().unwrap(),
        accounts_path.to_str().unwrap(),
    ]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let rows = csv_records(&output);
    assert_eq!(rows.len(), 4, "one header plus three posting details");
    let headers = &rows[0];
    let account = headers
        .iter()
        .position(|header| header == "account")
        .unwrap();
    let side = headers.iter().position(|header| header == "side").unwrap();
    let amount = headers
        .iter()
        .position(|header| header == "original_amount")
        .unwrap();
    let center = headers
        .iter()
        .position(|header| header == "cost_center")
        .unwrap();
    let detail = |account_code: &str| {
        rows.iter()
            .skip(1)
            .find(|row| row.get(account) == Some(account_code))
            .expect("expected posting detail")
    };

    let expense = detail("601001");
    assert_eq!(expense.get(side), Some("D"));
    assert_eq!(expense.get(amount), Some("118.00"));
    let inaffected = detail("602001");
    assert_eq!(inaffected.get(side), Some("D"));
    assert_eq!(inaffected.get(amount), Some("10.00"));
    assert_eq!(inaffected.get(center), Some("CC01"));
    let payable = detail("401001");
    assert_eq!(payable.get(side), Some("H"));
    assert_eq!(payable.get(amount), Some("128.00"));
}

#[test]
fn ctmovi61_accepts_the_previous_35_column_contable_template() {
    const PREVIOUS_HEADERS: [&str; 35] = [
        "SubDiario",
        "Comprobante",
        "Fecha de comprobante",
        "Fecha de documento",
        "Fecha de vencimiento o fecha de pago",
        "Tipo de Documento",
        "Número de Documento",
        "Tipo de documento de identidad",
        "Número de documento de identidad",
        "Apellidos y Nombres, denominación o razón social del proveedor",
        "Moneda",
        "Base imponible",
        "IGV",
        "ICBPER",
        "Valor de las adquisiciones no gravadas",
        "ISC",
        "Impuesto de Retención",
        "Otros tributos y cargos",
        "Importe total",
        "Número de constancia de depósito de detracción",
        "Fecha de emisión de constancia de depósito de detracción",
        "Importe detracción",
        "Código detracción",
        "Tipo de Conversión",
        "Tipo de cambio",
        "Referencia del comprobante de pago que se modifica Fecha",
        "Referencia del comprobante de pago que se modifica Tipo",
        "Referencia del comprobante de pago que se modifica Serie",
        "Referencia del comprobante de pago que se modifica Numero",
        "Número de cuenta contable por pagar",
        "Número de cuenta contable de costo o gasto",
        "Centro de costo",
        "Anexo de referencia (Cuenta por pagar)",
        "Tasa IGV",
        "Anexo Cuenta de costo o gasto",
    ];
    let fixture = Fixture::new();
    let input = fixture.path("previous-template.csv");
    let mut row = vec![String::new(); PREVIOUS_HEADERS.len()];
    for (index, value) in [
        (0, "01"),
        (1, "010001"),
        (2, "2024-01-02"),
        (3, "2024-01-02"),
        (4, "2024-01-02"),
        (5, "01"),
        (6, "F001"),
        (7, "6"),
        (8, "20123456789"),
        (9, "Proveedor de prueba"),
        (10, "MN"),
        (11, "100.00"),
        (12, "18.00"),
        (14, "10.00"),
        (18, "128.00"),
        (23, "M"),
        (30, "601001"),
        (33, "18"),
    ] {
        row[index] = value.to_owned();
    }
    let mut writer = csv::Writer::from_path(&input).unwrap();
    writer.write_record(PREVIOUS_HEADERS).unwrap();
    writer.write_record(row).unwrap();
    writer.flush().unwrap();

    let output = run(&["ctmovi61", "validar", input.to_str().unwrap()]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let rows = csv_records(&output);
    assert_eq!(rows[1].get(3), Some("format_valid"));
}

#[test]
fn ctmovi61_rejects_no_credit_flag_without_table53_character_60() {
    let fixture = Fixture::new();
    let purchase_path = fixture.path("purchases.csv");
    let tables_path = fixture.path("general-tables.csv");
    let accounts_path = fixture.path("accounts.csv");

    let template = run(&["ctmovi61", "plantilla"]);
    let headers = csv_records(&template).pop().expect("template header");
    let mut row = vec![String::new(); headers.len()];
    for (name, value) in [
        ("SubDiario", "01"),
        ("Comprobante", "010001"),
        ("Fecha de comprobante", "2024-01-02"),
        ("Fecha de documento", "2024-01-02"),
        ("Fecha de vencimiento o fecha de pago", "2024-01-02"),
        ("Tipo de Documento", "01"),
        ("Número de Documento", "F001"),
        ("Tipo de documento de identidad", "6"),
        ("Número de documento de identidad", "20123456789"),
        (
            "Apellidos y Nombres, denominación o razón social del proveedor",
            "Proveedor de prueba",
        ),
        ("Moneda", "MN"),
        ("Base imponible", "100.00"),
        ("IGV", "18.00"),
        ("Importe total", "118.00"),
        ("Tipo de Conversión", "M"),
        ("Tasa IGV", "18"),
        ("Sin Derecho a Crédito Fiscal", "S"),
    ] {
        let index = headers
            .iter()
            .position(|header| header == name)
            .expect("template field");
        row[index] = value.to_owned();
    }
    let mut purchases = csv::Writer::from_path(&purchase_path).unwrap();
    purchases.write_record(headers.iter()).unwrap();
    purchases.write_record(row).unwrap();
    purchases.flush().unwrap();
    write_purchase_tables(&tables_path, '3');
    fs::write(
        &accounts_path,
        concat!(
            "code,name,type,requires_cost_center\n",
            "401001,Payable,P,false\n",
            "601001,Expense,G,false\n",
        ),
    )
    .unwrap();

    let output = run(&[
        "ctmovi61",
        "preparar",
        purchase_path.to_str().unwrap(),
        tables_path.to_str().unwrap(),
        accounts_path.to_str().unwrap(),
    ]);
    assert!(!output.status.success());
    assert!(
        String::from_utf8_lossy(&output.stderr)
            .contains("Table 53 subjournal character 60 to be 4"),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn ctmovi61_registration_applies_recovered_conversion_in_both_directions() {
    let fixture = Fixture::new();
    let purchases_path = fixture.path("purchases.csv");
    let tables_path = fixture.path("general-tables.csv");
    let accounts_path = fixture.path("accounts.csv");
    let annexes_path = fixture.path("annexes.csv");
    let document_types_path = fixture.path("document-types.csv");
    let periods_path = fixture.path("periods.csv");
    let states_path = fixture.path("states.csv");
    let journal_path = fixture.path("journal.csv");
    let subjournals_path = fixture.path("subjournals.csv");
    let rates_path = fixture.path("rates.csv");
    let journal_output = fixture.path("journal-output.csv");
    let states_output = fixture.path("states-output.csv");

    let template = run(&["ctmovi61", "plantilla"]);
    assert!(template.status.success());
    let headers = csv_records(&template).pop().expect("purchase template");
    let mut purchases = csv::Writer::from_path(&purchases_path).unwrap();
    purchases.write_record(headers.iter()).unwrap();
    for (voucher, document, currency) in [("010001", "F001", "MN"), ("010002", "F002", "US")] {
        let mut row = vec![String::new(); headers.len()];
        for (name, value) in [
            ("SubDiario", "01"),
            ("Fecha de comprobante", "2024-01-02"),
            ("Fecha de documento", "2024-01-02"),
            ("Fecha de vencimiento o fecha de pago", "2024-01-02"),
            ("Tipo de Documento", "01"),
            ("Tipo de documento de identidad", "6"),
            ("Número de documento de identidad", "20123456789"),
            (
                "Apellidos y Nombres, denominación o razón social del proveedor",
                "Proveedor de prueba",
            ),
            ("Base imponible", "100.00"),
            ("IGV", "18.00"),
            ("Importe total", "118.00"),
            ("Tipo de Conversión", "M"),
            ("Tasa IGV", "18"),
            ("Sin Derecho a Crédito Fiscal", "S"),
        ] {
            let index = headers
                .iter()
                .position(|header| header == name)
                .expect("purchase template field");
            row[index] = value.to_owned();
        }
        for (name, value) in [
            ("Comprobante", voucher),
            ("Número de Documento", document),
            ("Moneda", currency),
        ] {
            let index = headers
                .iter()
                .position(|header| header == name)
                .expect("purchase template field");
            row[index] = value.to_owned();
        }
        purchases.write_record(row).unwrap();
    }
    purchases.flush().unwrap();

    let subjournal_description = format!("{:<59}4", "01");
    let mut tables = csv::Writer::from_path(&tables_path).unwrap();
    tables.write_record(["table", "code", "name"]).unwrap();
    for row in [
        ["02", "01", "Purchase journal"],
        ["03", "MN", "National currency"],
        ["03", "US", "US dollars"],
        ["06", "01", "Invoice"],
        ["53", "SUB01", subjournal_description.as_str()],
        ["53", "DOC01", "01       H"],
        ["53", "CTA01", "MN       401001"],
        ["53", "CTA02", "US       401002"],
        ["59", "CTA01", "601001"],
    ] {
        tables.write_record(row).unwrap();
    }
    tables.flush().unwrap();
    fs::write(
        &accounts_path,
        concat!(
            "code,name,type,annex_type,requires_cost_center\n",
            "401001,MN payable,P,P,false\n",
            "401002,US payable,P,P,false\n",
            "601001,Expense,G,,false\n",
        ),
    )
    .unwrap();
    fs::write(
        &annexes_path,
        concat!(
            "type,code,name,reference,ruc,currency,status\n",
            "P,20123456789,Proveedor de prueba,,20123456789,MN,V\n",
        ),
    )
    .unwrap();
    fs::write(
        &document_types_path,
        "table,code,name,side\n06,01,Invoice,\n",
    )
    .unwrap();
    fs::write(&periods_path, "month,status\n").unwrap();
    fs::write(
        &states_path,
        "date,subjournal,voucher,status,finalized_hash,conversion\n",
    )
    .unwrap();
    fs::write(
        &journal_path,
        "date,subjournal,voucher,currency,account,side,amount\n",
    )
    .unwrap();
    fs::write(&subjournals_path, "code,name\n01,Purchases\n").unwrap();
    fs::write(
        &rates_path,
        "date,currency,buy,sell\n2024-01-02,US,3.7000000,3.8000000\n",
    )
    .unwrap();

    let result = run(&[
        "ctmovi61",
        "registrar",
        purchases_path.to_str().unwrap(),
        periods_path.to_str().unwrap(),
        states_path.to_str().unwrap(),
        journal_path.to_str().unwrap(),
        accounts_path.to_str().unwrap(),
        subjournals_path.to_str().unwrap(),
        rates_path.to_str().unwrap(),
        "-",
        annexes_path.to_str().unwrap(),
        document_types_path.to_str().unwrap(),
        "-",
        tables_path.to_str().unwrap(),
        journal_output.to_str().unwrap(),
        states_output.to_str().unwrap(),
    ]);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );

    let mut journal_reader = csv::Reader::from_path(&journal_output).unwrap();
    let journal_headers = journal_reader.headers().unwrap().clone();
    let column = |name: &str| {
        journal_headers
            .iter()
            .position(|header| header == name)
            .unwrap()
    };
    let date = column("date");
    let subjournal = column("subjournal");
    let voucher = column("voucher");
    let currency = column("currency");
    let account = column("account");
    let side = column("side");
    let amount = column("amount");
    let original_amount = column("original_amount");
    let records = journal_reader
        .records()
        .map(Result::unwrap)
        .collect::<Vec<_>>();
    assert!(records.iter().all(|row| &row[original_amount] == "118.00"));
    let mut actual = records
        .into_iter()
        .map(|row| {
            (
                row[date].to_owned(),
                row[subjournal].to_owned(),
                row[voucher].to_owned(),
                row[currency].to_owned(),
                row[account].to_owned(),
                row[side].to_owned(),
                row[amount].to_owned(),
            )
        })
        .collect::<Vec<_>>();
    actual.sort();
    let mut expected = vec![
        ("2024-01-02", "01", "010001", "MN", "401001", "H", "118.00"),
        ("2024-01-02", "01", "010001", "US", "401001", "H", "31.89"),
        ("2024-01-02", "01", "010001", "MN", "601001", "D", "118.00"),
        ("2024-01-02", "01", "010001", "US", "601001", "D", "31.89"),
        ("2024-01-02", "01", "010002", "MN", "401002", "H", "436.60"),
        ("2024-01-02", "01", "010002", "US", "401002", "H", "118.00"),
        ("2024-01-02", "01", "010002", "MN", "601001", "D", "436.60"),
        ("2024-01-02", "01", "010002", "US", "601001", "D", "118.00"),
    ]
    .into_iter()
    .map(
        |(date, subjournal, voucher, currency, account, side, amount)| {
            (
                date.to_owned(),
                subjournal.to_owned(),
                voucher.to_owned(),
                currency.to_owned(),
                account.to_owned(),
                side.to_owned(),
                amount.to_owned(),
            )
        },
    )
    .collect::<Vec<_>>();
    expected.sort();
    assert_eq!(actual, expected);
}

#[test]
fn ctmovi62_cli_emits_the_sales_import_template() {
    let output = run(&["ctmovi62", "plantilla"]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );

    let rows = csv_records(&output);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].len(), 31);
    assert_eq!(rows[0].get(0), Some("SubDiario"));
    assert_eq!(rows[0].get(30), Some("Anexo de Referencia"));
}

#[test]
fn ctmovi62_registration_preserves_xanul_rows_and_zeroes_canonical_details() {
    let fixture = Fixture::new();
    let sales_path = fixture.path("sales.csv");
    let periods_path = fixture.path("periods.csv");
    let states_path = fixture.path("states.csv");
    let journal_path = fixture.path("journal.csv");
    let accounts_path = fixture.path("accounts.csv");
    let subjournals_path = fixture.path("subjournals.csv");
    let rates_path = fixture.path("rates.csv");
    let annexes_path = fixture.path("annexes.csv");
    let document_types_path = fixture.path("document-types.csv");
    let tables_path = fixture.path("general-tables.csv");
    let journal_output = fixture.path("journal-output.csv");
    let states_output = fixture.path("states-output.csv");
    let general_tables_output = fixture.path("general-tables-output.csv");
    let voided_output = fixture.path("voided-sales.csv");
    let configured_tables_path = fixture.path("configured-general-tables.csv");
    let configured_journal_output = fixture.path("configured-journal-output.csv");
    let configured_states_output = fixture.path("configured-states-output.csv");
    let configured_voided_output = fixture.path("configured-voided-sales.csv");

    let template = run(&["ctmovi62", "plantilla"]);
    assert!(template.status.success());
    let headers = csv_records(&template).pop().expect("sales template");
    let mut sales = csv::Writer::from_path(&sales_path).unwrap();
    sales.write_record(headers.iter()).unwrap();
    for (voucher, document, currency, base, igv, total, custom_rate) in [
        ("010001", "000001", "MN", "0.00", "0.00", "0.00", "2.50"),
        (
            "010002", "000002", "US", "100.00", "18.00", "118.00", "3.25",
        ),
    ] {
        let mut row = vec![String::new(); headers.len()];
        for (name, value) in [
            ("SubDiario", "01"),
            ("Moneda", currency),
            ("Fecha de emisión de comprobante de pago", "2024-01-02"),
            ("Fecha de vencimiento o fecha de pago", "2024-01-02"),
            ("Tipo de documento", "01"),
            ("Serie o Nro Maq Regist de documento", "F001"),
            ("Tipo de documento de identidad", "1"),
            ("Número de documento de identidad", "XANUL001"),
            (
                "Apellidos y Nombres, denominación o razón social del proveedor",
                "Cliente anulado",
            ),
            ("Base imponible de la operación gravada", base),
            ("IGV Y/O IPM", igv),
            ("Importe total", total),
            ("Tipo de Conversión", "C"),
            ("Tipo de cambio", custom_rate),
        ] {
            let index = headers
                .iter()
                .position(|header| header == name)
                .expect("sales template field");
            row[index] = value.to_owned();
        }
        for (name, value) in [("Comprobante", voucher), ("Número de documento", document)] {
            let index = headers
                .iter()
                .position(|header| header == name)
                .expect("sales template field");
            row[index] = value.to_owned();
        }
        sales.write_record(row).unwrap();
    }
    sales.flush().unwrap();

    let mn_receivable = format!("{:<2}{:<7}{:<12}", "MN", "", "401001");
    let us_receivable = format!("{:<2}{:<7}{:<12}", "US", "", "401002");
    let income_mapping = format!("{:<8} {:<12}", "701001", "701001");
    let document_type = format!("{:<58}01", "Invoice");
    let mut tables = csv::Writer::from_path(&tables_path).unwrap();
    tables.write_record(["table", "code", "name"]).unwrap();
    for row in [
        ["02", "01", "Sales journal"],
        ["03", "MN", "National currency"],
        ["03", "US", "US dollars"],
        ["06", "01", document_type.as_str()],
        ["56", "SUB01", "01"],
        ["56", "DOC01", "01       D"],
        ["56", "CTA01", mn_receivable.as_str()],
        ["56", "CTA02", us_receivable.as_str()],
        ["56", "VTA01", income_mapping.as_str()],
        ["56", "XANUL", "XANUL001"],
    ] {
        tables.write_record(row).unwrap();
    }
    tables.flush().unwrap();
    let original_general_tables = fs::read_to_string(&tables_path).unwrap();
    fs::write(
        &accounts_path,
        concat!(
            "code,name,type,annex_type,requires_cost_center\n",
            "401001,Receivable MN,P,C,false\n",
            "401002,Receivable US,P,C,false\n",
            "701001,Sales income,G,,false\n",
        ),
    )
    .unwrap();
    fs::write(&periods_path, "month,status\n").unwrap();
    fs::write(
        &states_path,
        "date,subjournal,voucher,status,finalized_hash,conversion\n",
    )
    .unwrap();
    fs::write(
        &journal_path,
        "date,subjournal,voucher,currency,account,side,amount\n",
    )
    .unwrap();
    fs::write(&subjournals_path, "code,name\n01,Sales\n").unwrap();
    fs::write(
        &rates_path,
        "date,currency,buy,sell\n2024-01-02,US,3.7000000,3.8000000\n",
    )
    .unwrap();
    fs::write(
        &annexes_path,
        concat!(
            "type,code,name,reference,ruc,currency,status\n",
            "C,XANUL001,Cliente anulado,,XANUL001,MN,V\n",
        ),
    )
    .unwrap();
    fs::write(
        &document_types_path,
        "table,code,name,side\n06,01,Invoice,\n",
    )
    .unwrap();

    let base_args = [
        "ctmovi62",
        "registrar",
        sales_path.to_str().unwrap(),
        periods_path.to_str().unwrap(),
        states_path.to_str().unwrap(),
        journal_path.to_str().unwrap(),
        accounts_path.to_str().unwrap(),
        subjournals_path.to_str().unwrap(),
        rates_path.to_str().unwrap(),
        "-",
        annexes_path.to_str().unwrap(),
        document_types_path.to_str().unwrap(),
        "-",
        tables_path.to_str().unwrap(),
        journal_output.to_str().unwrap(),
        states_output.to_str().unwrap(),
    ];

    let mn_mapping = format!("{:<9}{:<12}", "", "401001");
    let us_mapping = format!("{:<9}{:<12}", "", "401002");
    let income_account_mapping = format!("{:<9}{:<12}", "", "701001");
    let mut configured_tables = csv::Writer::from_path(&configured_tables_path).unwrap();
    configured_tables
        .write_record(["table", "code", "name"])
        .unwrap();
    for row in csv::Reader::from_path(&tables_path)
        .unwrap()
        .records()
        .map(Result::unwrap)
    {
        configured_tables.write_record(row.iter()).unwrap();
    }
    for row in [
        ["56", "VEN01", mn_mapping.as_str()],
        ["56", "VEN02", us_mapping.as_str()],
        ["56", "VEN03", income_account_mapping.as_str()],
    ] {
        configured_tables.write_record(row).unwrap();
    }
    configured_tables.flush().unwrap();

    let mut configured_args = base_args.to_vec();
    configured_args[13] = configured_tables_path.to_str().unwrap();
    configured_args[14] = configured_journal_output.to_str().unwrap();
    configured_args[15] = configured_states_output.to_str().unwrap();
    configured_args.extend([
        "--voided-sales-out",
        configured_voided_output.to_str().unwrap(),
    ]);
    let configured_result = run(&configured_args);
    assert!(
        configured_result.status.success(),
        "{}",
        String::from_utf8_lossy(&configured_result.stderr)
    );
    assert!(configured_journal_output.exists());
    assert!(!general_tables_output.exists());

    let missing_general_tables = run(&base_args);
    assert!(!missing_general_tables.status.success());
    assert!(
        String::from_utf8_lossy(&missing_general_tables.stderr).contains(
            "sales defaults require --general-tables-out to preserve inserted Table 56 mappings"
        ),
        "{}",
        String::from_utf8_lossy(&missing_general_tables.stderr)
    );
    assert!(!journal_output.exists());
    assert!(!general_tables_output.exists());

    let mut args = base_args.to_vec();
    args.extend([
        "--general-tables-out",
        general_tables_output.to_str().unwrap(),
    ]);
    let missing_voided_sales = run(&args);
    assert!(!missing_voided_sales.status.success());
    assert!(
        String::from_utf8_lossy(&missing_voided_sales.stderr)
            .contains("XANUL sales rows require --voided-sales-out"),
        "{}",
        String::from_utf8_lossy(&missing_voided_sales.stderr)
    );
    assert!(!journal_output.exists());
    assert!(!general_tables_output.exists());

    args.extend(["--voided-sales-out", voided_output.to_str().unwrap()]);
    let result = run(&args);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );

    let generated_general_tables = csv::Reader::from_path(&general_tables_output)
        .unwrap()
        .records()
        .map(Result::unwrap)
        .map(|row| (row[0].to_owned(), row[1].to_owned(), row[2].to_owned()))
        .collect::<Vec<_>>();
    for (code, account, name) in [
        ("VEN01", "401001", "Cuentas por Cobrar Soles"),
        ("VEN02", "401002", "Cuentas por Cobrar Dolares"),
        ("VEN03", "701001", "Cuenta de Ingresos Ventas"),
    ] {
        let generated = generated_general_tables
            .iter()
            .find(|(table, generated_code, _)| table == "56" && generated_code == code)
            .unwrap_or_else(|| panic!("missing generated Table 56 {code}"));
        assert!(generated.2.contains(account), "{code}: {}", generated.2);
        assert!(generated.2.contains(name), "{code}: {}", generated.2);
    }
    assert_eq!(
        fs::read_to_string(&tables_path).unwrap(),
        original_general_tables
    );

    let mut journal_reader = csv::Reader::from_path(&journal_output).unwrap();
    let journal_headers = journal_reader.headers().unwrap().clone();
    let column = |headers: &csv::StringRecord, name: &str| {
        headers
            .iter()
            .position(|header| header == name)
            .unwrap_or_else(|| panic!("missing CSV column {name}"))
    };
    let voucher = column(&journal_headers, "voucher");
    let currency = column(&journal_headers, "currency");
    let account = column(&journal_headers, "account");
    let side = column(&journal_headers, "side");
    let amount = column(&journal_headers, "amount");
    let mut journal_rows = journal_reader
        .records()
        .map(|record| {
            let row = record.unwrap();
            (
                row[voucher].to_owned(),
                row[currency].to_owned(),
                row[account].to_owned(),
                row[side].to_owned(),
                row[amount].to_owned(),
            )
        })
        .collect::<Vec<_>>();
    journal_rows.sort();
    let mut expected_journal_rows = vec![
        ("010001", "MN", "401001", "D", "0.00"),
        ("010002", "US", "401002", "D", "0.00"),
    ]
    .into_iter()
    .map(|(voucher, currency, account, side, amount)| {
        (
            voucher.to_owned(),
            currency.to_owned(),
            account.to_owned(),
            side.to_owned(),
            amount.to_owned(),
        )
    })
    .collect::<Vec<_>>();
    expected_journal_rows.sort();
    assert_eq!(journal_rows, expected_journal_rows);

    let mut sidecar = csv::Reader::from_path(voided_output).unwrap();
    let sidecar_headers = sidecar.headers().unwrap().clone();
    let source_row = column(&sidecar_headers, "source_row");
    let record_status = column(&sidecar_headers, "record_status");
    let legacy_status = column(&sidecar_headers, "legacy_status");
    let receivable_side = column(&sidecar_headers, "legacy_receivable_side");
    let receivable_account = column(&sidecar_headers, "resolved_receivable_account");
    let conversion_type = column(&sidecar_headers, "legacy_conversion_type");
    let conversion_flag = column(&sidecar_headers, "legacy_conversion_flag");
    let debit_total = column(&sidecar_headers, "legacy_debit_total");
    let credit_total = column(&sidecar_headers, "legacy_credit_total");
    let sale_total = column(&sidecar_headers, "Importe total");
    let sale_conversion = column(&sidecar_headers, "Tipo de Conversión");
    let voided_rows = sidecar
        .records()
        .map(|record| {
            let row = record.unwrap();
            (
                row[source_row].to_owned(),
                row[record_status].to_owned(),
                row[legacy_status].to_owned(),
                row[receivable_side].to_owned(),
                row[receivable_account].to_owned(),
                row[conversion_type].to_owned(),
                row[conversion_flag].to_owned(),
                row[debit_total].to_owned(),
                row[credit_total].to_owned(),
                row[sale_total].to_owned(),
                row[sale_conversion].to_owned(),
            )
        })
        .collect::<Vec<_>>();
    assert_eq!(
        voided_rows,
        vec![
            (
                "2".to_owned(),
                "voided".to_owned(),
                "F".to_owned(),
                "D".to_owned(),
                "401001".to_owned(),
                "M".to_owned(),
                "N".to_owned(),
                "1000.00".to_owned(),
                "1000.00".to_owned(),
                "0.00".to_owned(),
                "C".to_owned(),
            ),
            (
                "3".to_owned(),
                "voided".to_owned(),
                "F".to_owned(),
                "D".to_owned(),
                "401002".to_owned(),
                "M".to_owned(),
                "N".to_owned(),
                "1000.00".to_owned(),
                "1000.00".to_owned(),
                "118.00".to_owned(),
                "C".to_owned(),
            ),
        ]
    );

    let mut states = csv::Reader::from_path(states_output).unwrap();
    let state_headers = states.headers().unwrap().clone();
    let status = column(&state_headers, "status");
    let hash = column(&state_headers, "finalized_hash");
    let conversion = column(&state_headers, "conversion_type");
    let state_rows = states
        .records()
        .map(|record| {
            let row = record.unwrap();
            (
                row[status].to_owned(),
                row[hash].to_owned(),
                row[conversion].to_owned(),
            )
        })
        .collect::<Vec<_>>();
    assert_eq!(state_rows.len(), 2);
    assert!(state_rows.iter().all(|(status, hash, conversion)| {
        status == "F" && !hash.is_empty() && conversion == "M"
    }));
}
