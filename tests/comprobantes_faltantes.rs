use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
    time::{SystemTime, UNIX_EPOCH},
};

const STATES: &str = concat!(
    "date,subjournal,voucher,status,finalized_hash\n",
    "2025-01-02,01,010001,P,\n",
    "2025-01-03,01,010003,F,hash-3\n",
    "2025-01-04,01,010004,P,\n",
    "2025-02-01,01,020001,P,\n",
    "2025-01-02,02,010001,P,\n",
);

fn available(tool: &str, args: &[&str]) -> bool {
    Command::new(tool)
        .args(args)
        .output()
        .is_ok_and(|result| result.status.success())
}

fn workdir() -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "contable-comprobantes-faltantes-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&dir).unwrap();
    dir
}

fn report(states: &std::path::Path, selection: &str, start: &str, end: &str) -> Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["comprobantes", "faltantes"])
        .arg(states)
        .args(["2025-01", "01", start, end, selection])
        .output()
        .unwrap()
}

fn compile(data: &std::path::Path, pdf: &std::path::Path, selection: &str) -> Output {
    Command::new("typst")
        .args(["compile", "--root", "/", "--input"])
        .arg(format!("data={}", data.display()))
        .args([
            "--input",
            "month=2025-01",
            "--input",
            "subjournal=01",
            "--input",
            selection,
        ])
        .arg(format!(
            "{}/reports/comprobantes-faltantes.typ",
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
fn reports_missing_numbers_between_active_vouchers_and_renders_typst() {
    let dir = workdir();
    let states = dir.join("states.csv");
    let data = dir.join("missing-vouchers.csv");
    let pdf = dir.join("missing-vouchers.pdf");
    fs::write(&states, STATES).unwrap();

    let all = report(&states, "todos", "010001", "010004");
    assert!(
        all.status.success(),
        "{}",
        String::from_utf8_lossy(&all.stderr)
    );
    assert_eq!(
        String::from_utf8(all.stdout.clone()).unwrap(),
        concat!(
            "month,subjournal,voucher,status\n",
            "2025-01,01,010001,P\n",
            "2025-01,01,010002,missing\n",
            "2025-01,01,010003,F\n",
            "2025-01,01,010004,P\n",
        )
    );

    let missing = report(&states, "faltantes", "010001", "010004");
    assert!(
        missing.status.success(),
        "{}",
        String::from_utf8_lossy(&missing.stderr)
    );
    assert_eq!(
        String::from_utf8(missing.stdout.clone()).unwrap(),
        concat!(
            "month,subjournal,voucher,status\n",
            "2025-01,01,010002,missing\n",
        )
    );

    if available("typst", &["--version"]) {
        fs::write(&data, all.stdout).unwrap();
        let all_compiled = compile(&data, &pdf, "selection=todos");
        assert!(
            all_compiled.status.success(),
            "{}",
            String::from_utf8_lossy(&all_compiled.stderr)
        );
        if available("pdftotext", &["-v"]) {
            let text = pdf_text(&pdf);
            for expected in [
                "Comprobantes faltantes",
                "010001",
                "010002",
                "Pendiente",
                "Finalizado",
                "Faltante",
            ] {
                assert!(text.contains(expected), "missing {expected:?} in {text}");
            }
        }

        fs::write(&data, missing.stdout).unwrap();
        let compiled = compile(&data, &pdf, "selection=faltantes");
        assert!(
            compiled.status.success(),
            "{}",
            String::from_utf8_lossy(&compiled.stderr)
        );
        if available("pdftotext", &["-v"]) {
            let text = pdf_text(&pdf);
            assert!(text.contains("Comprobantes faltantes"));
            assert!(text.contains("010002"));
            assert!(text.contains("Faltante"));
        }

        fs::write(&data, "month,subjournal,voucher,status\n").unwrap();
        let empty = compile(&data, &pdf, "selection=faltantes");
        assert!(
            empty.status.success(),
            "{}",
            String::from_utf8_lossy(&empty.stderr)
        );
        if available("pdftotext", &["-v"]) {
            assert!(pdf_text(&pdf).contains("No hay comprobantes faltantes"));
        }
    }

    fs::write(
        &states,
        concat!(
            "date,subjournal,voucher,status,finalized_hash\n",
            "2025-01-02,01,010002,P,\n",
            "2025-01-03,01,010003,P,\n",
        ),
    )
    .unwrap();
    let first_missing = report(&states, "faltantes", "010002", "010003");
    assert!(!first_missing.status.success());
    assert!(
        String::from_utf8_lossy(&first_missing.stderr).contains("first voucher 010001 is missing")
    );
    fs::remove_dir_all(dir).unwrap();
}
