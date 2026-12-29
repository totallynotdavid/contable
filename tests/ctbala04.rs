use std::{
    fs,
    process::{Command, Output},
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

static NEXT_FIXTURE_ID: AtomicU64 = AtomicU64::new(0);

struct Fixture {
    month: &'static str,
    dir: std::path::PathBuf,
    periods: std::path::PathBuf,
    accounts: std::path::PathBuf,
    formats: std::path::PathBuf,
    balances: std::path::PathBuf,
}

impl Fixture {
    fn for_month(month: &'static str) -> Self {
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
            month,
            periods: dir.join("periods.csv"),
            accounts: dir.join("accounts.csv"),
            formats: dir.join("formats.csv"),
            balances: dir.join("balances.csv"),
            dir,
        };
        fs::write(&fixture.periods, format!("month,status\n{month},P\n")).unwrap();
        fixture
    }

    fn new() -> Self {
        let fixture = Self::for_month("2024-02");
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

    fn emit(&self, options: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_contable"))
            .args(["ctbala04"])
            .arg(&self.periods)
            .arg(&self.accounts)
            .arg(&self.formats)
            .arg(&self.balances)
            .args([self.month, "MN"])
            .args(options)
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

fn render_report(fixture: &Fixture, csv: &str, inputs: &[&str]) -> String {
    let data = fixture.dir.join("ctbala04.csv");
    let pdf = fixture.dir.join("ctbala04.pdf");
    fs::write(&data, csv).unwrap();

    let mut typst = Command::new("typst");
    typst
        .args(["compile", "--root", "/", "--input"])
        .arg(format!("data={}", data.display()))
        .args(["--input", &format!("month={}", fixture.month)])
        .args(["--input", "currency=MN"]);
    for input in inputs {
        typst.args(["--input", input]);
    }
    let rendered = typst
        .arg(format!(
            "{}/reports/ctbala04.typ",
            env!("CARGO_MANIFEST_DIR")
        ))
        .arg(&pdf)
        .output()
        .unwrap();
    assert_success(&rendered);

    let text = Command::new("pdftotext")
        .arg("-layout")
        .arg(&pdf)
        .arg("-")
        .output()
        .unwrap();
    assert_success(&text);
    String::from_utf8(text.stdout).unwrap()
}

#[test]
fn uses_the_recovered_report_defaults() {
    let fixture = Fixture::new();
    let output = fixture.emit(&[]);
    assert_success(&output);
    let csv = String::from_utf8(output.stdout).unwrap();
    assert_eq!(
        csv,
        concat!(
            "scope,month,currency,format_table,account_type,format_code,format_name,historical,adjustment,adjusted\n",
            "partial,2024-02,MN,10,A,1100,Activo corriente,137.00,2.00,139.00\n",
            "partial,2024-02,MN,10,P,2100,Pasivo y patrimonio,130.00,0.00,130.00\n",
        )
    );

    let text = render_report(&fixture, &csv, &[]);
    assert!(
        text.contains("Balance General Histórico / Ajustado"),
        "{text}"
    );
    assert!(text.contains("dos-columnas"), "{text}");
    assert!(text.contains("139.00") && text.contains("130.00"), "{text}");
    assert!(text.contains("Trabajo parcial"), "{text}");
    assert_eq!(text.matches('\u{c}').count(), 1, "{text}");
}

#[test]
fn matches_the_may_2013_report_totals() {
    let fixture = Fixture::for_month("2013-05");
    // The manual (CB v2.2, p. 211) shows rubric balances. The chart and
    // posting amounts are reconstructed using codes from the supplied Table 10.
    let sample = [
        (
            "A",
            "1101",
            "Efectivo y Equivalentes de Efectivo",
            "62068.61",
        ),
        ("A", "1103", "Cuentas por Cobrar Comerciales", "21644.84"),
        ("A", "1106", "Existencias", "11560.00"),
        ("A", "1308", "Inmuebles, Maquinaria y Equipo", "6060.83"),
        ("P", "2101", "Sobregiros Bancarios", "8142.00"),
        ("P", "2102", "Obligaciones Financieras", "9821.66"),
        ("P", "2103", "Cuentas por Pagar Comerciales", "28264.14"),
        ("P", "3101", "Capital", "15000.00"),
        ("P", "3107", "Resultados Acumulados", "5970.23"),
        ("P", "3110", "RESULTADO DEL EJERCICIO", "34136.25"),
    ];
    let mut accounts = csv::Writer::from_path(&fixture.accounts).unwrap();
    let mut formats = csv::Writer::from_path(&fixture.formats).unwrap();
    let mut balances = csv::Writer::from_path(&fixture.balances).unwrap();
    accounts
        .write_record(["code", "type", "balance_sheet_format"])
        .unwrap();
    formats.write_record(["table", "code", "name"]).unwrap();
    for (code, name) in [
        ("1100", "ACTIVOS CORRIENTES"),
        ("1199", "TOTAL ACTIVOS CORRIENTES"),
        ("1300", "ACTIVOS NO CORRIENTES"),
        ("1399", "TOTAL ACTIVOS NO CORRIENTES"),
        ("2100", "PASIVOS CORRIENTES"),
        ("2199", "TOTAL PASIVOS CORRIENTES"),
        ("2200", "PASIVOS NO CORRIENTES"),
        ("2299", "TOTAL PASIVOS NO CORRIENTES"),
        ("3000", "PATRIMONIO NETO"),
        ("3199", "Total Patrimonio Neto Atribuible a la Matriz"),
    ] {
        formats.write_record(["10", code, name]).unwrap();
    }
    balances
        .write_record(["month", "currency", "account", "historical", "adjustment"])
        .unwrap();

    for (index, (kind, rubric, name, amount)) in sample.iter().copied().enumerate() {
        let account = format!("{:06}", index + 1);
        accounts.write_record([&account, kind, rubric]).unwrap();
        formats.write_record(["10", rubric, name]).unwrap();
        balances
            .write_record([fixture.month, "MN", &account, amount, "0.00"])
            .unwrap();
    }
    accounts.flush().unwrap();
    formats.flush().unwrap();
    balances.flush().unwrap();

    let output = fixture.emit(&[]);
    assert_success(&output);
    let csv = String::from_utf8(output.stdout).unwrap();
    let mut rows = csv::Reader::from_reader(csv.as_bytes());
    let records = rows.records().collect::<Result<Vec<_>, _>>().unwrap();
    assert_eq!(records.len(), sample.len());
    for (row, (kind, rubric, name, amount)) in records.iter().zip(sample) {
        assert_eq!(
            row.iter().skip(4).collect::<Vec<_>>(),
            [kind, rubric, name, amount, "0.00", amount],
        );
    }

    let formats = format!("formats={}", fixture.formats.display());
    let text = render_report(&fixture, &csv, &[&formats]);
    let words = text.split_whitespace().collect::<Vec<_>>().join(" ");
    for (label, amount) in [
        ("TOTAL ACTIVOS CORRIENTES", "95273.45"),
        ("TOTAL ACTIVOS NO CORRIENTES", "6060.83"),
        ("TOTAL PASIVOS CORRIENTES", "46227.80"),
        ("TOTAL ACTIVOS", "101334.28"),
        ("TOTAL PASIVOS Y PATRIMONIO NETO", "101334.28"),
    ] {
        assert!(
            words.contains(&format!("{label} {amount} 0.00 {amount}")),
            "{text}"
        );
    }
    assert!(words.contains("PASIVOS NO CORRIENTES"), "{text}");
    assert!(!words.contains("TOTAL PASIVOS NO CORRIENTES"), "{text}");
    assert!(words.contains("Total Patrimonio Neto Atribuible"), "{text}");
    assert!(words.contains("55106.48 0.00 55106.48"), "{text}");
    assert!(words.contains("Trabajo parcial"), "{text}");

    let with_zeros = fixture.emit(&["10", "S", "N", "continuo", "S", "es"]);
    assert_success(&with_zeros);
    let with_zeros = render_report(
        &fixture,
        &String::from_utf8(with_zeros.stdout).unwrap(),
        &[
            &formats,
            "mode=continuo",
            "page-break-passive=S",
            "include-zero=S",
        ],
    );
    let (_, liabilities) = with_zeros.split_once('\u{c}').unwrap();
    let words = liabilities.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(
        words.contains("TOTAL PASIVOS NO CORRIENTES 0.00 0.00 0.00"),
        "{with_zeros}"
    );
}

#[test]
fn groups_historical_adjustment_and_adjusted_values_by_rubric() {
    let fixture = Fixture::new();
    let output = fixture.emit(&["10", "S", "N", "continuo", "S", "es"]);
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

    let alternate = fixture.emit(&["20", "N", "S", "dos-columnas", "N", "en"]);
    assert_success(&alternate);
    let alternate_csv = String::from_utf8(alternate.stdout).unwrap();
    assert!(
        alternate_csv.contains("partial,2024-02,MN,20,A,2100,Activo alterno,137.00,2.00,139.00")
    );
    assert!(
        alternate_csv.contains("partial,2024-02,MN,20,P,2200,Pasivo alterno,130.00,0.00,130.00")
    );
    assert!(alternate_csv.contains("partial,2024-02,MN,20,O,2900,Orden alterno,10.00,0.00,10.00"));

    let continuous = render_report(
        &fixture,
        &csv,
        &["mode=continuo", "include-zero=S", "page-break-passive=S"],
    );
    let (assets, liabilities) = continuous.split_once('\u{c}').unwrap();
    assert!(assets.contains("139.00"), "{assets}");
    assert!(liabilities.contains("130.00"), "{liabilities}");
    let totals = assets.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(
        totals.contains("TOTAL ACTIVOS 137.00 2.00 139.00"),
        "{assets}"
    );

    let alternate = render_report(
        &fixture,
        &alternate_csv,
        &["table=20", "include-order=S", "language=en"],
    );
    assert!(
        alternate.contains("Historical / Adjusted General Balance"),
        "{alternate}"
    );
    assert!(
        alternate.contains("Orden alterno") && alternate.contains("10.00"),
        "{alternate}"
    );
    assert!(alternate.contains("Partial workpaper"), "{alternate}");
    assert!(alternate.contains("TOTAL ASSETS"), "{alternate}");
    assert!(!alternate.contains("TOTAL ORDER ACCOUNTS"), "{alternate}");
}

#[test]
fn rejects_an_adjustment_for_an_account_not_marked_for_acm() {
    let fixture = Fixture::new();
    fs::write(
        &fixture.balances,
        "month,currency,account,historical,adjustment\n2024-02,MN,101,100.00,1.00\n",
    )
    .unwrap();
    let output = fixture.emit(&[]);
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("inflation_adjustment is not S"));
}

#[test]
fn rejects_a_passive_page_break_in_two_column_mode() {
    let fixture = Fixture::new();
    let output = fixture.emit(&["10", "N", "N", "dos-columnas", "S", "es"]);
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("only in continuous mode"));
}

#[test]
fn rejects_an_incomplete_option_group_without_output() {
    let fixture = Fixture::new();
    let output = fixture.emit(&["20"]);
    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    assert!(String::from_utf8_lossy(&output.stderr).contains("usage: contable ctbala04"));
}

#[test]
fn rejects_a_missing_selected_rubric_without_output() {
    let fixture = Fixture::new();
    fs::write(
        &fixture.formats,
        "table,code,name\n10,1100,Activo corriente\n20,2100,Activo alterno\n",
    )
    .unwrap();

    let output = fixture.emit(&[]);
    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(
        error.contains("account 201 has no matching rubric in Table 10"),
        "{error}"
    );
}
