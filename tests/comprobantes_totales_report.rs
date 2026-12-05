use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
    time::{SystemTime, UNIX_EPOCH},
};

const STATES: &str = concat!(
    "date,subjournal,voucher,status,finalized_hash\n",
    "2025-01-02,01,000001,P,\n",
    "2025-01-03,01,000002,P,\n",
    "2025-01-04,02,000001,P,\n",
);
const JOURNAL: &str = concat!(
    "date,subjournal,voucher,currency,account,side,amount\n",
    "2025-01-02,01,000001,MN,101,D,10.00\n",
    "2025-01-02,01,000001,MN,201,H,10.00\n",
    "2025-01-02,01,000001,MN,301,D,5.00\n",
    "2025-01-03,01,000002,MN,101,D,20.00\n",
);

fn available(tool: &str, args: &[&str]) -> bool {
    Command::new(tool)
        .args(args)
        .output()
        .is_ok_and(|result| result.status.success())
}

fn workdir() -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "contable-comprobantes-totales-report-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&dir).unwrap();
    dir
}

fn compile(data: &std::path::Path, pdf: &std::path::Path) -> Output {
    Command::new("typst")
        .args(["compile", "--root", "/", "--input"])
        .arg(format!("data={}", data.display()))
        .arg(format!(
            "{}/reports/reporte-totales-comprobantes.typ",
            env!("CARGO_MANIFEST_DIR")
        ))
        .arg(pdf)
        .output()
        .unwrap()
}

fn pdf_text(pdf: &std::path::Path) -> String {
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
fn renders_voucher_and_line_counts_and_accepts_empty_input() {
    if !available("typst", &["--version"]) {
        eprintln!("skipping PDF check: typst is not installed");
        return;
    }

    let dir = workdir();
    let states = dir.join("states.csv");
    let journal = dir.join("journal.csv");
    let data = dir.join("voucher-totals.csv");
    let pdf = dir.join("voucher-totals.pdf");
    fs::write(&states, STATES).unwrap();
    fs::write(&journal, JOURNAL).unwrap();

    let result = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["comprobantes", "totales"])
        .arg(&states)
        .arg(&journal)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert_eq!(
        String::from_utf8(result.stdout.clone()).unwrap(),
        concat!(
            "subjournal,voucher_count,line_count\n",
            "01,2,4\n",
            "02,1,0\n",
        )
    );
    fs::write(&data, result.stdout).unwrap();

    let compiled = compile(&data, &pdf);
    assert!(
        compiled.status.success(),
        "{}",
        String::from_utf8_lossy(&compiled.stderr)
    );
    if available("pdftotext", &["-v"]) {
        let text = pdf_text(&pdf);
        for expected in [
            "Totales por comprobante",
            "Comprobantes",
            "Registros",
            "01",
            "02",
            "Total",
        ] {
            assert!(text.contains(expected), "missing {expected:?} in {text}");
        }
        assert!(
            text.lines()
                .any(|line| { line.split_whitespace().collect::<Vec<_>>() == ["Total", "3", "4"] })
        );
    }

    fs::write(&data, "subjournal,voucher_count,line_count\n").unwrap();
    let empty = compile(&data, &pdf);
    assert!(
        empty.status.success(),
        "{}",
        String::from_utf8_lossy(&empty.stderr)
    );
    if available("pdftotext", &["-v"]) {
        assert!(pdf_text(&pdf).contains("No hay comprobantes registrados"));
    }

    fs::write(&data, "subjournal,voucher_count,line_count\n01,invalid,3\n").unwrap();
    let invalid = compile(&data, &pdf);
    assert!(!invalid.status.success());
    assert!(String::from_utf8_lossy(&invalid.stderr).contains("Invalid voucher count"));
    fs::remove_dir_all(dir).unwrap();
}
