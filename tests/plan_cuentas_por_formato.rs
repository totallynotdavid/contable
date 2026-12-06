use std::{
    fs,
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

fn temp_dir() -> std::path::PathBuf {
    std::env::temp_dir().join(format!(
        "contable-chart-by-format-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ))
}

fn emit(
    accounts: &std::path::Path,
    formats: &std::path::Path,
    table: &str,
    detail: &str,
) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["plan-cuentas", "por-formato"])
        .arg(accounts)
        .arg(formats)
        .args([table, detail])
        .output()
        .unwrap()
}

fn render(data: &std::path::Path, pdf: &std::path::Path, table: &str, detail: &str) -> String {
    let result = Command::new("typst")
        .args(["compile", "--root", "/", "--input"])
        .arg(format!("data={}", data.display()))
        .args(["--input"])
        .arg(format!("table={table}"))
        .args(["--input"])
        .arg(format!("detail={detail}"))
        .arg(format!(
            "{}/reports/plan-cuentas-por-formato.typ",
            env!("CARGO_MANIFEST_DIR")
        ))
        .arg(pdf)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let extracted = Command::new("pdftotext")
        .arg(pdf)
        .arg("-")
        .output()
        .unwrap();
    assert!(extracted.status.success());
    String::from_utf8(extracted.stdout).unwrap()
}

#[test]
fn emits_summarized_and_complete_account_format_reports() {
    let dir = temp_dir();
    fs::create_dir(&dir).unwrap();
    let accounts = dir.join("accounts.csv");
    let formats = dir.join("formats.csv");
    let summarized = dir.join("summarized.csv");
    let complete = dir.join("complete.csv");
    let summary_pdf = dir.join("summary.pdf");
    let complete_pdf = dir.join("complete.pdf");
    fs::write(
        &accounts,
        concat!(
            "code,name,type,balance_sheet_format,alternate_costs_format,annex_type,requires_cost_center,balance_level,reference_annex_type,requires_document_reference,requires_due_date,requires_area,reference_currency,requires_document_reference_2,bank_reconciliation,inflation_adjustment,requires_payment_method,tax_rate_type,registration_mode,debit_destination,credit_destination\n",
            "200,Pasivo,P,2,,P,false,2,,S,N,N,MN,N,N,N,N,,,,\n",
            "100,Caja,A,1,,0,false,1,,N,N,N,MN,N,N,N,N,,,,\n",
            "601,Costo,G,,C1,,true,1,,N,N,N,,N,N,N,N,,M,,\n",
            "300,Sin formato,A,,,,false,1,,N,N,N,,N,N,N,N,,M,,\n",
        ),
    )
    .unwrap();
    fs::write(
        &formats,
        "table,code,name\n10,1,Activo\n10,2,Pasivo\n72,C1,Costo por rubro\n",
    )
    .unwrap();

    let summary = emit(&accounts, &formats, "10", "resumidos");
    assert!(
        summary.status.success(),
        "{}",
        String::from_utf8_lossy(&summary.stderr)
    );
    fs::write(&summarized, summary.stdout).unwrap();
    let mut rows = csv::Reader::from_path(&summarized).unwrap();
    let headers = rows.headers().unwrap().clone();
    assert!(headers.iter().any(|header| header == "annex_type"));
    assert!(
        headers
            .iter()
            .any(|header| header == "requires_cost_center")
    );
    let rows: Vec<_> = rows.records().map(Result::unwrap).collect();
    let code = headers.iter().position(|header| header == "code").unwrap();
    let format_name = headers
        .iter()
        .position(|header| header == "format_name")
        .unwrap();
    assert_eq!(&rows[0][code], "100");
    assert_eq!(&rows[0][format_name], "Activo");
    assert_eq!(&rows[1][code], "200");
    let rendered_summary = render(&summarized, &summary_pdf, "10", "resumidos");
    assert!(rendered_summary.contains("Caja") && rendered_summary.contains("Pasivo"));
    assert!(!rendered_summary.contains("Sin formato"));

    let full = emit(&accounts, &formats, "72", "completos");
    assert!(
        full.status.success(),
        "{}",
        String::from_utf8_lossy(&full.stderr)
    );
    fs::write(&complete, full.stdout).unwrap();
    let mut rows = csv::Reader::from_path(&complete).unwrap();
    let headers = rows.headers().unwrap().clone();
    assert!(
        headers
            .iter()
            .any(|header| header == "reference_annex_type")
    );
    assert!(headers.iter().any(|header| header == "debit_destination"));
    let row = rows.records().next().unwrap().unwrap();
    let code = headers.iter().position(|header| header == "code").unwrap();
    let rubric = headers
        .iter()
        .position(|header| header == "format_name")
        .unwrap();
    assert_eq!(&row[code], "601");
    assert_eq!(&row[rubric], "Costo por rubro");
    let rendered_complete = render(&complete, &complete_pdf, "72", "completos");
    assert!(rendered_complete.contains("Costo") && rendered_complete.contains("Área"));

    fs::remove_dir_all(dir).unwrap();
}
