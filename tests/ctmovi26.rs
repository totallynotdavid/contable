use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
    sync::atomic::{AtomicU64, Ordering},
};

static NEXT_FIXTURE: AtomicU64 = AtomicU64::new(0);

struct Fixture {
    directory: PathBuf,
    tables: PathBuf,
    states: PathBuf,
    journal: PathBuf,
}

fn fixture() -> Fixture {
    let id = NEXT_FIXTURE.fetch_add(1, Ordering::Relaxed);
    let directory =
        std::env::temp_dir().join(format!("contable-ctmovi26-{}-{id}", std::process::id()));
    fs::create_dir(&directory).unwrap();
    let tables = directory.join("CTTABL.csv");
    let states = directory.join("states.csv");
    let journal = directory.join("journal.csv");
    fs::write(
        &tables,
        concat!(
            "_deleted,TCOD,TCLAVE,TDESCRI\n",
            "false,02,01,Compras\n",
            "false,02,02,Ventas\n",
            "false,02,03,Sin movimientos\n",
            "true,02,04,Deleted subjournal\n",
            "false,06,01,Invoice\n",
        ),
    )
    .unwrap();
    fs::write(
        &states,
        concat!(
            "_deleted,date,subjournal,voucher,status,finalized_hash\n",
            "false,2024-12-31,02,000001,P,\n",
            "false,2025-01-01,01,000001,P,\n",
            "false,2025-01-03,01,000002,P,\n",
            "false,2025-02-01,01,000003,P,\n",
            "false,2025-02-02,02,000002,P,\n",
        ),
    )
    .unwrap();
    fs::write(
        &journal,
        concat!(
            "_deleted,date,subjournal,voucher,currency,account,side,amount\n",
            "false,2024-12-31,02,000001,MN,101,D,10.00\n",
            "false,2024-12-31,02,000001,MN,201,H,10.00\n",
            "false,2025-01-01,01,000001,MN,101,D,10.00\n",
            "false,2025-01-01,01,000001,MN,201,H,10.00\n",
            "false,2025-01-03,01,000002,MN,101,D,10.00\n",
            "true,2025-01-03,01,000002,MN,201,H,10.00\n",
            "false,2025-02-01,01,000003,MN,101,D,10.00\n",
            "false,2025-02-01,01,000003,MN,201,H,10.00\n",
            "false,2025-02-02,02,000002,MN,101,D,10.00\n",
        ),
    )
    .unwrap();
    Fixture {
        directory,
        tables,
        states,
        journal,
    }
}

fn annual(fixture: &Fixture, year: &str, measure: &str) -> Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ctmovi26", "anual"])
        .arg(&fixture.tables)
        .arg(&fixture.states)
        .arg(&fixture.journal)
        .args([year, measure])
        .output()
        .unwrap()
}

fn detail<'a>(rows: &'a [csv::StringRecord], code: &str) -> &'a csv::StringRecord {
    rows.iter()
        .find(|row| row.get(0) == Some("detail") && row.get(4) == Some(code))
        .unwrap()
}

#[test]
fn annual_cli_counts_vouchers_and_active_lines_by_subjournal_and_month() {
    let fixture = fixture();
    let vouchers = annual(&fixture, "2025", "comprobantes");
    assert!(
        vouchers.status.success(),
        "{}",
        String::from_utf8_lossy(&vouchers.stderr)
    );
    let rows = csv::Reader::from_reader(vouchers.stdout.as_slice())
        .records()
        .map(Result::unwrap)
        .collect::<Vec<_>>();
    assert_eq!(rows[0].get(0), Some("criteria"));
    assert_eq!(rows[0].get(1), Some("2025"));
    assert_eq!(rows[0].get(2), Some("comprobantes"));
    assert_eq!(rows[0].get(3), Some("partial"));
    assert_eq!(detail(&rows, "01").get(5), Some("Compras"));
    assert_eq!(detail(&rows, "01").get(6), Some("2"));
    assert_eq!(detail(&rows, "01").get(7), Some("1"));
    assert_eq!(detail(&rows, "01").get(18), Some("3"));
    assert_eq!(detail(&rows, "02").get(7), Some("1"));
    assert_eq!(detail(&rows, "02").get(18), Some("1"));
    assert_eq!(detail(&rows, "03").get(18), Some("0"));
    let total = rows.iter().find(|row| row.get(0) == Some("total")).unwrap();
    assert_eq!(total.get(6), Some("2"));
    assert_eq!(total.get(7), Some("2"));
    assert_eq!(total.get(18), Some("4"));

    let records = annual(&fixture, "2025", "registros");
    assert!(
        records.status.success(),
        "{}",
        String::from_utf8_lossy(&records.stderr)
    );
    let rows = csv::Reader::from_reader(records.stdout.as_slice())
        .records()
        .map(Result::unwrap)
        .collect::<Vec<_>>();
    assert_eq!(rows[0].get(2), Some("registros"));
    assert_eq!(detail(&rows, "01").get(6), Some("3"));
    assert_eq!(detail(&rows, "01").get(7), Some("2"));
    assert_eq!(detail(&rows, "01").get(18), Some("5"));
    assert_eq!(detail(&rows, "02").get(18), Some("1"));
    let total = rows.iter().find(|row| row.get(0) == Some("total")).unwrap();
    assert_eq!(total.get(6), Some("3"));
    assert_eq!(total.get(7), Some("3"));
    assert_eq!(total.get(18), Some("6"));
    fs::remove_dir_all(fixture.directory).unwrap();
}

#[test]
fn annual_cli_rejects_invalid_voucher_dates_without_panicking() {
    let fixture = fixture();
    let states = fs::read_to_string(&fixture.states)
        .unwrap()
        .replace("2025-01-01", "2025-13-01");
    fs::write(&fixture.states, states).unwrap();

    let result = annual(&fixture, "2025", "comprobantes");
    assert!(!result.status.success());
    let stderr = String::from_utf8_lossy(&result.stderr);
    assert!(stderr.contains("invalid voucher status row"), "{stderr}");
    assert!(!stderr.contains("panicked"), "{stderr}");

    fs::remove_dir_all(fixture.directory).unwrap();
}

fn available(tool: &str, args: &[&str]) -> bool {
    Command::new(tool)
        .args(args)
        .output()
        .is_ok_and(|result| result.status.success())
}

#[test]
fn annual_workpaper_renders_with_typst_and_marks_parity_partial() {
    if !available("typst", &["--version"]) {
        eprintln!("skipping PDF check: typst is not installed");
        return;
    }
    let fixture = fixture();
    let data = fixture.directory.join("annual.csv");
    let pdf = fixture.directory.join("annual.pdf");
    let result = annual(&fixture, "2025", "comprobantes");
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    fs::write(&data, result.stdout).unwrap();
    let compiled = Command::new("typst")
        .args(["compile", "--root", "/", "--input"])
        .arg(format!("data={}", data.display()))
        .arg(format!(
            "{}/reports/ctmovi26-anual.typ",
            env!("CARGO_MANIFEST_DIR")
        ))
        .arg(&pdf)
        .output()
        .unwrap();
    assert!(
        compiled.status.success(),
        "{}",
        String::from_utf8_lossy(&compiled.stderr)
    );
    if available("pdftotext", &["-v"]) {
        let text = Command::new("pdftotext")
            .args(["-layout"])
            .arg(&pdf)
            .arg("-")
            .output()
            .unwrap();
        assert!(text.status.success());
        let text = String::from_utf8(text.stdout).unwrap();
        assert!(text.contains("Conteo anual de comprobantes"));
        assert!(text.contains("Paridad del reporte anual no verificada"));
        assert!(text.contains("Compras"));
        assert!(text.contains("Ventas"));
    }
    fs::remove_dir_all(fixture.directory).unwrap();
}
