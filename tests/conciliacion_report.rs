use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

static NEXT_TEMP_DIR: AtomicU64 = AtomicU64::new(0);

fn available(tool: &str, args: &[&str]) -> bool {
    Command::new(tool)
        .args(args)
        .output()
        .is_ok_and(|result| result.status.success())
}

fn workdir() -> PathBuf {
    loop {
        let dir = std::env::temp_dir().join(format!(
            "contable-reconciliation-report-{}-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos(),
            NEXT_TEMP_DIR.fetch_add(1, Ordering::Relaxed)
        ));
        match fs::create_dir(&dir) {
            Ok(()) => return dir,
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => panic!("cannot create fixture directory {}: {error}", dir.display()),
        }
    }
}

fn compile(data: &Path, bank: &str, statement: &str, pdf: &Path) -> Output {
    Command::new("typst")
        .args(["compile", "--root", "/", "--input"])
        .arg(format!("data={}", data.display()))
        .arg("--input")
        .arg(format!("bank={bank}"))
        .arg("--input")
        .arg(format!("statement={statement}"))
        .arg(format!(
            "{}/reports/conciliacion.typ",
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
fn renders_reconciled_and_pending_rows() {
    if !available("typst", &["--version"]) {
        eprintln!("skipping PDF check: typst is not installed");
        return;
    }

    let dir = workdir();
    let data = dir.join("reconciliation.csv");
    let pdf = dir.join("reconciliation.pdf");
    fs::write(
        &data,
        concat!(
            "bank,statement,row_type,statement_item,statement_date,statement_side,statement_document_type,statement_document_number,statement_amount,accounting_subjournal,accounting_voucher,accounting_sequence,accounting_date,accounting_side,accounting_document_type,accounting_document_number,accounting_document_date,accounting_amount,status,match_result,statement_situation\n",
            "011,000101,CONCILIADO,1,2025-01-12,D,EN,DEP-1,300.00,01,000003,0001,2025-01-16,D,EN,DEP-1,2025-01-12,300.00,CANCELADO,COINCIDE,P\n",
            "011,000101,ESTADO,2,2025-01-20,H,CH,1234,50.00,,,,,,,,,,PENDIENTE,AMBIGUO,P\n",
            "011,000101,ESTADO,3,2025-01-25,H,ND,AB-1,5.00,,,,,,,,,,PENDIENTE,REQUIERE_MANUAL,R\n",
            "011,000101,CONTABLE,,,,,,,01,000004,0001,2025-01-22,H,CH,9876,2025-01-21,75.00,PENDIENTE,SIN_COINCIDENCIA,\n",
        ),
    )
    .unwrap();
    let result = compile(&data, "011", "000101", &pdf);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    if available("pdftotext", &["-v"]) {
        let text = pdf_text(&pdf)
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        for expected in [
            "Conciliación bancaria",
            "Banco: 011",
            "000101",
            "DEP-1",
            "000003",
            "300.00",
            "Pendiente",
            "Ambiguo",
            "Sin coincidencia",
            "Requiere manual",
        ] {
            assert!(text.contains(expected), "missing {expected:?} in {text}");
        }
    }
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn renders_an_empty_statement_and_rejects_invalid_rows() {
    if !available("typst", &["--version"]) {
        eprintln!("skipping PDF check: typst is not installed");
        return;
    }

    let dir = workdir();
    let data = dir.join("reconciliation.csv");
    let pdf = dir.join("reconciliation.pdf");
    let headers = "bank,statement,row_type,statement_item,statement_date,statement_side,statement_document_type,statement_document_number,statement_amount,accounting_subjournal,accounting_voucher,accounting_sequence,accounting_date,accounting_side,accounting_document_type,accounting_document_number,accounting_document_date,accounting_amount,status,match_result,statement_situation\n";
    fs::write(&data, headers).unwrap();
    let empty = compile(&data, "011", "000101", &pdf);
    assert!(
        empty.status.success(),
        "{}",
        String::from_utf8_lossy(&empty.stderr)
    );
    if available("pdftotext", &["-v"]) {
        assert!(pdf_text(&pdf).contains("No hay movimientos"));
    }

    fs::write(
        &data,
        concat!(
            "bank,statement,row_type,statement_item,statement_date,statement_side,statement_document_type,statement_document_number,statement_amount,accounting_subjournal,accounting_voucher,accounting_sequence,accounting_date,accounting_side,accounting_document_type,accounting_document_number,accounting_document_date,accounting_amount,status,match_result,statement_situation\n",
            "011,000101,ESTADO,2,2025-01-20,H,CH,1234,not-money,,,,,,,,,,PENDIENTE,SIN_COINCIDENCIA,P\n",
        ),
    )
    .unwrap();
    let malformed = compile(&data, "011", "000101", &pdf);
    assert!(!malformed.status.success());
    assert!(String::from_utf8_lossy(&malformed.stderr).contains("Invalid amount"));
    fs::remove_dir_all(dir).unwrap();
}
