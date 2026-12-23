use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    sync::atomic::{AtomicU64, Ordering},
};

static NEXT_FIXTURE_ID: AtomicU64 = AtomicU64::new(0);

struct Fixture {
    directory: PathBuf,
    states: PathBuf,
    journal: PathBuf,
}

fn fixture() -> Fixture {
    let directory = loop {
        let id = NEXT_FIXTURE_ID.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "contable-voucher-relation-{}-{id}",
            std::process::id()
        ));
        match fs::create_dir(&path) {
            Ok(()) => break path,
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => panic!("create fixture directory: {error}"),
        }
    };
    let periods = directory.join("periods.csv");
    let states = directory.join("states.csv");
    let journal = directory.join("journal.csv");
    let accounts = directory.join("accounts.csv");
    fs::write(&periods, "month,status\n").unwrap();
    fs::write(
        &states,
        concat!(
            "date,subjournal,voucher,status,finalized_hash\n",
            "2025-01-02,01,000001,P,\n",
            "2025-01-10,01,000002,P,\n",
            "2025-02-02,02,000003,P,\n",
            "2025-01-20,01,000004,P,\n",
        ),
    )
    .unwrap();
    fs::write(
        &journal,
        concat!(
            "date,subjournal,voucher,currency,account,side,amount\n",
            "2025-01-02,01,000001,MN,101,D,10.00\n",
            "2025-01-02,01,000001,MN,201,H,10.00\n",
            "2025-01-10,01,000002,MN,101,D,15.00\n",
            "2025-01-10,01,000002,MN,201,H,10.00\n",
            "2025-01-10,01,000002,US,101,D,2.00\n",
            "2025-01-10,01,000002,US,201,H,2.00\n",
            "2025-02-02,02,000003,MN,101,D,8.00\n",
            "2025-02-02,02,000003,MN,201,H,8.00\n",
        ),
    )
    .unwrap();
    fs::write(&accounts, "code,name,type\n101,Cash,A\n201,Payable,P\n").unwrap();
    let finalized = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["comprobantes", "finalizar"])
        .arg(&periods)
        .arg(&states)
        .arg(&journal)
        .arg(&accounts)
        .args(["01", "000001"])
        .output()
        .unwrap();
    assert!(
        finalized.status.success(),
        "{}",
        String::from_utf8_lossy(&finalized.stderr)
    );
    fs::write(&states, finalized.stdout).unwrap();
    Fixture {
        directory,
        states,
        journal,
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.directory);
    }
}

fn relation_month(fixture: &Fixture, selection: &str, start: &str, end: &str) -> Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["comprobantes", "relacion"])
        .arg(&fixture.states)
        .arg(&fixture.journal)
        .args(["mes", "2025-01", selection, start, end])
        .output()
        .unwrap()
}

fn ctmovi04_month(fixture: &Fixture, selection: &str, start: &str, end: &str) -> Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ctmovi04"])
        .arg(&fixture.states)
        .arg(&fixture.journal)
        .args(["mes", "2025-01", selection, start, end])
        .output()
        .unwrap()
}

fn relation_subjournal(fixture: &Fixture, start: &str, end: &str) -> Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["comprobantes", "relacion"])
        .arg(&fixture.states)
        .arg(&fixture.journal)
        .args(["subdiario", "01", start, end])
        .output()
        .unwrap()
}

fn ctmovi04_subjournal(fixture: &Fixture, start: &str, end: &str) -> Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ctmovi04"])
        .arg(&fixture.states)
        .arg(&fixture.journal)
        .args(["subdiario", "01", start, end])
        .output()
        .unwrap()
}

#[test]
fn month_selection_keeps_reused_voucher_numbers_from_other_years_separate() {
    let fixture = fixture();
    let expected = relation_month(&fixture, "todos", "000001", "000004");
    assert!(
        expected.status.success(),
        "{}",
        String::from_utf8_lossy(&expected.stderr)
    );
    let journal_before = fs::read_to_string(&fixture.journal).unwrap();
    let states_before = fs::read_to_string(&fixture.states).unwrap();
    fs::write(
        &fixture.journal,
        format!(
            "{journal_before}2024-01-02,01,000001,MN,101,D,7.00\n2024-01-02,01,000001,MN,201,H,7.00\n"
        ),
    )
    .unwrap();
    fs::write(
        &fixture.states,
        format!("{states_before}2024-01-02,01,000001,P,\n"),
    )
    .unwrap();

    let output = relation_month(&fixture, "todos", "000001", "000004");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(output.stdout, expected.stdout);
    let legacy_month = ctmovi04_month(&fixture, "todos", "000001", "000004");
    assert!(legacy_month.status.success());
    assert_eq!(legacy_month.stdout, expected.stdout);

    assert_eq!(
        fs::read_to_string(&fixture.journal).unwrap(),
        format!(
            "{journal_before}2024-01-02,01,000001,MN,101,D,7.00\n2024-01-02,01,000001,MN,201,H,7.00\n"
        )
    );
    assert_eq!(
        fs::read_to_string(&fixture.states).unwrap(),
        format!("{states_before}2024-01-02,01,000001,P,\n")
    );
}

#[test]
fn month_selection_rejects_voucher_number_with_two_dates_in_one_year() {
    let fixture = fixture();
    let journal_before = fs::read_to_string(&fixture.journal).unwrap();
    let states_before = fs::read_to_string(&fixture.states).unwrap();
    let journal_addition = concat!(
        "2025-01-03,01,000001,MN,101,D,7.00\n",
        "2025-01-03,01,000001,MN,201,H,7.00\n",
    );
    let states_addition = "2025-01-03,01,000001,P,\n";
    fs::write(
        &fixture.journal,
        format!("{journal_before}{journal_addition}"),
    )
    .unwrap();
    fs::write(&fixture.states, format!("{states_before}{states_addition}")).unwrap();

    let output = relation_month(&fixture, "todos", "000001", "000004");
    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    assert!(
        String::from_utf8_lossy(&output.stderr)
            .contains("voucher 01/000001 has different dates within accounting year 2025")
    );
    assert_eq!(
        fs::read_to_string(&fixture.journal).unwrap(),
        format!("{journal_before}{journal_addition}")
    );
    assert_eq!(
        fs::read_to_string(&fixture.states).unwrap(),
        format!("{states_before}{states_addition}")
    );
}

#[test]
fn month_selection_rejects_journal_rows_with_two_dates_for_one_voucher() {
    let fixture = fixture();
    let journal_before = fs::read_to_string(&fixture.journal).unwrap();
    let journal_addition = concat!(
        "2025-01-03,01,000001,MN,101,D,7.00\n",
        "2025-01-03,01,000001,MN,201,H,7.00\n",
    );
    fs::write(
        &fixture.journal,
        format!("{journal_before}{journal_addition}"),
    )
    .unwrap();

    let output = relation_month(&fixture, "todos", "000001", "000004");
    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    assert!(
        String::from_utf8_lossy(&output.stderr)
            .contains("voucher 01/000001 has different dates within accounting year 2025")
    );
    assert_eq!(
        fs::read_to_string(&fixture.journal).unwrap(),
        format!("{journal_before}{journal_addition}")
    );
}

fn compile_relation(data: &Path, pdf: &Path) -> Output {
    Command::new("typst")
        .args(["compile", "--root", "/", "--input"])
        .arg(format!("data={}", data.display()))
        .args(["--input", "scope=mes", "--input", "value=2025-01"])
        .args([
            "--input",
            "selection=descuadrados",
            "--input",
            "voucher-start=000001",
        ])
        .args(["--input", "voucher-end=000004"])
        .arg(format!(
            "{}/reports/relacion-comprobantes.typ",
            env!("CARGO_MANIFEST_DIR")
        ))
        .arg(pdf)
        .output()
        .unwrap()
}

#[test]
fn filters_month_and_subjournal_ranges_and_checks_unbalanced_details() {
    let fixture = fixture();
    let all = relation_month(&fixture, "todos", "000001", "000004");
    assert!(
        all.status.success(),
        "{}",
        String::from_utf8_lossy(&all.stderr)
    );
    assert_eq!(
        String::from_utf8(all.stdout.clone()).unwrap(),
        concat!(
            "date,subjournal,voucher,currency,debit_total,credit_total,status,balance\n",
            "2025-01-02,01,000001,MN,10.00,10.00,F,balanced\n",
            "2025-01-10,01,000002,MN,15.00,10.00,P,unbalanced\n",
            "2025-01-10,01,000002,US,2.00,2.00,P,balanced\n",
            "2025-01-20,01,000004,,,,P,no_details\n",
        )
    );
    let legacy_month = ctmovi04_month(&fixture, "todos", "000001", "000004");
    assert!(legacy_month.status.success());
    assert_eq!(legacy_month.stdout, all.stdout);

    let pending = ctmovi04_month(&fixture, "pendientes", "000001", "000004");
    assert!(pending.status.success());
    let pending_text = String::from_utf8(pending.stdout).unwrap();
    assert!(!pending_text.contains(",000001,"));
    assert!(pending_text.contains(",000002,"));
    assert!(pending_text.contains(",000004,"));

    let unbalanced = ctmovi04_month(&fixture, "descuadrados", "000001", "000004");
    assert!(unbalanced.status.success());
    let unbalanced_text = String::from_utf8(unbalanced.stdout).unwrap();
    assert!(unbalanced_text.contains(",000002,MN,15.00,10.00,P,unbalanced"));
    assert!(unbalanced_text.contains(",000002,US,2.00,2.00,P,balanced"));
    assert!(!unbalanced_text.contains(",000001,"));

    let subjournal = relation_subjournal(&fixture, "000002", "000004");
    assert!(subjournal.status.success());
    let subjournal_text = String::from_utf8(subjournal.stdout.clone()).unwrap();
    assert!(subjournal_text.contains(",000002,"));
    assert!(subjournal_text.contains(",000004,"));
    assert!(!subjournal_text.contains(",000003,"));
    let legacy_subjournal = ctmovi04_subjournal(&fixture, "000002", "000004");
    assert!(legacy_subjournal.status.success());
    assert_eq!(legacy_subjournal.stdout, subjournal.stdout);

    let reversed = ctmovi04_month(&fixture, "todos", "000004", "000001");
    assert!(!reversed.status.success());
    assert!(String::from_utf8_lossy(&reversed.stderr).contains("invalid voucher range"));
    assert!(reversed.stdout.is_empty());

    let mut journal = fs::read_to_string(&fixture.journal).unwrap();
    journal = journal.replace("000001,MN,101,D,10.00", "000001,MN,101,D,9.00");
    fs::write(&fixture.journal, journal).unwrap();
    let changed = ctmovi04_month(&fixture, "todos", "000001", "000004");
    assert!(!changed.status.success());
    assert!(String::from_utf8_lossy(&changed.stderr).contains("changed since finalization"));
}

#[test]
fn renders_the_relation_csv_with_typst() {
    if !Command::new("typst")
        .arg("--version")
        .output()
        .is_ok_and(|result| result.status.success())
    {
        eprintln!("skipping PDF check: typst is not installed");
        return;
    }
    let fixture = fixture();
    let relation = ctmovi04_month(&fixture, "descuadrados", "000001", "000004");
    assert!(
        relation.status.success(),
        "{}",
        String::from_utf8_lossy(&relation.stderr)
    );
    let data = fixture.directory.join("relation.csv");
    let pdf = fixture.directory.join("relation.pdf");
    fs::write(&data, relation.stdout).unwrap();
    let result = compile_relation(&data, &pdf);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );

    if Command::new("pdftotext")
        .arg("-v")
        .output()
        .is_ok_and(|result| result.status.success())
    {
        let text = Command::new("pdftotext")
            .args(["-layout"])
            .arg(&pdf)
            .arg("-")
            .output()
            .unwrap();
        assert!(text.status.success());
        let text = String::from_utf8(text.stdout).unwrap();
        assert!(text.contains("Relación de comprobantes"));
        assert!(text.contains("000002"));
        assert!(text.contains("15.00"));
        assert!(text.contains("Descuadrado"));
        assert!(!text.contains("2025-01-02"));
    }

    fs::write(
        &data,
        "date,subjournal,voucher,currency,debit_total,credit_total,status,balance\n",
    )
    .unwrap();
    let empty = compile_relation(&data, &pdf);
    assert!(
        empty.status.success(),
        "{}",
        String::from_utf8_lossy(&empty.stderr)
    );
    if Command::new("pdftotext")
        .arg("-v")
        .output()
        .is_ok_and(|result| result.status.success())
    {
        let text = Command::new("pdftotext")
            .args(["-layout"])
            .arg(&pdf)
            .arg("-")
            .output()
            .unwrap();
        assert!(text.status.success());
        assert!(String::from_utf8_lossy(&text.stdout).contains("No hay comprobantes"));
    }
}
