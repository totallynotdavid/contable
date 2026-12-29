use std::{
    fs,
    io::{ErrorKind, Write},
    path::Path,
    process::{Command, Output},
    sync::atomic::{AtomicU64, Ordering},
};

static NEXT_FIXTURE: AtomicU64 = AtomicU64::new(0);

struct Fixture {
    dir: std::path::PathBuf,
    periods: std::path::PathBuf,
    states: std::path::PathBuf,
    journal: std::path::PathBuf,
    accounts: std::path::PathBuf,
    rates: std::path::PathBuf,
    formats: std::path::PathBuf,
}

impl Fixture {
    fn new() -> Self {
        Self::new_with_mixed_rubric(false)
    }

    fn new_with_mixed_rubric(mixed_rubric: bool) -> Self {
        let dir = loop {
            let dir = std::env::temp_dir().join(format!(
                "contable-ctbala03-{}-{}",
                std::process::id(),
                NEXT_FIXTURE.fetch_add(1, Ordering::Relaxed)
            ));
            match fs::create_dir(&dir) {
                Ok(()) => break dir,
                Err(error) if error.kind() == ErrorKind::AlreadyExists => continue,
                Err(error) => panic!("create CTBALA03 fixture: {error}"),
            }
        };
        let fixture = Self {
            periods: dir.join("periods.csv"),
            states: dir.join("states.csv"),
            journal: dir.join("journal.csv"),
            accounts: dir.join("accounts.csv"),
            rates: dir.join("rates.csv"),
            formats: dir.join("formats.csv"),
            dir,
        };
        fs::write(&fixture.periods, "month,status\n").unwrap();
        fs::write(
            &fixture.accounts,
            concat!(
                "code,name,type,balance_sheet_format,alternate_balance_sheet_format,inflation_adjustment\n",
                "101,Caja,A,1100,2100,N\n",
                "102,Activo ACM,A,1100,2100,S\n",
                "201,Capital,P,2100,2200,N\n",
                "202,Capital ACM,P,2100,2200,S\n",
                "901,Orden debe,O,9000,2900,N\n",
                "902,Orden haber,O,9000,2900,N\n",
            ),
        )
        .unwrap();
        fs::write(
            &fixture.journal,
            concat!(
                "date,subjournal,voucher,currency,account,side,amount\n",
                "2024-01-01,00,000003,MN,101,D,5.00\n",
                "2024-01-01,00,000003,MN,201,H,5.00\n",
                "2024-01-15,01,000001,MN,101,D,100.00\n",
                "2024-01-15,01,000001,MN,201,H,100.00\n",
                "2024-01-15,01,000001,MN,102,D,7.00\n",
                "2024-01-15,01,000001,MN,202,H,7.00\n",
                "2024-01-15,01,000001,MN,901,D,10.00\n",
                "2024-01-15,01,000001,MN,902,H,10.00\n",
                "2024-02-15,01,000002,MN,101,D,25.00\n",
                "2024-02-15,01,000002,MN,201,H,25.00\n",
            ),
        )
        .unwrap();
        fs::write(
            &fixture.states,
            concat!(
                "date,subjournal,voucher,status,finalized_hash\n",
                "2024-01-01,00,000003,P,\n",
                "2024-01-15,01,000001,P,\n",
                "2024-02-15,01,000002,P,\n",
            ),
        )
        .unwrap();
        fs::write(
            &fixture.rates,
            "date,currency,buy,sell\n2024-01-01,US,3.70,3.80\n2024-02-01,US,3.70,3.80\n",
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
        if mixed_rubric {
            let mut accounts = fs::OpenOptions::new()
                .append(true)
                .open(&fixture.accounts)
                .unwrap();
            writeln!(accounts, "103,Activo crédito,A,1100,2100,N").unwrap();
            let mut journal = fs::OpenOptions::new()
                .append(true)
                .open(&fixture.journal)
                .unwrap();
            writeln!(journal, "2024-01-20,01,000004,MN,103,H,39.00").unwrap();
            writeln!(journal, "2024-01-20,01,000004,MN,201,D,39.00").unwrap();
            let mut states = fs::OpenOptions::new()
                .append(true)
                .open(&fixture.states)
                .unwrap();
            writeln!(states, "2024-01-20,01,000004,P,").unwrap();
        }
        fixture.process(mixed_rubric);
        fixture
    }

    fn process(&self, mixed_rubric: bool) {
        let mut vouchers = vec![("00", "000003"), ("01", "000001"), ("01", "000002")];
        if mixed_rubric {
            vouchers.push(("01", "000004"));
        }
        for (subjournal, voucher) in vouchers {
            let finalized = Command::new(env!("CARGO_BIN_EXE_contable"))
                .args(["comprobantes", "finalizar"])
                .arg(&self.periods)
                .arg(&self.states)
                .arg(&self.journal)
                .arg(&self.accounts)
                .args([subjournal, voucher])
                .output()
                .unwrap();
            assert_success(&finalized);
            fs::write(&self.states, finalized.stdout).unwrap();
        }
        for month in ["2024-01", "2024-02"] {
            let consolidated = Command::new(env!("CARGO_BIN_EXE_contable"))
                .args(["consolidacion", "previo"])
                .arg(&self.periods)
                .arg(&self.states)
                .arg(&self.journal)
                .arg(&self.accounts)
                .arg(&self.rates)
                .arg(month)
                .output()
                .unwrap();
            assert_success(&consolidated);
            fs::write(&self.periods, consolidated.stdout).unwrap();
        }
    }

    fn emit(
        &self,
        table: &str,
        include_zero: &str,
        opening_only: &str,
        include_acm: &str,
        include_order: &str,
        mode: &str,
        page_break: &str,
    ) -> Output {
        Command::new(env!("CARGO_BIN_EXE_contable"))
            .args(["ctbala03"])
            .arg(&self.periods)
            .arg(&self.states)
            .arg(&self.journal)
            .arg(&self.accounts)
            .arg(&self.rates)
            .arg(&self.formats)
            .args([
                "2024-02",
                "MN",
                table,
                include_zero,
                opening_only,
                include_acm,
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
    opening_only: &str,
    include_acm: &str,
    include_order: &str,
    page_break: &str,
    print_date_time: Option<&str>,
    printed_at: Option<&str>,
    pdf: &Path,
) -> Output {
    let mut command = Command::new("typst");
    command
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
        .arg(format!("opening-only={opening_only}"))
        .arg("--input")
        .arg(format!("include-acm={include_acm}"))
        .arg("--input")
        .arg(format!("include-order={include_order}"))
        .arg("--input")
        .arg(format!("page-break-passive={page_break}"))
        .args(["--input", "language=es"]);
    if let Some(print_date_time) = print_date_time {
        command
            .arg("--input")
            .arg(format!("print-date-time={print_date_time}"));
        if let Some(printed_at) = printed_at {
            command
                .arg("--input")
                .arg(format!("printed-at={printed_at}"));
        }
    }
    command
        .arg(format!(
            "{}/reports/ctbala03.typ",
            env!("CARGO_MANIFEST_DIR")
        ))
        .arg(pdf)
        .output()
        .unwrap()
}

fn pdf_text(pdf: &Path) -> String {
    let output = Command::new("pdftotext")
        .arg("-layout")
        .arg(pdf)
        .arg("-")
        .output()
        .unwrap();
    assert_success(&output);
    String::from_utf8(output.stdout).unwrap()
}

#[test]
fn groups_balance_rubrics_and_honors_report_options() {
    let fixture = Fixture::new();
    let compact = fixture.emit("10", "N", "N", "N", "N", "dos-columnas", "N");
    assert_success(&compact);
    let compact_csv = String::from_utf8(compact.stdout).unwrap();
    assert_eq!(
        compact_csv,
        concat!(
            "scope,month,currency,format_table,account_type,format_code,format_name,debit_balance,credit_balance\n",
            "partial,2024-02,MN,10,A,1100,Activo corriente,130.00,0.00\n",
            "partial,2024-02,MN,10,P,2100,Pasivo y patrimonio,0.00,130.00\n",
        )
    );

    let alternate = fixture.emit("20", "N", "N", "N", "N", "dos-columnas", "N");
    assert_success(&alternate);
    let alternate_csv = String::from_utf8(alternate.stdout).unwrap();
    assert!(alternate_csv.contains("partial,2024-02,MN,20,A,2100,Activo alterno,130.00,0.00"));
    assert!(alternate_csv.contains("partial,2024-02,MN,20,P,2200,Pasivo alterno,0.00,130.00"));

    let complete = fixture.emit("10", "S", "N", "S", "S", "continuo", "S");
    assert_success(&complete);
    let complete_csv = String::from_utf8(complete.stdout).unwrap();
    assert!(complete_csv.contains("partial,2024-02,MN,10,A,1200,Activo no corriente,0.00,0.00"));
    assert!(complete_csv.contains("partial,2024-02,MN,10,O,9000,Cuentas de orden,10.00,10.00"));

    let official = fixture.emit("31", "N", "N", "N", "N", "dos-columnas", "N");
    assert_success(&official);
    assert!(
        String::from_utf8_lossy(&official.stdout)
            .contains("partial,2024-02,MN,31,A,1100,Activo corriente,130.00,0.00")
    );
    let official_csv = fixture.dir.join("ctbala03-official.csv");
    fs::write(&official_csv, &official.stdout).unwrap();
    let official_pdf = fixture.dir.join("ctbala03-official.pdf");
    let official_render = compile_report(
        &official_csv,
        "31",
        "dos-columnas",
        "N",
        "N",
        "N",
        "N",
        "N",
        None,
        None,
        &official_pdf,
    );
    assert_success(&official_render);
    assert!(official_pdf.exists());
    assert!(!pdf_text(&official_pdf).contains("Fecha y hora:"));
    assert!(complete_csv.contains("partial,2024-02,MN,10,A,1100,Activo corriente,137.00,0.00"));

    let without_acm = fixture.emit("10", "N", "N", "N", "N", "dos-columnas", "N");
    assert_success(&without_acm);
    assert!(
        String::from_utf8_lossy(&without_acm.stdout)
            .contains("partial,2024-02,MN,10,A,1100,Activo corriente,130.00,0.00")
    );

    let opening = fixture.emit("10", "N", "S", "N", "N", "dos-columnas", "N");
    assert_success(&opening);
    let opening_csv = String::from_utf8_lossy(&opening.stdout);
    assert_eq!(opening_csv.lines().count(), 3);
    assert!(opening_csv.contains("partial,2024-02,MN,10,A,1100,Activo corriente,5.00,0.00"));
    assert!(opening_csv.contains("partial,2024-02,MN,10,P,2100,Pasivo y patrimonio,0.00,5.00"));

    let csv = fixture.dir.join("ctbala03.csv");
    fs::write(&csv, complete_csv).unwrap();
    let pdf = fixture.dir.join("ctbala03.pdf");
    let rendered = compile_report(
        &csv,
        "10",
        "continuo",
        "S",
        "N",
        "S",
        "S",
        "S",
        Some("S"),
        Some("2026-12-29 17:45:06"),
        &pdf,
    );
    assert_success(&rendered);
    assert!(pdf.exists());
    let text = pdf_text(&pdf);
    assert!(text.contains("Fecha y hora: 2026-12-29 17:45:06"));
    assert!(text.contains("Trabajo parcial"));
}

#[test]
fn official_report_prints_net_amount_for_mixed_rubric_balances() {
    let fixture = Fixture::new_with_mixed_rubric(true);
    let official = fixture.emit("31", "N", "N", "N", "S", "dos-columnas", "N");
    assert_success(&official);
    let official_csv = fixture.dir.join("ctbala03-net-official.csv");
    let official_csv_data = String::from_utf8(official.stdout).unwrap();
    assert!(
        official_csv_data.contains("partial,2024-02,MN,31,A,1100,Activo corriente,130.00,39.00")
    );
    fs::write(&official_csv, official_csv_data).unwrap();
    let official_pdf = fixture.dir.join("ctbala03-net-official.pdf");
    let rendered = compile_report(
        &official_csv,
        "31",
        "dos-columnas",
        "N",
        "N",
        "N",
        "S",
        "N",
        None,
        None,
        &official_pdf,
    );
    assert_success(&rendered);
    let text = pdf_text(&official_pdf);
    assert!(text.contains("Importe"));
    assert!(text.contains("91.00"));
    assert!(!text.contains("130.00"));
    assert!(text.contains("Debe"));
    assert!(text.contains("Haber"));
    assert!(text.contains("10.00"));
}

#[test]
fn renders_date_time_for_two_column_and_official_reports_when_selected() {
    let fixture = Fixture::new();
    let standard = fixture.emit("10", "N", "N", "N", "N", "dos-columnas", "N");
    assert_success(&standard);
    let standard_csv = fixture.dir.join("ctbala03-standard.csv");
    fs::write(&standard_csv, &standard.stdout).unwrap();
    let standard_pdf = fixture.dir.join("ctbala03-standard.pdf");
    let standard_render = compile_report(
        &standard_csv,
        "10",
        "dos-columnas",
        "N",
        "N",
        "N",
        "N",
        "N",
        Some("S"),
        Some("2026-12-29 08:15:00"),
        &standard_pdf,
    );
    assert_success(&standard_render);
    assert!(pdf_text(&standard_pdf).contains("Fecha y hora: 2026-12-29 08:15:00"));

    let official = fixture.emit("31", "N", "N", "N", "N", "dos-columnas", "N");
    assert_success(&official);
    let official_csv = fixture.dir.join("ctbala03-selected-official.csv");
    fs::write(&official_csv, &official.stdout).unwrap();
    let official_pdf = fixture.dir.join("ctbala03-selected-official.pdf");
    let official_render = compile_report(
        &official_csv,
        "31",
        "dos-columnas",
        "N",
        "N",
        "N",
        "N",
        "N",
        Some("S"),
        Some("2026-12-29 08:16:00"),
        &official_pdf,
    );
    assert_success(&official_render);
    assert!(pdf_text(&official_pdf).contains("Fecha y hora: 2026-12-29 08:16:00"));
}

#[test]
fn rejects_a_passive_page_break_in_two_column_mode() {
    let fixture = Fixture::new();
    let output = fixture.emit("10", "N", "N", "N", "N", "dos-columnas", "S");
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("only in continuous mode"));
}
