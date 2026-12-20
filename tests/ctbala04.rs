use std::{
    fs,
    path::Path,
    process::{Command, Output},
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

static NEXT_FIXTURE_ID: AtomicU64 = AtomicU64::new(0);

struct Fixture {
    dir: std::path::PathBuf,
    periods: std::path::PathBuf,
    accounts: std::path::PathBuf,
    formats: std::path::PathBuf,
    balances: std::path::PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let dir = loop {
            let dir = std::env::temp_dir().join(format!(
                "contable-ctbala04-{}-{}-{}",
                std::process::id(),
                SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap()
                    .as_nanos(),
                NEXT_FIXTURE_ID.fetch_add(1, Ordering::Relaxed)
            ));
            match fs::create_dir(&dir) {
                Ok(()) => break dir,
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(error) => panic!("create CTBALA04 fixture directory: {error}"),
            }
        };
        let fixture = Self {
            periods: dir.join("periods.csv"),
            accounts: dir.join("accounts.csv"),
            formats: dir.join("formats.csv"),
            balances: dir.join("balances.csv"),
            dir,
        };
        fs::write(&fixture.periods, "month,status\n2024-02,P\n").unwrap();
        fs::write(
            &fixture.accounts,
            concat!(
                "code,name,type,balance_sheet_format,alternate_balance_sheet_format,inflation_adjustment\n",
                "101,Caja,A,1100,2100,N\n",
                "102,Activo ACM,A,1100,2100,S\n",
                "201,Capital,P,2100,2200,N\n",
                "901,Orden,O,9000,2900,N\n",
            ),
        )
        .unwrap();
        fs::write(
            &fixture.formats,
            concat!(
                "table,code,name\n",
                "10,1100,Activo corriente\n",
                "10,1200,Activo no corriente\n",
                "10,2100,Pasivo y patrimonio\n",
                "10,9000,Cuentas de orden\n",
                "20,2100,Activo alterno\n",
                "20,2200,Pasivo alterno\n",
                "20,2900,Orden alterno\n",
            ),
        )
        .unwrap();
        fs::write(
            &fixture.balances,
            concat!(
                "month,currency,account,historical,adjustment\n",
                "2024-02,MN,101,130.00,0.00\n",
                "2024-02,MN,102,7.00,2.00\n",
                "2024-02,MN,201,130.00,0.00\n",
                "2024-02,MN,901,10.00,0.00\n",
                "2024-02,US,101,40.00,0.00\n",
                "2024-01,MN,101,80.00,0.00\n",
            ),
        )
        .unwrap();
        fixture
    }

    fn emit(
        &self,
        table: &str,
        include_zero: &str,
        include_order: &str,
        mode: &str,
        page_break: &str,
    ) -> Output {
        Command::new(env!("CARGO_BIN_EXE_contable"))
            .args(["ctbala04"])
            .arg(&self.periods)
            .arg(&self.accounts)
            .arg(&self.formats)
            .arg(&self.balances)
            .args([
                "2024-02",
                "MN",
                table,
                include_zero,
                include_order,
                mode,
                page_break,
                "es",
            ])
            .output()
            .unwrap()
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

fn assert_success(output: &Output) {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

fn compile_report(
    data: &Path,
    table: &str,
    mode: &str,
    include_zero: &str,
    include_order: &str,
    page_break: &str,
    pdf: &Path,
) -> Output {
    Command::new("typst")
        .args(["compile", "--root", "/", "--input"])
        .arg(format!("data={}", data.display()))
        .args(["--input", "month=2024-02", "--input", "currency=MN"])
        .arg("--input")
        .arg(format!("table={table}"))
        .arg("--input")
        .arg(format!("mode={mode}"))
        .arg("--input")
        .arg(format!("include-zero={include_zero}"))
        .arg("--input")
        .arg(format!("include-order={include_order}"))
        .arg("--input")
        .arg(format!("page-break-passive={page_break}"))
        .args(["--input", "language=es"])
        .arg(format!(
            "{}/reports/ctbala04.typ",
            env!("CARGO_MANIFEST_DIR")
        ))
        .arg(pdf)
        .output()
        .unwrap()
}

#[test]
fn groups_historical_adjustment_and_adjusted_values_by_rubric() {
    let fixture = Fixture::new();
    let output = fixture.emit("10", "S", "N", "continuo", "S");
    assert_success(&output);
    let csv = String::from_utf8(output.stdout).unwrap();
    assert_eq!(
        csv,
        concat!(
            "scope,month,currency,format_table,account_type,format_code,format_name,historical,adjustment,adjusted\n",
            "partial,2024-02,MN,10,A,1100,Activo corriente,137.00,2.00,139.00\n",
            "partial,2024-02,MN,10,A,1200,Activo no corriente,0.00,0.00,0.00\n",
            "partial,2024-02,MN,10,A,2100,Pasivo y patrimonio,0.00,0.00,0.00\n",
            "partial,2024-02,MN,10,A,9000,Cuentas de orden,0.00,0.00,0.00\n",
            "partial,2024-02,MN,10,P,1100,Activo corriente,0.00,0.00,0.00\n",
            "partial,2024-02,MN,10,P,1200,Activo no corriente,0.00,0.00,0.00\n",
            "partial,2024-02,MN,10,P,2100,Pasivo y patrimonio,130.00,0.00,130.00\n",
            "partial,2024-02,MN,10,P,9000,Cuentas de orden,0.00,0.00,0.00\n",
        )
    );

    let alternate = fixture.emit("20", "N", "S", "dos-columnas", "N");
    assert_success(&alternate);
    let alternate_csv = String::from_utf8(alternate.stdout).unwrap();
    assert!(
        alternate_csv.contains("partial,2024-02,MN,20,A,2100,Activo alterno,137.00,2.00,139.00")
    );
    assert!(
        alternate_csv.contains("partial,2024-02,MN,20,P,2200,Pasivo alterno,130.00,0.00,130.00")
    );
    assert!(alternate_csv.contains("partial,2024-02,MN,20,O,2900,Orden alterno,10.00,0.00,10.00"));

    let csv_path = fixture.dir.join("ctbala04.csv");
    fs::write(&csv_path, &csv).unwrap();
    let pdf = fixture.dir.join("ctbala04.pdf");
    let rendered = compile_report(&csv_path, "10", "continuo", "S", "N", "S", &pdf);
    assert_success(&rendered);
    assert!(pdf.exists());
}

#[test]
fn rejects_an_adjustment_for_an_account_not_marked_for_acm() {
    let fixture = Fixture::new();
    fs::write(
        &fixture.balances,
        "month,currency,account,historical,adjustment\n2024-02,MN,101,100.00,1.00\n",
    )
    .unwrap();
    let output = fixture.emit("10", "N", "N", "continuo", "N");
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("inflation_adjustment is not S"));
}

#[test]
fn rejects_a_passive_page_break_in_two_column_mode() {
    let fixture = Fixture::new();
    let output = fixture.emit("10", "N", "N", "dos-columnas", "S");
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("only in continuous mode"));
}
