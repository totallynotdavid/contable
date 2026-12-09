use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

static NEXT_TEMP_DIR: AtomicU64 = AtomicU64::new(0);

const INPUT: &str = "provider_document_type,provider_document_number,paternal_surname,maternal_surname,names,domiciled,double_tax_treaty,receipt_type,series,number,total_service_amount,issue_date,payment_date,rent_withholding,pension_regime,pension_amount\n\
06,20123456789,Quispe,Huaman,Ana,1,0,R,E001,00000001,1000.50,2025-03-03,2025-03-10,1,2,12.50\n\
06,20123456789,Quispe,Huaman,Ana,1,0,R,E001,00000002,250,2025-03-04,2025-03-15,0,3,\n\
7,AB123,,,Mina,2,1,O,,,50,2025-03-05,2025-03-20,0,3,\n";

fn temp_dir() -> PathBuf {
    let sequence = NEXT_TEMP_DIR.fetch_add(1, Ordering::Relaxed);
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let path = std::env::temp_dir().join(format!(
        "contable-honorarios-plame-{}-{nonce}-{sequence}",
        std::process::id()
    ));
    fs::create_dir(&path).unwrap();
    path
}

fn records(path: &std::path::Path, contents: &str) {
    fs::write(path, contents).unwrap();
}

fn generate(period: &str, records_path: &Path, output_dir: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["honorarios", "plame", "generar", period, "20123456789"])
        .arg(records_path)
        .arg(output_dir)
        .output()
        .unwrap()
}

fn error_text(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

#[test]
fn initializes_the_documented_monthly_input() {
    let output = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["honorarios", "plame", "inicializar"])
        .output()
        .unwrap();
    assert!(output.status.success(), "{}", error_text(&output));
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "provider_document_type,provider_document_number,paternal_surname,maternal_surname,names,domiciled,double_tax_treaty,receipt_type,series,number,total_service_amount,issue_date,payment_date,rent_withholding,pension_regime,pension_amount\n"
    );
}

#[test]
fn writes_current_sunat_provider_and_paid_receipt_layouts() {
    let dir = temp_dir();
    let input = dir.join("records.csv");
    records(&input, INPUT);
    let output = generate("202503", &input, &dir);
    assert!(output.status.success(), "{}", error_text(&output));

    assert_eq!(
        fs::read_to_string(dir.join("060120250320123456789.ps4")).unwrap(),
        "06|20123456789|Quispe|Huaman|Ana|1|0\n7|AB123|||Mina|2|1\n"
    );
    assert_eq!(
        fs::read_to_string(dir.join("060120250320123456789.4ta")).unwrap(),
        "06|20123456789|R|E001|00000001|1000.50|03/03/2025|10/03/2025|1|2|12.50\n06|20123456789|R|E001|00000002|250|04/03/2025|15/03/2025|0|3|\n7|AB123|O|||50|05/03/2025|20/03/2025|0|3|\n"
    );
    assert!(
        String::from_utf8(output.stdout)
            .unwrap()
            .contains("2 providers, 3 receipts")
    );
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn rejects_receipts_paid_outside_the_requested_period_without_writing() {
    let dir = temp_dir();
    let input = dir.join("records.csv");
    let outside_period = INPUT.replace("2025-03-10", "2025-04-10");
    records(&input, &outside_period);
    let output = generate("202503", &input, &dir);
    assert!(!output.status.success());
    assert!(error_text(&output).contains("payment date is outside the requested period"));
    assert!(!dir.join("060120250320123456789.ps4").exists());
    assert!(!dir.join("060120250320123456789.4ta").exists());
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn rejects_provider_document_types_not_enabled_for_service_providers() {
    let dir = temp_dir();
    let input = dir.join("records.csv");
    records(&input, &INPUT.replace("06,20123456789", "09,20123456789"));
    let output = generate("202503", &input, &dir);
    assert!(!output.status.success());

    assert!(error_text(&output).contains("unsupported provider document type 09"));
    assert!(!dir.join("060120250320123456789.ps4").exists());
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn preserves_the_table_3_provider_code() {
    let dir = temp_dir();
    let input = dir.join("records.csv");
    let contents = INPUT.replacen(
        "06,20123456789,Quispe,Huaman,Ana,1,0",
        "1,12345678,Quispe,Huaman,Ana,2,0",
        1,
    );
    records(&input, &contents);

    let output = generate("202503", &input, &dir);
    assert!(output.status.success(), "{}", error_text(&output));

    let providers = fs::read_to_string(dir.join("060120250320123456789.ps4")).unwrap();
    assert!(providers.contains("1|12345678|Quispe|Huaman|Ana|2|0\n"));
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn rejects_conflicting_provider_identity_rows() {
    let dir = temp_dir();
    let input = dir.join("records.csv");
    let contents = INPUT.replace(
        "Huaman,Ana,1,0,R,E001,00000002",
        "Different,Ana,1,0,R,E001,00000002",
    );
    records(&input, &contents);

    let output = generate("202503", &input, &dir);
    assert!(!output.status.success());

    assert!(error_text(&output).contains("provider identity differs"));
    assert!(!dir.join("060120250320123456789.ps4").exists());
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn rejects_duplicate_receipt_references() {
    let dir = temp_dir();
    let input = dir.join("records.csv");
    let contents = INPUT.replace("00000002,250", "00000001,250");
    records(&input, &contents);

    let output = generate("202503", &input, &dir);
    assert!(!output.status.success());

    assert!(error_text(&output).contains("duplicate receipt reference"));
    assert!(!dir.join("060120250320123456789.ps4").exists());
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn refuses_to_overwrite_either_generated_file() {
    let dir = temp_dir();
    let input = dir.join("records.csv");
    records(&input, INPUT);
    let receipt_path = dir.join("060120250320123456789.4ta");
    fs::write(&receipt_path, "keep this file\n").unwrap();

    let output = generate("202503", &input, &dir);
    assert!(!output.status.success());

    assert!(error_text(&output).contains("output file already exists"));
    assert!(!dir.join("060120250320123456789.ps4").exists());
    assert_eq!(
        fs::read_to_string(receipt_path).unwrap(),
        "keep this file\n"
    );
    fs::remove_dir_all(dir).unwrap();
}
