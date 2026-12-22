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
            "contable-voucher-bimonetary-{}-{id}",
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
            "date,subjournal,voucher,status,finalized_hash,description\n",
            "2025-01-02,01,000001,P,,Venta de café\n",
            "2025-01-10,01,000002,P,,Pendiente\n",
        ),
    )
    .unwrap();
    fs::write(
        &journal,
        concat!(
            "date,subjournal,voucher,currency,account,side,amount,memo\n",
            "2025-01-02,01,000001,MN,101,D,100.00,áéx MN debe\n",
            "2025-01-02,01,000001,MN,201,H,100.00,Glosa MN haber\n",
            "2025-01-02,01,000001,US,101,D,25.00,Glosa US debe\n",
            "2025-01-02,01,000001,US,201,H,25.00,Glosa US haber\n",
            "2025-01-10,01,000002,MN,101,D,12.50,En espera MN\n",
            "2025-01-10,01,000002,US,101,D,3.00,En espera US\n",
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

fn bimoneda(
    fixture: &Fixture,
    start: &str,
    end: &str,
    signatures: &str,
    mode: &str,
    glosa: &str,
) -> Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["comprobantes", "bimoneda"])
        .arg(&fixture.states)
        .arg(&fixture.journal)
        .args(["01", start, end, signatures, mode, glosa])
        .output()
        .unwrap()
}

fn ctmovi28(
    fixture: &Fixture,
    start: &str,
    end: &str,
    signatures: &str,
    mode: &str,
    glosa: &str,
) -> Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ctmovi28"])
        .arg(&fixture.states)
        .arg(&fixture.journal)
        .args(["01", start, end, signatures, mode, glosa])
        .output()
        .unwrap()
}

fn compile(data: &Path, pdf: &Path) -> Output {
    Command::new("typst")
        .args(["compile", "--root", "/", "--input"])
        .arg(format!("data={}", data.display()))
        .arg(format!(
            "{}/reports/comprobantes-bimoneda.typ",
            env!("CARGO_MANIFEST_DIR")
        ))
        .arg(pdf)
        .output()
        .unwrap()
}

#[test]
fn selects_subjournal_range_and_renders_persisted_currency_amounts() {
    let fixture = fixture();
    let output = bimoneda(&fixture, "000001", "000001", "3", "completa", "2");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let text = String::from_utf8(output.stdout.clone()).unwrap();
    assert!(text.contains("criteria,partial,,01,,,,,,,,,3,completa,2,000001,000001"));
    assert!(text.contains("voucher,,2025-01-02,01,000001,F,Venta de café"));
    assert!(!text.contains("000002"));

    let mut reader = csv::Reader::from_reader(output.stdout.as_slice());
    let headers = reader.headers().unwrap().clone();
    let record_type = headers
        .iter()
        .position(|name| name == "record_type")
        .unwrap();
    let currency = headers.iter().position(|name| name == "currency").unwrap();
    let amount = headers.iter().position(|name| name == "amount").unwrap();
    let memo = headers.iter().position(|name| name == "memo").unwrap();
    let details = reader
        .records()
        .map(Result::unwrap)
        .filter(|row| &row[record_type] == "detail")
        .collect::<Vec<_>>();
    assert_eq!(details.len(), 4);
    assert_eq!(&details[0][currency], "MN");
    assert_eq!(&details[0][amount], "100.00");
    assert_eq!(&details[0][memo], "áé");
    assert_eq!(&details[2][currency], "US");
    assert_eq!(&details[2][amount], "25.00");

    let legacy_route = ctmovi28(&fixture, "000001", "000001", "3", "completa", "2");
    assert!(
        legacy_route.status.success(),
        "{}",
        String::from_utf8_lossy(&legacy_route.stderr)
    );
    assert_eq!(legacy_route.stdout, output.stdout);

    for mode in ["completa", "media"] {
        let mode_output = if mode == "completa" {
            legacy_route.stdout.clone()
        } else {
            let media = ctmovi28(&fixture, "000001", "000001", "3", mode, "2");
            assert!(
                media.status.success(),
                "{}",
                String::from_utf8_lossy(&media.stderr)
            );
            media.stdout
        };
        let csv = fixture.directory.join(format!("bimoneda-{mode}.csv"));
        fs::write(&csv, &mode_output).unwrap();
        let pdf = fixture.directory.join(format!("bimoneda-{mode}.pdf"));
        let rendered = compile(&csv, &pdf);
        assert!(
            rendered.status.success(),
            "{}",
            String::from_utf8_lossy(&rendered.stderr)
        );
        assert!(fs::metadata(pdf).unwrap().len() > 0);
    }
}

#[test]
fn preserves_empty_ranges_and_rejects_invalid_options_or_changed_finalized_rows() {
    let fixture = fixture();
    let empty = ctmovi28(&fixture, "000003", "000004", "1", "completa", "0");
    assert!(empty.status.success());
    assert!(String::from_utf8_lossy(&empty.stdout).contains("criteria,partial"));

    for (signatures, mode, glosa) in [
        ("0", "completa", "4"),
        ("1", "full", "4"),
        ("1", "media", "-1"),
    ] {
        let invalid = ctmovi28(&fixture, "000001", "000001", signatures, mode, glosa);
        assert!(!invalid.status.success());
        assert!(invalid.stdout.is_empty());
    }

    let journal = fs::read_to_string(&fixture.journal).unwrap();
    fs::write(
        &fixture.journal,
        journal.replace("MN,101,D,100.00", "MN,101,D,99.00"),
    )
    .unwrap();
    let changed = ctmovi28(&fixture, "000001", "000001", "1", "completa", "4");
    assert!(!changed.status.success());
    assert!(String::from_utf8_lossy(&changed.stderr).contains("changed since finalization"));
    assert!(changed.stdout.is_empty());
}
