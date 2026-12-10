use std::{
    fs,
    path::Path,
    process::{Command, Output},
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

static NEXT_TEMP_DIR: AtomicU64 = AtomicU64::new(0);

fn workdir() -> std::path::PathBuf {
    let sequence = NEXT_TEMP_DIR.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "contable-ctarea05-{}-{}-{sequence}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&dir).unwrap();
    dir
}

fn cli(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(args)
        .output()
        .unwrap()
}

fn compile(data: &Path, pdf: &Path) -> Output {
    Command::new("typst")
        .args(["compile", "--root", "/", "--input"])
        .arg(format!("data={}", data.display()))
        .arg(format!(
            "{}/reports/ctarea05.typ",
            env!("CARGO_MANIFEST_DIR")
        ))
        .arg(pdf)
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
fn accumulates_selected_currency_through_month_limit_and_renders_typst() {
    let dir = workdir();
    let journal = dir.join("journal.csv");
    let accounts = dir.join("accounts.csv");
    let areas = dir.join("areas.csv");
    let csv = dir.join("annual-areas.csv");
    let pdf = dir.join("annual-areas.pdf");
    fs::write(
        &journal,
        concat!(
            "date,document_date,area,currency,account,side,amount\n",
            "2025-01-15,2025-01-15,001,MN,601,D,10.00\n",
            "2025-02-04,2025-02-04,001,MN,601,H,2.00\n",
            "2025-02-05,2025-02-05,010,MN,601,H,7.50\n",
            "2025-03-01,2025-02-28,002,MN,601,D,99.00\n",
            "2025-02-28,2025-03-01,002,MN,601,D,88.00\n",
            "2024-12-31,2024-12-31,002,MN,601,D,88.00\n",
            "2025-02-06,2025-02-06,002,US,601,D,5.00\n",
            "2025-02-07,2025-02-07,,MN,601,D,4.00\n",
            "2025-02-08,2025-02-08,001,MN,702,D,100.00\n",
        ),
    )
    .unwrap();
    fs::write(&accounts, "code,requires_area\n601,S\n702,N\n").unwrap();
    fs::write(
        &areas,
        "code,name,group_code\n001,Apertura,000\n002,Transferencias,\n010,Cobranza,101\n",
    )
    .unwrap();

    let result = cli(&[
        "ctarea05",
        journal.to_str().unwrap(),
        areas.to_str().unwrap(),
        "2025",
        "02",
        "MN",
        "--accounts",
        accounts.to_str().unwrap(),
    ]);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert_eq!(
        String::from_utf8(result.stdout.clone()).unwrap(),
        concat!(
            "record_type,year,month_limit,currency,area,area_name,income_total,expense_total,net_total,scope\n",
            "criteria,2025,02,MN,,,,,,partial\n",
            "area_total,2025,02,MN,001,Apertura,10.00,2.00,8.00,partial\n",
            "area_total,2025,02,MN,002,Transferencias,99.00,0.00,99.00,partial\n",
            "area_total,2025,02,MN,010,Cobranza,0.00,7.50,-7.50,partial\n",
            "grand_total,2025,02,MN,,,109.00,9.50,99.50,partial\n",
        )
    );
    fs::write(&csv, &result.stdout).unwrap();

    if available("typst", &["--version"]) {
        let rendered = compile(&csv, &pdf);
        assert!(
            rendered.status.success(),
            "{}",
            String::from_utf8_lossy(&rendered.stderr)
        );
        if available("pdftotext", &["-v"]) {
            let text = Command::new("pdftotext")
                .arg(&pdf)
                .arg("-")
                .output()
                .unwrap();
            assert!(text.status.success());
            let text = String::from_utf8(text.stdout).unwrap();
            for expected in [
                "Acumulado anual por área",
                "2025",
                "Apertura",
                "Ingresos",
                "Egresos",
                "Neto",
                "10.00",
                "Trabajo parcial",
            ] {
                assert!(text.contains(expected), "missing {expected:?} in {text}");
            }
        }
    }
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn rejects_invalid_periods_and_reports_undefined_areas() {
    let dir = workdir();
    let journal = dir.join("journal.csv");
    let accounts = dir.join("accounts.csv");
    let areas = dir.join("areas.csv");
    fs::write(&areas, "code,name\n001,Apertura\n").unwrap();
    fs::write(&accounts, "code,requires_area\n601,S\n").unwrap();
    fs::write(
        &journal,
        "date,document_date,area,currency,account,side,amount\n2025-01-15,2025-01-15,999,MN,601,D,10.00\n",
    )
    .unwrap();

    let invalid_month = cli(&[
        "ctarea05",
        journal.to_str().unwrap(),
        areas.to_str().unwrap(),
        "2025",
        "13",
        "MN",
        "--accounts",
        accounts.to_str().unwrap(),
    ]);
    assert!(!invalid_month.status.success());
    assert!(String::from_utf8_lossy(&invalid_month.stderr).contains("month limit"));

    let unknown_area = cli(&[
        "ctarea05",
        journal.to_str().unwrap(),
        areas.to_str().unwrap(),
        "2025",
        "01",
        "MN",
        "--accounts",
        accounts.to_str().unwrap(),
    ]);
    assert!(
        unknown_area.status.success(),
        "{}",
        String::from_utf8_lossy(&unknown_area.stderr)
    );
    assert_eq!(
        String::from_utf8(unknown_area.stdout).unwrap(),
        concat!(
            "record_type,year,month_limit,currency,area,area_name,income_total,expense_total,net_total,scope\n",
            "criteria,2025,01,MN,,,,,,partial\n",
            "area_total,2025,01,MN,001,Apertura,0.00,0.00,0.00,partial\n",
            "area_total,2025,01,MN,999,NO DEFINIDA EN TABLA 26,10.00,0.00,10.00,partial\n",
            "grand_total,2025,01,MN,,,10.00,0.00,10.00,partial\n",
        )
    );
    fs::remove_dir_all(dir).unwrap();
}
