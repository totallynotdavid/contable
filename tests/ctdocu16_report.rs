use std::{
    fs,
    path::Path,
    process::{Command, Output},
};

#[path = "support/ctdocu_fixture.rs"]
mod fixture;
use fixture::{Fixture, fixture};

fn run(fixture: &Fixture) -> Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ctdocu16"])
        .arg(&fixture.states)
        .arg(&fixture.journal)
        .arg(&fixture.accounts)
        .args([
            "2024-01-31",
            "120101",
            "120101",
            "pendientes-y-cancelados",
            "-",
        ])
        .arg(&fixture.annexes)
        .arg(&fixture.document_types)
        .output()
        .unwrap()
}

#[test]
fn emits_and_renders_bimonetary_anexo_document_report() {
    if !typst_tools_available("typst", &["--version"])
        || !typst_tools_available("pdftotext", &["-v"])
    {
        eprintln!("skipping Typst report check: typst and pdftotext are required");
        return;
    }
    let fixture = fixture();
    let output = run(&fixture);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let csv = String::from_utf8(output.stdout.clone()).unwrap();
    let mut reader = csv::Reader::from_reader(csv.as_bytes());
    let headers = reader.headers().unwrap().clone();
    let report_code = headers
        .iter()
        .position(|value| value == "report_code")
        .unwrap();
    let record_type = headers
        .iter()
        .position(|value| value == "record_type")
        .unwrap();
    let number = headers
        .iter()
        .position(|value| value == "document_number")
        .unwrap();
    let reference_annex = headers
        .iter()
        .position(|value| value == "reference_annex")
        .unwrap();
    let mn_balance = headers
        .iter()
        .position(|value| value == "mn_balance")
        .unwrap();
    let us_balance = headers
        .iter()
        .position(|value| value == "us_balance")
        .unwrap();
    let details = reader
        .records()
        .collect::<Result<Vec<_>, _>>()
        .unwrap()
        .into_iter()
        .filter(|row| &row[record_type] == "detail")
        .collect::<Vec<_>>();
    let invoice = details.iter().find(|row| &row[number] == "INV-1").unwrap();
    assert_eq!(&invoice[report_code], "CTDOCU16");
    assert_eq!(&invoice[reference_annex], "A2");
    assert_eq!(&invoice[mn_balance], "0.00");
    assert_eq!(&invoice[us_balance], "25.00");

    let data = fixture.directory.join("ctdocu16.csv");
    let pdf = fixture.directory.join("ctdocu16.pdf");
    fs::write(&data, output.stdout).unwrap();
    let result = Command::new("typst")
        .args(["compile", "--root", "/", "--input"])
        .arg(format!("data={}", data.display()))
        .arg(format!(
            "{}/reports/ctdocu16.typ",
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
    let text = extract_pdf_text(&pdf);
    for expected in ["CTDOCU16", "INV-1", "A2", "MN Debe", "US Debe"] {
        assert!(text.contains(expected), "missing {expected:?}: {text}");
    }
    fs::remove_dir_all(fixture.directory).unwrap();
}

fn typst_tools_available(tool: &str, args: &[&str]) -> bool {
    Command::new(tool)
        .args(args)
        .output()
        .is_ok_and(|result| result.status.success())
}

fn extract_pdf_text(pdf: &Path) -> String {
    let output = Command::new("pdftotext")
        .args(["-layout"])
        .arg(pdf)
        .arg("-")
        .output()
        .unwrap();
    assert!(output.status.success());
    String::from_utf8(output.stdout).unwrap()
}
