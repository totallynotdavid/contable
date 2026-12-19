use std::{
    fs,
    process::{Command, Output},
    time::{SystemTime, UNIX_EPOCH},
};

struct Fixture {
    directory: std::path::PathBuf,
    states: std::path::PathBuf,
    journal: std::path::PathBuf,
}

fn fixture() -> Fixture {
    let directory = std::env::temp_dir().join(format!(
        "contable-voucher-situation-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&directory).unwrap();
    let periods = directory.join("periods.csv");
    let states = directory.join("states.csv");
    let journal = directory.join("journal.csv");
    let accounts = directory.join("accounts.csv");
    fs::write(&periods, "month,status\n").unwrap();
    fs::write(
        &states,
        concat!(
            "date,subjournal,voucher,status,finalized_hash\n",
            "2025-01-02,00,000001,P,\n",
            "2025-01-10,00,000002,P,\n",
            "2025-02-02,00,000003,P,\n",
            "2025-01-30,00,000004,P,\n",
        ),
    )
    .unwrap();
    fs::write(
        &journal,
        concat!(
            "date,subjournal,voucher,currency,account,side,amount\n",
            "2025-01-02,00,000001,MN,101,D,100.00\n",
            "2025-01-02,00,000001,MN,201,H,100.00\n",
            "2025-01-02,00,000001,US,101,D,25.00\n",
            "2025-01-02,00,000001,US,201,H,25.00\n",
            "2025-01-10,00,000002,MN,101,D,12.00\n",
            "2025-01-10,00,000002,MN,201,H,10.00\n",
            "2025-02-02,00,000003,MN,101,D,5.00\n",
            "2025-02-02,00,000003,MN,201,H,5.00\n",
        ),
    )
    .unwrap();
    fs::write(&accounts, "code,name,type\n101,Cash,A\n201,Payable,P\n").unwrap();

    for voucher in ["000001", "000003"] {
        let finalized = Command::new(env!("CARGO_BIN_EXE_contable"))
            .args(["comprobantes", "finalizar"])
            .arg(&periods)
            .arg(&states)
            .arg(&journal)
            .arg(&accounts)
            .args(["00", voucher])
            .output()
            .unwrap();
        assert!(
            finalized.status.success(),
            "{}",
            String::from_utf8_lossy(&finalized.stderr)
        );
        fs::write(&states, finalized.stdout).unwrap();
    }

    Fixture {
        directory,
        states,
        journal,
    }
}

fn situacion(fixture: &Fixture, year: &str, month: &str, search: Option<(&str, &str)>) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_contable"));
    command
        .args(["comprobantes", "situacion"])
        .arg(&fixture.states)
        .arg(&fixture.journal)
        .arg(year)
        .arg(month);
    if let Some((subjournal, voucher)) = search {
        command.args([subjournal, voucher]);
    }
    command.output().unwrap()
}

fn rows(output: &[u8]) -> Vec<Vec<String>> {
    let mut reader = csv::Reader::from_reader(output);
    reader
        .records()
        .map(|row| row.unwrap().iter().map(str::to_owned).collect())
        .collect()
}

#[test]
fn lists_month_year_currency_totals_and_exact_voucher_search() {
    let fixture = fixture();
    let month = situacion(&fixture, "2025", "01", None);
    assert!(
        month.status.success(),
        "{}",
        String::from_utf8_lossy(&month.stderr)
    );
    assert_eq!(
        rows(&month.stdout),
        vec![
            vec![
                "00",
                "000001",
                "2025-01-02",
                "MN",
                "100.00",
                "100.00",
                "",
                "N",
                "F",
                "",
                "",
                "",
                "",
                "",
            ],
            vec![
                "00",
                "000001",
                "2025-01-02",
                "US",
                "25.00",
                "25.00",
                "",
                "N",
                "F",
                "",
                "",
                "",
                "",
                "",
            ],
            vec![
                "00",
                "000002",
                "2025-01-10",
                "MN",
                "12.00",
                "10.00",
                "",
                "N",
                "P",
                "",
                "",
                "",
                "",
                "",
            ],
            vec![
                "00",
                "000004",
                "2025-01-30",
                "",
                "",
                "",
                "",
                "N",
                "P",
                "",
                "",
                "",
                "",
                "",
            ],
        ]
    );

    let year = situacion(&fixture, "2025", "00", None);
    assert!(year.status.success());
    assert_eq!(rows(&year.stdout).len(), 5);
    assert!(rows(&year.stdout).iter().any(|row| row[1] == "000003"));

    let exact = situacion(&fixture, "2025", "01", Some(("00", "000002")));
    assert!(exact.status.success());
    assert_eq!(
        rows(&exact.stdout),
        vec![vec![
            "00",
            "000002",
            "2025-01-10",
            "MN",
            "12.00",
            "10.00",
            "",
            "N",
            "P",
            "",
            "",
            "",
            "",
            "",
        ]]
    );

    let invalid_month = situacion(&fixture, "2025", "13", None);
    assert!(!invalid_month.status.success());
    assert!(String::from_utf8_lossy(&invalid_month.stderr).contains("month must be"));

    let mut journal = fs::read_to_string(&fixture.journal).unwrap();
    journal = journal.replace(
        "2025-01-02,00,000001,MN,101,D,100.00",
        "2025-01-02,00,000001,MN,101,D,99.00",
    );
    fs::write(&fixture.journal, journal).unwrap();
    let changed = situacion(&fixture, "2025", "01", Some(("00", "000001")));
    assert!(!changed.status.success());
    assert!(String::from_utf8_lossy(&changed.stderr).contains("changed since finalization"));

    fs::remove_dir_all(fixture.directory).unwrap();
}

#[test]
fn rejects_missing_exact_voucher_and_unpaired_search_arguments() {
    let fixture = fixture();
    let missing = situacion(&fixture, "2025", "01", Some(("00", "999999")));
    assert!(!missing.status.success());
    assert!(String::from_utf8_lossy(&missing.stderr).contains("voucher status not found"));

    let unpaired = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["comprobantes", "situacion"])
        .arg(&fixture.states)
        .arg(&fixture.journal)
        .args(["2025", "01", "00"])
        .output()
        .unwrap();
    assert!(!unpaired.status.success());
    assert!(String::from_utf8_lossy(&unpaired.stderr).contains("usage:"));
    fs::remove_dir_all(fixture.directory).unwrap();
}
