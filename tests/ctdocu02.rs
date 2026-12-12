use std::{
    fs,
    path::Path,
    process::{Command, Output},
};

#[path = "support/ctdocu_fixture.rs"]
mod fixture;
use fixture::{Fixture, fixture};

fn run(fixture: &Fixture, selection: &str, reference_annex: &str) -> Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ctdocu02"])
        .arg(&fixture.states)
        .arg(&fixture.journal)
        .arg(&fixture.accounts)
        .args([
            "2024-01-31",
            "120101",
            "120101",
            selection,
            reference_annex,
            "-",
        ])
        .arg(&fixture.annexes)
        .arg(&fixture.document_types)
        .output()
        .unwrap()
}

fn records(output: &Output) -> (StringRecordSet, Vec<csv::StringRecord>) {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let text = String::from_utf8(output.stdout.clone()).unwrap();
    let mut reader = csv::Reader::from_reader(text.as_bytes());
    let headers = StringRecordSet(reader.headers().unwrap().clone());
    let rows = reader.records().collect::<Result<Vec<_>, _>>().unwrap();
    (headers, rows)
}

struct StringRecordSet(csv::StringRecord);

impl StringRecordSet {
    fn column(&self, name: &str) -> usize {
        self.0.iter().position(|value| value == name).unwrap()
    }
}

#[test]
fn selects_pending_regularized_and_cancelled_documents_and_reports_bimonetary_totals() {
    let fixture = fixture();

    let output = run(&fixture, "pendientes-contable", "N");
    let (headers, rows) = records(&output);
    let kind = headers.column("record_type");
    let number = headers.column("document_number");
    let details: Vec<_> = rows.iter().filter(|row| &row[kind] == "detail").collect();
    assert_eq!(details.len(), 3);
    assert_eq!(&details[0][number], "INV-1");
    assert_eq!(&details[1][number], "INV-3");
    assert_eq!(&details[2][number], "INV-4");
    assert!(
        details
            .iter()
            .all(|row| row[headers.column("reference_annex")].is_empty())
    );
    let multi_currency = details[0];
    assert_eq!(&multi_currency[headers.column("mn_debit")], "100.00");
    assert_eq!(&multi_currency[headers.column("mn_credit")], "100.00");
    assert_eq!(&multi_currency[headers.column("mn_balance")], "0.00");
    assert_eq!(&multi_currency[headers.column("us_debit")], "25.00");
    assert_eq!(&multi_currency[headers.column("us_balance")], "25.00");
    assert_eq!(&multi_currency[headers.column("status")], "pending");
    assert_eq!(
        &multi_currency[headers.column("mn_provision_date")],
        "2024-01-10"
    );
    assert_eq!(
        &multi_currency[headers.column("mn_cancellation_date")],
        "2024-01-20"
    );
    assert_eq!(
        &multi_currency[headers.column("us_provision_date")],
        "2024-01-21"
    );
    assert_eq!(&multi_currency[headers.column("us_cancellation_date")], "");

    let output = run(&fixture, "pendientes-regularizar", "S");
    let (headers, rows) = records(&output);
    let kind = headers.column("record_type");
    let number = headers.column("document_number");
    let details: Vec<_> = rows.iter().filter(|row| &row[kind] == "detail").collect();
    assert_eq!(details.len(), 1);
    assert_eq!(&details[0][number], "INV-1");
    assert_eq!(&details[0][headers.column("reference_annex")], "A2");
    assert_eq!(
        &details[0][headers.column("mn_provision_date")],
        "2024-01-10"
    );
    assert_eq!(
        &details[0][headers.column("mn_cancellation_date")],
        "2024-01-20"
    );

    let output = run(&fixture, "pendientes", "N");
    let (headers, rows) = records(&output);
    let kind = headers.column("record_type");
    let number = headers.column("document_number");
    let details: Vec<_> = rows.iter().filter(|row| &row[kind] == "detail").collect();
    assert_eq!(
        details.iter().map(|row| &row[number]).collect::<Vec<_>>(),
        ["INV-1", "INV-3", "INV-4"]
    );

    let output = run(&fixture, "pendientes-y-cancelados", "N");
    let (headers, rows) = records(&output);
    let kind = headers.column("record_type");
    let status = headers.column("status");
    let number = headers.column("document_number");
    let details: Vec<_> = rows.iter().filter(|row| &row[kind] == "detail").collect();
    assert_eq!(details.len(), 4);
    assert!(
        details
            .iter()
            .any(|row| &row[number] == "INV-2" && &row[status] == "cancelled")
    );
    let totals: Vec<_> = rows
        .iter()
        .filter(|row| &row[kind] == "grand_total")
        .collect();
    assert_eq!(totals.len(), 1);
    assert_eq!(&totals[0][headers.column("mn_debit")], "180.00");
    assert_eq!(&totals[0][headers.column("mn_credit")], "150.00");
    assert_eq!(&totals[0][headers.column("mn_balance")], "30.00");
    assert_eq!(&totals[0][headers.column("us_debit")], "35.00");
    assert_eq!(&totals[0][headers.column("us_credit")], "0.00");
    assert_eq!(&totals[0][headers.column("us_balance")], "35.00");
    assert_eq!(
        rows.iter()
            .filter(|row| &row[kind] == "annex_total")
            .count(),
        1
    );
    assert_eq!(
        rows.iter()
            .filter(|row| &row[kind] == "account_total")
            .count(),
        1
    );
    fs::remove_dir_all(fixture.directory).unwrap();
}

#[test]
fn compiles_analytical_documents_typst_report() {
    if !available("typst", &["--version"]) || !available("pdftotext", &["-v"]) {
        eprintln!("skipping Typst report check: typst and pdftotext are required");
        return;
    }
    let fixture = fixture();
    let output = run(&fixture, "pendientes-y-cancelados", "S");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let data = fixture.directory.join("ctdocu02.csv");
    let pdf = fixture.directory.join("ctdocu02.pdf");
    fs::write(&data, output.stdout).unwrap();
    let result = Command::new("typst")
        .args(["compile", "--root", "/", "--input"])
        .arg(format!("data={}", data.display()))
        .arg(format!(
            "{}/reports/ctdocu02.typ",
            env!("CARGO_MANIFEST_DIR")
        ))
        .arg(&pdf)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let text = pdf_text(&pdf);
    for expected in [
        "Reporte Documentos Analítico · CTDOCU02",
        "Pendientes y cancelados",
        "INV-1",
        "A2",
        "MN Debe",
        "US Debe",
        "Paridad parcial",
    ] {
        assert!(text.contains(expected), "missing {expected:?}: {text}");
    }
    fs::remove_dir_all(fixture.directory).unwrap();
}

fn available(tool: &str, args: &[&str]) -> bool {
    Command::new(tool)
        .args(args)
        .output()
        .is_ok_and(|result| result.status.success())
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
