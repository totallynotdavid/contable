use std::{
    fs,
    path::Path,
    process::{Command, Output},
};

#[path = "support/ctdocu_fixture.rs"]
mod fixture;
use fixture::{Fixture, fixture};

fn run(
    fixture: &Fixture,
    selection: &str,
    annex_type: &str,
    annex_start: &str,
    annex_end: &str,
) -> Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ctdocu03"])
        .arg(&fixture.states)
        .arg(&fixture.journal)
        .arg(&fixture.accounts)
        .args([
            "2024-01-31",
            "120101",
            "421101",
            selection,
            annex_type,
            annex_start,
            annex_end,
            "-",
        ])
        .arg(&fixture.annexes)
        .arg(&fixture.document_types)
        .output()
        .unwrap()
}

fn records(output: &Output) -> (csv::StringRecord, Vec<csv::StringRecord>) {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let text = String::from_utf8(output.stdout.clone()).unwrap();
    let mut reader = csv::Reader::from_reader(text.as_bytes());
    let headings = reader.headers().unwrap().clone();
    let rows = reader.records().collect::<Result<Vec<_>, _>>().unwrap();
    (headings, rows)
}

fn column(headings: &csv::StringRecord, name: &str) -> usize {
    headings.iter().position(|value| value == name).unwrap()
}

#[test]
fn filters_by_annex_type_and_inclusive_account_and_annex_ranges() {
    let fixture = fixture();
    let customers = run(&fixture, "pendientes-y-cancelados", "C", "A1", "A1");
    let (headings, rows) = records(&customers);
    let record_type = column(&headings, "record_type");
    let details: Vec<_> = rows
        .iter()
        .filter(|row| &row[record_type] == "detail")
        .collect();
    assert_eq!(details.len(), 4);
    assert!(
        details
            .iter()
            .all(|row| &row[column(&headings, "annex_type")] == "C")
    );
    assert!(
        details
            .iter()
            .all(|row| &row[column(&headings, "annex")] == "A1")
    );
    assert!(
        !String::from_utf8(customers.stdout)
            .unwrap()
            .contains("BILL-1")
    );
    assert_eq!(&rows[0][column(&headings, "report_code")], "CTDOCU03");
    assert_eq!(&rows[0][column(&headings, "annex_type_filter")], "C");
    assert_eq!(&rows[0][column(&headings, "annex_start")], "A1");
    assert_eq!(&rows[0][column(&headings, "annex_end")], "A1");

    let vendors = run(&fixture, "pendientes-contable", "P", "P1", "P1");
    let (headings, rows) = records(&vendors);
    let record_type = column(&headings, "record_type");
    let details: Vec<_> = rows
        .iter()
        .filter(|row| &row[record_type] == "detail")
        .collect();
    assert_eq!(details.len(), 1);
    assert_eq!(&details[0][column(&headings, "annex_type")], "P");
    assert_eq!(&details[0][column(&headings, "annex")], "P1");
    assert_eq!(&details[0][column(&headings, "document_number")], "BILL-1");
    fs::remove_dir_all(fixture.directory).unwrap();
}

#[test]
fn compiles_typst_report_for_annex_document_selection() {
    if !available("typst", &["--version"]) || !available("pdftotext", &["-v"]) {
        eprintln!("skipping Typst report check: typst and pdftotext are required");
        return;
    }
    let fixture = fixture();
    let output = run(&fixture, "pendientes-contable", "P", "P1", "P1");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let data = fixture.directory.join("ctdocu03.csv");
    let pdf = fixture.directory.join("ctdocu03.pdf");
    fs::write(&data, output.stdout).unwrap();
    let result = Command::new("typst")
        .args(["compile", "--root", "/", "--input"])
        .arg(format!("data={}", data.display()))
        .arg(format!(
            "{}/reports/ctdocu03.typ",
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
        "Reporte Documentos Analítico · CTDOCU03",
        "Tipo de anexo: P",
        "P1–P1",
        "BILL-1",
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
