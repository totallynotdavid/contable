use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    sync::atomic::{AtomicUsize, Ordering},
};

static NEXT_TEMP_DIR: AtomicUsize = AtomicUsize::new(0);

const CANDIDATE_HEADER: &str = "subjournal,account,account_name,balance_level,annex_type,annex,reference_annex,document_type,document_number,document_date,due_date,document_reference_2_type,document_reference_2_number,document_reference_2_date,original_currency,original_balance,other_currency,other_balance";

fn temp_dir() -> PathBuf {
    loop {
        let id = NEXT_TEMP_DIR.fetch_add(1, Ordering::Relaxed);
        let path =
            std::env::temp_dir().join(format!("contable-ctregu03-{}-{id}", std::process::id()));
        match fs::create_dir(&path) {
            Ok(()) => return path,
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => panic!("create {}: {error}", path.display()),
        }
    }
}

fn cli(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(args)
        .output()
        .unwrap()
}

fn rows(output: &Output) -> (csv::StringRecord, Vec<csv::StringRecord>) {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let mut reader = csv::Reader::from_reader(output.stdout.as_slice());
    let headers = reader.headers().unwrap().clone();
    let records = reader.records().map(Result::unwrap).collect();
    (headers, records)
}

fn candidates() -> String {
    format!(
        "{CANDIDATE_HEADER}\n\
         55,120101,Receivable account,3,C,C001,,FA,INV-01,2024-03-02,2024-04-01,NA,ALT-1,2024-03-03,MN,0.00,US,10.00\n\
         55,120102,Payable account,3,P,P001,,ND,INV-02,2024-03-04,,,,,US,0.00,MN,-5.00\n"
    )
}

fn field<'a>(headers: &csv::StringRecord, row: &'a csv::StringRecord, name: &str) -> &'a str {
    row.get(headers.iter().position(|header| header == name).unwrap())
        .unwrap()
}

fn compile_report(data: &Path, pdf: &Path, line_spacing: &str, detailed: &str) -> Output {
    Command::new("typst")
        .args(["compile", "--root", "/", "--input"])
        .arg(format!("data={}", data.display()))
        .args(["--input", "month=2024-03", "--input"])
        .arg(format!("line-spacing={line_spacing}"))
        .args(["--input"])
        .arg(format!("detailed={detailed}"))
        .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("reports/ctregu03.typ"))
        .arg(pdf)
        .output()
        .unwrap()
}

fn pdf_text(pdf: &Path) -> String {
    let output = Command::new("pdftotext")
        .args(["-layout"])
        .arg(pdf)
        .arg("-")
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap()
}

#[test]
fn ctregu03_emits_selected_detail_and_document_totals_through_the_legacy_route() {
    let dir = temp_dir();
    let candidate_path = dir.join("candidates.csv");
    fs::write(&candidate_path, candidates()).unwrap();
    let voucher_dir = dir.join("vouchers");
    fs::create_dir(&voucher_dir).unwrap();
    let us_voucher = voucher_dir.join("030001-us.csv");
    let mn_voucher = voucher_dir.join("030002-mn.csv");
    let voucher_header = "date,subjournal,voucher,account,side,mn_amount,us_amount,annex,reference_annex,document_type,document_number,document_date,due_date,document_reference_2_type,document_reference_2_number,document_reference_2_date,sequence,memo\n";
    fs::write(
        &us_voucher,
        format!(
            "{voucher_header}2024-03-31,55,030001,120101,H,,10.00,C001,,FA,INV-01,2024-03-02,2024-04-01,NA,ALT-1,2024-03-03,000001,Regularizacion USD\n"
        ),
    )
    .unwrap();
    fs::write(
        &mn_voucher,
        format!(
            "{voucher_header}2024-03-31,55,030002,120102,D,5.00,,P001,,ND,INV-02,2024-03-04,,,,,000002,Regularizacion MN\n"
        ),
    )
    .unwrap();
    let candidates_before = fs::read(&candidate_path).unwrap();
    let us_before = fs::read(&us_voucher).unwrap();
    let mn_before = fs::read(&mn_voucher).unwrap();

    let detailed_output = cli(&[
        "ctregu03",
        "emitir",
        candidate_path.to_str().unwrap(),
        voucher_dir.to_str().unwrap(),
        "2024-03",
        "120100",
        "120199",
        "2",
        "S",
    ]);
    let (headers, records) = rows(&detailed_output);
    assert_eq!(records.len(), 6);
    assert_eq!(field(&headers, &records[0], "record_type"), "criteria");
    assert_eq!(field(&headers, &records[0], "parity"), "partial");
    assert_eq!(field(&headers, &records[0], "line_spacing"), "2");
    assert_eq!(field(&headers, &records[0], "detailed"), "S");
    assert_eq!(field(&headers, &records[0], "account_start"), "120100");
    assert_eq!(field(&headers, &records[0], "account_end"), "120199");
    assert_eq!(field(&headers, &records[1], "record_type"), "detail");
    assert_eq!(field(&headers, &records[1], "account"), "120101");
    assert_eq!(field(&headers, &records[1], "annex"), "C001");
    assert_eq!(field(&headers, &records[1], "document_number"), "INV-01");
    assert_eq!(field(&headers, &records[1], "voucher"), "030001");
    assert_eq!(field(&headers, &records[1], "sequence"), "000001");
    assert_eq!(field(&headers, &records[1], "us_credit"), "10.00");
    assert_eq!(field(&headers, &records[2], "record_type"), "detail");
    assert_eq!(field(&headers, &records[2], "account"), "120102");
    assert_eq!(field(&headers, &records[2], "document_number"), "INV-02");
    assert_eq!(field(&headers, &records[2], "voucher"), "030002");
    assert_eq!(field(&headers, &records[2], "mn_debit"), "5.00");
    assert_eq!(field(&headers, &records[5], "record_type"), "grand_total");
    assert_eq!(field(&headers, &records[5], "mn_debit"), "5.00");
    assert_eq!(field(&headers, &records[5], "us_credit"), "10.00");
    assert_eq!(field(&headers, &records[5], "mn_credit"), "0.00");
    assert_eq!(field(&headers, &records[5], "us_debit"), "0.00");

    let report_path = dir.join("ctregu03.csv");
    let pdf_path = dir.join("ctregu03.pdf");
    fs::write(&report_path, &detailed_output.stdout).unwrap();
    let rendered = compile_report(&report_path, &pdf_path, "2", "S");
    assert!(
        rendered.status.success(),
        "{}",
        String::from_utf8_lossy(&rendered.stderr)
    );
    let text = pdf_text(&pdf_path);
    for expected in [
        "Paridad parcial",
        "120101",
        "INV-01",
        "120102",
        "INV-02",
        "Regularizacion USD",
        "Regularizacion MN",
        "Total general",
        "10.00",
        "5.00",
    ] {
        assert!(text.contains(expected), "missing {expected:?} in {text}");
    }

    let summary_output = cli(&[
        "ctregu03",
        "emitir",
        candidate_path.to_str().unwrap(),
        voucher_dir.to_str().unwrap(),
        "2024-03",
        "120100",
        "120199",
        "1",
        "N",
    ]);
    let (summary_headers, summary_rows) = rows(&summary_output);
    assert_eq!(
        field(&summary_headers, &summary_rows[0], "line_spacing"),
        "1"
    );
    assert_eq!(field(&summary_headers, &summary_rows[0], "detailed"), "N");
    assert_eq!(
        field(&summary_headers, &summary_rows[1], "record_type"),
        "document"
    );
    assert_eq!(field(&summary_headers, &summary_rows[1], "sequence"), "");
    assert_eq!(
        field(&summary_headers, &summary_rows[5], "record_type"),
        "grand_total"
    );

    assert_eq!(fs::read(&candidate_path).unwrap(), candidates_before);
    assert_eq!(fs::read(&us_voucher).unwrap(), us_before);
    assert_eq!(fs::read(&mn_voucher).unwrap(), mn_before);
}
