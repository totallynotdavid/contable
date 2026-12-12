use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    time::{SystemTime, UNIX_EPOCH},
};

fn available(tool: &str, args: &[&str]) -> bool {
    Command::new(tool)
        .args(args)
        .output()
        .is_ok_and(|result| result.status.success())
}

fn workdir() -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "contable-documentos-report-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&dir).unwrap();
    dir
}

fn compile(template: &str, data: &Path, cutoff: &str, pdf: &Path) -> Output {
    Command::new("typst")
        .args(["compile", "--root", "/", "--input"])
        .arg(format!("data={}", data.display()))
        .arg("--input")
        .arg(format!("cutoff={cutoff}"))
        .arg(format!(
            "{}/reports/{template}.typ",
            env!("CARGO_MANIFEST_DIR")
        ))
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
    assert!(output.status.success());
    String::from_utf8(output.stdout).unwrap()
}

#[test]
fn renders_document_and_annex_csv_reports() {
    if !available("typst", &["--version"]) {
        eprintln!("skipping PDF check: typst is not installed");
        return;
    }
    if !available("pdftotext", &["-v"]) {
        eprintln!("skipping PDF check: pdftotext is not installed");
        return;
    }

    let dir = workdir();
    let documents = dir.join("pending.csv");
    let document_pdf = dir.join("pending.pdf");
    fs::write(
        &documents,
        concat!(
            "account,name,annex_type,annex,reference_annex,document_type,document_number,",
            "document_date,due_date,document_reference_2_type,document_reference_2_number,",
            "document_reference_2_date,mn_debit,mn_credit,mn_balance,us_debit,us_credit,",
            "us_balance,status\n",
            "120101,Receivables,C,A2,,FA,INV-2,2024-01-20,2024-03-20,,,,50.00,0.00,50.00,",
            "10.50,0.00,10.50,pending\n",
            "120101,Receivables,C,A1,,FA,INV-1,2024-01-10,2024-02-10,,,,100.00,100.00,",
            "0.00,0.00,0.00,0.00,cancelled\n",
        ),
    )
    .unwrap();
    let result = compile(
        "documentos-pendientes",
        &documents,
        "2024-03-31",
        &document_pdf,
    );
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let text = pdf_text(&document_pdf);
    for expected in [
        "Documentos pendientes",
        "Fecha de saldo: 2024-03-31",
        "Receivables",
        "INV-1",
        "INV-2",
        "Pendiente",
        "Cancelado",
        "MN Debe",
        "US Debe",
        "10.50",
        "100.00",
    ] {
        assert!(text.contains(expected), "missing {expected:?} in {text}");
    }

    let annexes = dir.join("annex-balances.csv");
    let annex_pdf = dir.join("annex-balances.pdf");
    fs::write(
        &annexes,
        concat!(
            "account,name,annex_type,annex,currency,debit,credit,balance\n",
            "120101,Receivables,C,A2,US,10.50,0.00,10.50\n",
        ),
    )
    .unwrap();
    let result = compile("saldo-anexo", &annexes, "2024-03-31", &annex_pdf);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let text = pdf_text(&annex_pdf);
    for expected in [
        "Saldo por anexo-cuenta",
        "Fecha de saldo: 2024-03-31",
        "Receivables",
        "A2",
        "US",
        "10.50",
    ] {
        assert!(text.contains(expected), "missing {expected:?} in {text}");
    }

    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn renders_an_empty_report_and_rejects_a_malformed_cutoff() {
    if !available("typst", &["--version"]) {
        eprintln!("skipping PDF check: typst is not installed");
        return;
    }

    let dir = workdir();
    let pending = dir.join("pending.csv");
    let pending_pdf = dir.join("pending.pdf");
    fs::write(
        &pending,
        "account,name,annex_type,annex,reference_annex,document_type,document_number,document_date,due_date,document_reference_2_type,document_reference_2_number,document_reference_2_date,mn_debit,mn_credit,mn_balance,us_debit,us_credit,us_balance,status\n",
    )
    .unwrap();
    let result = compile(
        "documentos-pendientes",
        &pending,
        "2024-03-31",
        &pending_pdf,
    );
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    if available("pdftotext", &["-v"]) {
        assert!(pdf_text(&pending_pdf).contains("No hay documentos"));
    }

    let annexes = dir.join("annex-balances.csv");
    let annex_pdf = dir.join("annex-balances.pdf");
    fs::write(
        &annexes,
        "account,name,annex_type,annex,currency,debit,credit,balance\n",
    )
    .unwrap();
    let result = compile("saldo-anexo", &annexes, "2024-03-31", &annex_pdf);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    if available("pdftotext", &["-v"]) {
        assert!(pdf_text(&annex_pdf).contains("No hay anexos"));
    }

    let malformed = compile("documentos-pendientes", &pending, "2024-3-31", &pending_pdf);
    assert!(!malformed.status.success());
    assert!(String::from_utf8_lossy(&malformed.stderr).contains("Invalid cutoff date"));
    fs::remove_dir_all(dir).unwrap();
}
