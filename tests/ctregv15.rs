use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

static NEXT_FIXTURE: AtomicU64 = AtomicU64::new(0);

fn fixture() -> PathBuf {
    let id = NEXT_FIXTURE.fetch_add(1, Ordering::Relaxed);
    let directory = std::env::temp_dir().join(format!(
        "contable-ctregv15-{}-{}-{id}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&directory).unwrap();

    let header = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ctregv12", "crear"])
        .output()
        .unwrap();
    assert!(
        header.status.success(),
        "{}",
        String::from_utf8_lossy(&header.stderr)
    );
    let mut source = csv::Reader::from_reader(header.stdout.as_slice());
    let headers = source.headers().unwrap().clone();
    let path = directory.join("sales-register.csv");
    let mut writer = csv::Writer::from_path(&path).unwrap();
    writer.write_record(&headers).unwrap();
    writer
        .write_record(record(
            &headers,
            "100",
            "2025-03-01",
            "100.00",
            "18.00",
            "118.00",
        ))
        .unwrap();
    writer
        .write_record(record(
            &headers,
            "099",
            "2025-03-02",
            "50.00",
            "9.00",
            "59.00",
        ))
        .unwrap();
    writer.flush().unwrap();
    path
}

fn record(
    headers: &csv::StringRecord,
    number: &str,
    document_date: &str,
    base: &str,
    igv: &str,
    total: &str,
) -> Vec<String> {
    let mut row = vec![String::new(); headers.len()];
    for (name, value) in [
        ("VT_SUBDIA", "01"),
        ("VT_COMPRO", "000001"),
        ("VT_FECCOM", "2025-03-04"),
        ("VT_FECDOC", document_date),
        ("VT_TIPDOC", "01"),
        ("VT_SERDOC", "F001"),
        ("VT_NUMDOC", number),
        ("VT_CODMON", "MN"),
        ("VT_NOMBRE", "Cliente Demo"),
        ("VT_RUC", "20123456789"),
        ("VT_MNIMPOR", total),
        ("VT_MNAFEC", base),
        ("VT_MNIGV", igv),
        ("VT_MNTOTAL", total),
    ] {
        let index = headers.iter().position(|header| header == name).unwrap();
        row[index] = value.to_owned();
    }
    row
}

fn report(
    register: &Path,
    voucher_number: &str,
    datetime: &str,
    subjournal_summary: &str,
) -> Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ctregv15"])
        .arg(register)
        .args([
            "2025-03",
            "MN",
            "1",
            voucher_number,
            datetime,
            subjournal_summary,
            "Example Company",
        ])
        .output()
        .unwrap()
}

fn rows(output: &Output) -> (csv::StringRecord, Vec<csv::StringRecord>) {
    let mut reader = csv::Reader::from_reader(output.stdout.as_slice());
    let headers = reader.headers().unwrap().clone();
    (headers, reader.records().map(Result::unwrap).collect())
}

fn index(headers: &csv::StringRecord, name: &str) -> usize {
    headers.iter().position(|header| header == name).unwrap()
}

#[test]
fn applies_the_document_key_and_print_options_at_the_cli() {
    let register = fixture();
    let output = report(&register, "S", "S", "S");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let (headers, rows) = rows(&output);
    let kind = index(&headers, "record_type");
    let number = index(&headers, "document_number");
    let voucher = index(&headers, "voucher");
    let print_datetime = index(&headers, "print_datetime");
    let subtotal = index(&headers, "subjournal");
    let total = index(&headers, "total");
    let base = index(&headers, "taxable_base");
    let igv = index(&headers, "igv");

    assert_eq!(rows.len(), 5);
    assert_eq!(&rows[0][kind], "criteria");
    assert_eq!(&rows[1][number], "099");
    assert_eq!(&rows[2][number], "100");
    assert_eq!(&rows[1][voucher], "000001");
    assert!(rows[0][print_datetime].ends_with(" UTC"));
    assert_eq!(&rows[3][kind], "subjournal_total");
    assert_eq!(&rows[3][subtotal], "01");
    assert_eq!(&rows[3][base], "150.00");
    assert_eq!(&rows[3][igv], "27.00");
    assert_eq!(&rows[3][total], "177.00");
    assert_eq!(&rows[4][kind], "grand_total");
}

#[test]
fn hides_voucher_number_and_omits_optional_timestamp_and_summary() {
    let register = fixture();
    let output = report(&register, "N", "N", "N");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let (headers, rows) = rows(&output);
    let kind = index(&headers, "record_type");
    let voucher = index(&headers, "voucher");
    let print_datetime = index(&headers, "print_datetime");
    assert_eq!(rows.len(), 4);
    assert_eq!(&rows[0][kind], "criteria");
    assert_eq!(&rows[1][voucher], "");
    assert_eq!(&rows[0][print_datetime], "");
    assert_eq!(&rows[3][kind], "grand_total");
}

#[test]
fn renders_a_pdf_when_typst_is_installed() {
    if Command::new("typst").arg("--version").output().is_err() {
        return;
    }
    let register = fixture();
    let output = report(&register, "S", "N", "S");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let directory = register.parent().unwrap();
    let csv_path = directory.join("ctregv15.csv");
    let template = directory.join("ctregv15.typ");
    let pdf_path = directory.join("ctregv15.pdf");
    fs::write(&csv_path, output.stdout).unwrap();
    fs::copy(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("reports/ctregv15.typ"),
        &template,
    )
    .unwrap();
    let rendered = Command::new("typst")
        .args(["compile", "--root", ".", "--input"])
        .arg(format!(
            "data={}",
            csv_path.file_name().unwrap().to_string_lossy()
        ))
        .arg(template.file_name().unwrap())
        .arg(pdf_path.file_name().unwrap())
        .current_dir(directory)
        .output()
        .unwrap();
    assert!(
        rendered.status.success(),
        "{}",
        String::from_utf8_lossy(&rendered.stderr)
    );
    assert!(fs::read(pdf_path).unwrap().starts_with(b"%PDF-"));
}
