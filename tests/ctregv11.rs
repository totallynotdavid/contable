use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
    time::{SystemTime, UNIX_EPOCH},
};

const JOURNAL_HEADERS: [&str; 38] = [
    "date",
    "subjournal",
    "voucher",
    "sequence",
    "currency",
    "account",
    "side",
    "amount",
    "annex",
    "reference_annex",
    "document_type",
    "document_number",
    "document_date",
    "due_date",
    "document_reference_2_type",
    "document_reference_2_number",
    "document_reference_2_date",
    "cost_center",
    "memo",
    "sales_ruc",
    "sales_customer_name",
    "sales_document_type",
    "sales_document_number",
    "sales_document_date",
    "sales_due_date",
    "sales_base_amount",
    "sales_discount_amount",
    "sales_isc_amount",
    "sales_igv_amount",
    "sales_other_non_base_amount",
    "sales_total_amount",
    "sales_igv_rate_code",
    "sales_igv_rate",
    "sales_isc_rate_code",
    "sales_isc_rate",
    "sales_tax_base",
    "sales_reference_igv_amount",
    "sales_reference_base_amount",
];

struct Fixture {
    _directory: PathBuf,
    journal: PathBuf,
    receivables: PathBuf,
    documents: PathBuf,
    subjournals: PathBuf,
    sales_accounts: PathBuf,
    states: PathBuf,
}

fn fixture() -> Fixture {
    let id = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let directory =
        std::env::temp_dir().join(format!("contable-ctregv11-{}-{id}", std::process::id()));
    fs::create_dir(&directory).unwrap();

    let periods = directory.join("periods.csv");
    let states = directory.join("states.csv");
    let journal = directory.join("journal.csv");
    let accounts = directory.join("accounts.csv");
    let cost_centers = directory.join("cost-centers.csv");
    let annexes = directory.join("annexes.csv");
    let document_types = directory.join("document-types.csv");
    let receivables = directory.join("receivable-accounts.csv");
    let documents = directory.join("sales-documents.csv");
    let subjournals = directory.join("sales-subjournals.csv");
    let sales_accounts = directory.join("sales-accounts.csv");

    fs::write(&periods, "month,status\n").unwrap();
    fs::write(
        &states,
        concat!(
            "date,subjournal,voucher,status,finalized_hash,description,conversion,conversion_type,exchange_rate,exchange_date,observation\n",
            "2025-03-10,01,000001,P,,Venta,,,,,\n",
        ),
    )
    .unwrap();
    fs::write(
        &accounts,
        concat!(
            "code,name,type,balance_level,annex_type,reference_annex_type,requires_cost_center,registration_mode,debit_destination,credit_destination\n",
            "121201,Clientes,A,3,C,,false,M,,\n",
            "4011,IGV por pagar,P,3,,,false,M,,\n",
            "7011,Ventas,G,3,,,false,M,,\n",
            "7021,Ingresos inafectos,G,3,,,false,M,,\n",
        ),
    )
    .unwrap();
    fs::write(&cost_centers, "code,name\n01,General\n").unwrap();
    fs::write(
        &annexes,
        "type,code,name,reference,ruc,currency,status\nC,CUST1,Cliente Demo,,20123456789,MN,V\n",
    )
    .unwrap();
    fs::write(&document_types, "table,code,name,side\n06,01,Factura,\n").unwrap();
    fs::write(&receivables, "account,currency\n121201,MN\n").unwrap();
    fs::write(&documents, "document_type,side\n01,D\n").unwrap();
    fs::write(
        &subjournals,
        "subjournal,igv_rate,register_column,pdb_destination,external_sale\n01,18.00,1,,N\n",
    )
    .unwrap();
    fs::write(
        &sales_accounts,
        "account,sales_type\n7011,\n7021,INAFECTA\n",
    )
    .unwrap();

    let mut writer = csv::Writer::from_path(&journal).unwrap();
    writer.write_record(JOURNAL_HEADERS).unwrap();
    for (sequence, account, side, amount, annex, memo) in [
        ("001", "121201", "D", "120.37", "CUST1", "Venta"),
        ("002", "7011", "H", "100.00", "", "Base afecta"),
        ("003", "7021", "H", "2.37", "", "Base inafecta"),
        ("004", "4011", "H", "18.00", "", "IGV"),
    ] {
        writer
            .write_record(journal_row(sequence, account, side, amount, annex, memo))
            .unwrap();
    }
    writer.flush().unwrap();

    let finalized = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["comprobantes", "finalizar"])
        .arg(&periods)
        .arg(&states)
        .arg(&journal)
        .arg(&accounts)
        .args(["01", "000001"])
        .arg(&cost_centers)
        .arg(&annexes)
        .arg(&document_types)
        .output()
        .unwrap();
    assert!(
        finalized.status.success(),
        "{}",
        String::from_utf8_lossy(&finalized.stderr)
    );
    fs::write(&states, finalized.stdout).unwrap();

    Fixture {
        _directory: directory,
        journal,
        receivables,
        documents,
        subjournals,
        sales_accounts,
        states,
    }
}

fn journal_row(
    sequence: &str,
    account: &str,
    side: &str,
    amount: &str,
    annex: &str,
    memo: &str,
) -> Vec<String> {
    let mut row = vec![String::new(); JOURNAL_HEADERS.len()];
    for (name, value) in [
        ("date", "2025-03-10"),
        ("subjournal", "01"),
        ("voucher", "000001"),
        ("sequence", sequence),
        ("currency", "MN"),
        ("account", account),
        ("side", side),
        ("amount", amount),
        ("annex", annex),
        ("document_type", "01"),
        ("document_number", "F001-000001"),
        ("document_date", "2025-03-10"),
        ("due_date", "2025-04-09"),
        ("memo", memo),
        ("sales_ruc", "20123456789"),
        ("sales_customer_name", "Cliente Demo"),
        ("sales_document_type", "01"),
        ("sales_document_number", "F001-000001"),
        ("sales_document_date", "2025-03-10"),
        ("sales_base_amount", "102.37"),
        ("sales_discount_amount", "0.00"),
        ("sales_isc_amount", "0.00"),
        ("sales_igv_amount", "18.00"),
        ("sales_other_non_base_amount", "0.00"),
        ("sales_total_amount", "120.37"),
        ("sales_igv_rate_code", "18"),
        ("sales_igv_rate", "18.00"),
        ("sales_tax_base", "102.37"),
    ] {
        let index = JOURNAL_HEADERS
            .iter()
            .position(|header| *header == name)
            .unwrap();
        row[index] = value.to_owned();
    }
    row
}

fn generate(fixture: &Fixture, recalculate: &str, adjustment: &str) -> Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ctregv11"])
        .arg(&fixture.journal)
        .arg(&fixture.receivables)
        .arg(&fixture.documents)
        .arg(&fixture.subjournals)
        .arg(&fixture.sales_accounts)
        .args(["2025-03", recalculate, adjustment])
        .arg(&fixture.states)
        .output()
        .unwrap()
}

fn field<'a>(headers: &'a csv::StringRecord, row: &'a csv::StringRecord, name: &str) -> &'a str {
    let index = headers.iter().position(|header| header == name).unwrap();
    &row[index]
}

#[test]
fn applies_the_configured_cap_to_inafecta_fractional_cents_at_the_cli() {
    let fixture = fixture();
    let output = generate(&fixture, "S", "0.20");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let mut reader = csv::Reader::from_reader(output.stdout.as_slice());
    let headers = reader.headers().unwrap().clone();
    let row = reader.records().next().unwrap().unwrap();
    assert_eq!(field(&headers, &row, "VT_MNAFEC"), "100.00");
    assert_eq!(field(&headers, &row, "VT_MNINAF"), "2.37");
    assert_eq!(field(&headers, &row, "VT_MNBAIMR"), "100.20");
}

#[test]
fn applies_only_available_fractional_cents_and_leaves_disabled_base_blank() {
    let fixture = fixture();
    let capped = generate(&fixture, "S", "0.50");
    assert!(
        capped.status.success(),
        "{}",
        String::from_utf8_lossy(&capped.stderr)
    );
    let mut reader = csv::Reader::from_reader(capped.stdout.as_slice());
    let headers = reader.headers().unwrap().clone();
    let row = reader.records().next().unwrap().unwrap();
    assert_eq!(field(&headers, &row, "VT_MNBAIMR"), "100.37");

    let disabled = generate(&fixture, "N", "-");
    assert!(
        disabled.status.success(),
        "{}",
        String::from_utf8_lossy(&disabled.stderr)
    );
    let mut reader = csv::Reader::from_reader(disabled.stdout.as_slice());
    let headers = reader.headers().unwrap().clone();
    let row = reader.records().next().unwrap().unwrap();
    assert_eq!(field(&headers, &row, "VT_MNBAIMR"), "");
}

#[test]
fn defaults_the_cap_to_the_legacy_field_value_and_rejects_invalid_caps() {
    let fixture = fixture();
    let default = generate(&fixture, "S", "-");
    assert!(
        default.status.success(),
        "{}",
        String::from_utf8_lossy(&default.stderr)
    );
    let mut reader = csv::Reader::from_reader(default.stdout.as_slice());
    let headers = reader.headers().unwrap().clone();
    let row = reader.records().next().unwrap().unwrap();
    assert_eq!(field(&headers, &row, "VT_MNBAIMR"), "100.20");

    let invalid = generate(&fixture, "S", "1.00");
    assert!(!invalid.status.success());
    assert!(String::from_utf8_lossy(&invalid.stderr).contains("between 0.00 and 0.99"));

    let disabled_adjustment = generate(&fixture, "N", "0.20");
    assert!(!disabled_adjustment.status.success());
    assert!(
        String::from_utf8_lossy(&disabled_adjustment.stderr)
            .contains("CENTS_ADJUSTMENT requires adjusted recalculation")
    );
}
