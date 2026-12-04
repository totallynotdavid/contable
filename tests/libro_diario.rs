use std::{
    fs,
    path::Path,
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

fn missing_tool() -> Option<&'static str> {
    if Command::new("typst").arg("--version").output().is_err() {
        return Some("typst is not installed");
    }
    if Command::new("pdftotext").arg("-v").output().is_err() {
        return Some("pdftotext is not installed");
    }
    None
}

fn compile(data: &Path, pdf: &Path) -> std::process::Output {
    Command::new("typst")
        .args(["compile", "--root", "/", "--input"])
        .arg(format!("data={}", data.display()))
        .arg(format!(
            "{}/reports/libro-diario.typ",
            env!("CARGO_MANIFEST_DIR")
        ))
        .arg(pdf)
        .output()
        .unwrap()
}

fn temp_dir(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "contable-{name}-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&dir).unwrap();
    dir
}

#[test]
fn renders_journal_rows_ordered_by_date() {
    if let Some(reason) = missing_tool() {
        eprintln!("skipping PDF check: {reason}");
        return;
    }
    let dir = temp_dir("libro-diario");
    let journal = dir.join("journal.csv");
    let pdf = dir.join("libro.pdf");
    fs::write(
        &journal,
        "date,subjournal,voucher,currency,account,side,amount\n\"2024-03-02\",01,000002,PEN,101,+,25.00\n2024-03-02,\"01\",000002,PEN,201,-,25.00\n2024-03-01,02,000001,US,201,H,10.00\n2024-03-01,02,000001,US,101,D,10.00\n",
    )
    .unwrap();
    let result = compile(&journal, &pdf);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let text = Command::new("pdftotext")
        .arg("-layout")
        .arg(&pdf)
        .arg("-")
        .output()
        .unwrap();
    assert!(text.status.success());
    let text = String::from_utf8(text.stdout).unwrap();
    assert!(text.contains("000001") && text.contains("000002"));
    assert!(text.contains("10.00") && text.contains("25.00"));
    let words: Vec<&str> = text.split_whitespace().collect();
    for side in ["D", "H", "+", "-"] {
        assert!(words.contains(&side), "missing side {side} in {text}");
    }
    let march_first = text.find("2024-03-01").unwrap();
    let march_second = text.find("2024-03-02").unwrap();
    assert!(march_first < march_second);
    let first_day = &text[march_first..march_second];
    assert!(first_day.find("201").unwrap() < first_day.find("101").unwrap());
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn rejects_malformed_journal() {
    if let Some(reason) = missing_tool() {
        eprintln!("skipping PDF check: {reason}");
        return;
    }
    let dir = temp_dir("libro-diario-bad");
    let journal = dir.join("journal.csv");
    let pdf = dir.join("libro.pdf");
    fs::write(
        &journal,
        "date,subjournal,voucher,currency,account,side\n2024-03-01,01,000001,PEN,101,D\n",
    )
    .unwrap();
    let missing_column = compile(&journal, &pdf);
    assert!(!missing_column.status.success());
    fs::write(
        &journal,
        "date,subjournal,voucher,currency,account,side,amount\n2024-03-01,01,000001,PEN,101,D\n",
    )
    .unwrap();
    let short_row = compile(&journal, &pdf);
    assert!(!short_row.status.success());
    fs::remove_dir_all(dir).unwrap();
}
