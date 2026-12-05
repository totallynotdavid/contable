use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    time::{SystemTime, UNIX_EPOCH},
};

const ENTRIES: &str = concat!(
    "bank,date,subjournal,voucher,sequence,account,currency,side,document_type,document_number,document_date,description,amount,status\n",
    "011,2025-01-31,90,010001,0001,10401,MN,H,CH,1234,2025-01-30,Cheque inicial,50.00,P\n",
    "022,2025-02-28,90,020001,0001,10401,MN,H,ND,AB-1,2025-02-27,Nota de cargo,10.00,P\n",
    "033,2025-01-31,90,010002,0001,10402,US,D,EN,DEP-9,2025-01-31,Abono,25.00,P\n",
);

fn workdir() -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "contable-carga-inicial-report-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&dir).unwrap();
    dir
}

fn report(
    entries: &Path,
    bank_start: &str,
    bank_end: &str,
    date_start: &str,
    date_end: &str,
) -> Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args([
            "conciliacion",
            "reporte-documentos",
            "carga-inicial",
            entries.to_str().unwrap(),
            bank_start,
            bank_end,
            date_start,
            date_end,
        ])
        .output()
        .unwrap()
}

fn available(tool: &str, args: &[&str]) -> bool {
    Command::new(tool)
        .args(args)
        .output()
        .is_ok_and(|result| result.status.success())
}

#[test]
fn filters_initial_accounting_movements_by_bank_and_accounting_date() {
    let dir = workdir();
    let entries = dir.join("initial-entries.csv");
    fs::write(&entries, ENTRIES).unwrap();

    let result = report(&entries, "011", "011", "2025-01-01", "2025-01-31");
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert_eq!(
        String::from_utf8(result.stdout).unwrap(),
        concat!(
            "bank,date,subjournal,voucher,sequence,account,currency,side,document_type,document_number,document_date,description,amount,status\n",
            "011,2025-01-31,90,010001,0001,10401,MN,H,CH,1234,2025-01-30,Cheque inicial,50.00,P\n",
        )
    );

    let empty = report(&entries, "011", "011", "2024-01-01", "2024-01-31");
    assert!(
        empty.status.success(),
        "{}",
        String::from_utf8_lossy(&empty.stderr)
    );
    assert_eq!(
        String::from_utf8(empty.stdout).unwrap(),
        "bank,date,subjournal,voucher,sequence,account,currency,side,document_type,document_number,document_date,description,amount,status\n"
    );

    let reversed = report(&entries, "022", "011", "2025-01-01", "2025-01-31");
    assert!(!reversed.status.success());
    assert!(String::from_utf8_lossy(&reversed.stderr).contains("bank range"));
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn renders_initial_accounting_movement_csv_with_typst() {
    if !available("typst", &["--version"]) || !available("pdftotext", &["-v"]) {
        eprintln!("skipping PDF check: typst and pdftotext are required");
        return;
    }

    let dir = workdir();
    let entries = dir.join("initial-entries.csv");
    let report_csv = dir.join("initial-report.csv");
    let pdf = dir.join("initial-report.pdf");
    fs::write(&entries, ENTRIES).unwrap();
    let result = report(&entries, "011", "011", "2025-01-01", "2025-01-31");
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    fs::write(&report_csv, result.stdout).unwrap();

    let compile = Command::new("typst")
        .args([
            "compile",
            "--root",
            "/",
            "--input",
            &format!("data={}", report_csv.display()),
            "--input",
            "bank-start=011",
            "--input",
            "bank-end=011",
            "--input",
            "date-start=2025-01-01",
            "--input",
            "date-end=2025-01-31",
            concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/reports/carga-inicial-conciliacion.typ"
            ),
        ])
        .arg(&pdf)
        .output()
        .unwrap();
    assert!(
        compile.status.success(),
        "{}",
        String::from_utf8_lossy(&compile.stderr)
    );

    let text = Command::new("pdftotext")
        .args(["-layout"])
        .arg(&pdf)
        .arg("-")
        .output()
        .unwrap();
    assert!(text.status.success());
    let text = String::from_utf8(text.stdout).unwrap();
    for expected in [
        "Movimientos contables de carga inicial",
        "Bancos: 011 a 011",
        "Fecha contable: 2025-01-01 a 2025-01-31",
        "010001",
        "Cheque inicial",
        "50.00",
        "Pendiente",
    ] {
        assert!(text.contains(expected), "missing {expected:?} in {text}");
    }
    fs::remove_dir_all(dir).unwrap();
}
