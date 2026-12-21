use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

static NEXT_FIXTURE: AtomicU64 = AtomicU64::new(0);

struct Fixture {
    directory: PathBuf,
    rates: PathBuf,
    original_rates: Vec<u8>,
}

fn fixture() -> Fixture {
    let sequence = NEXT_FIXTURE.fetch_add(1, Ordering::Relaxed);
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let directory = std::env::temp_dir().join(format!(
        "contable-ctpdb04-{}-{nonce}-{sequence}",
        std::process::id()
    ));
    fs::create_dir(&directory).unwrap();

    let rates = directory.join("rates.csv");
    let contents = concat!(
        "date,currency,buy,sell\n",
        "2025-01-15,US,4.0055,4.0065\n",
        "2024-12-31,US,3.5000,3.6000\n",
        "2025-01-05,MN,3.6500,3.7000\n",
        "2025-01-02,US,3.7125,3.7234\n",
    );
    fs::write(&rates, contents).unwrap();
    Fixture {
        directory,
        rates,
        original_rates: contents.as_bytes().to_vec(),
    }
}

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(args)
        .output()
        .unwrap()
}

fn emit(fixture: &Fixture, month: &str) -> Output {
    run(&[
        "ctpdb04",
        fixture.rates.to_str().unwrap(),
        month,
        "20100017491",
    ])
}

fn export(fixture: &Fixture, output_dir: &Path) -> Output {
    run(&[
        "ctpdb04",
        "exportar",
        fixture.rates.to_str().unwrap(),
        "2025-01",
        "20100017491",
        output_dir.to_str().unwrap(),
    ])
}

fn assert_success(output: &Output) {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn public_routes_select_render_and_export_monthly_us_rates() {
    let fixture = fixture();
    let report = emit(&fixture, "2025-01");
    assert_success(&report);

    let mut reader = csv::Reader::from_reader(report.stdout.as_slice());
    assert_eq!(
        reader.headers().unwrap().iter().collect::<Vec<_>>(),
        [
            "record_type",
            "parity",
            "period",
            "company_ruc",
            "pdb_filename",
            "date",
            "currency",
            "buy",
            "sell",
        ]
    );
    let rows = reader.records().map(Result::unwrap).collect::<Vec<_>>();
    assert_eq!(rows.len(), 3);
    assert_eq!(rows[0].get(0), Some("criteria"));
    assert_eq!(rows[0].get(1), Some("partial"));
    assert_eq!(rows[0].get(2), Some("2025-01"));
    assert_eq!(rows[0].get(4), Some("20100017491.tc"));
    assert_eq!(
        rows[1].iter().collect::<Vec<_>>(),
        [
            "rate",
            "partial",
            "2025-01",
            "20100017491",
            "20100017491.tc",
            "2025-01-02",
            "US",
            "3.7125",
            "3.7234",
        ]
    );
    assert_eq!(rows[2].get(5), Some("2025-01-15"));
    assert_eq!(rows[2].get(6), Some("US"));
    assert_eq!(rows[2].get(7), Some("4.0055"));
    assert_eq!(rows[2].get(8), Some("4.0065"));

    if Command::new("typst").arg("--version").output().is_ok() {
        let report_csv = fixture.directory.join("ctpdb04.csv");
        let template = fixture.directory.join("ctpdb04.typ");
        let pdf = fixture.directory.join("ctpdb04.pdf");
        fs::write(&report_csv, &report.stdout).unwrap();
        fs::copy(
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("reports/ctpdb04.typ"),
            &template,
        )
        .unwrap();
        let rendered = Command::new("typst")
            .args(["compile", "--root", ".", "--input"])
            .arg("data=ctpdb04.csv")
            .arg("ctpdb04.typ")
            .arg("ctpdb04.pdf")
            .current_dir(&fixture.directory)
            .output()
            .unwrap();
        assert_success(&rendered);
        assert!(fs::read(&pdf).unwrap().starts_with(b"%PDF-"));

        let extracted = Command::new("pdftotext")
            .args(["-layout"])
            .arg(&pdf)
            .arg("-")
            .output()
            .unwrap();
        assert_success(&extracted);
        let text = String::from_utf8_lossy(&extracted.stdout);
        assert!(text.contains("PDB Tipos de Cambio"));
        assert!(text.contains("20100017491.tc"));
        assert!(text.contains("3.7125"));
        assert!(text.contains("Vista parcial de revisión"));
    }

    let output_dir = fixture.directory.join("export");
    fs::create_dir(&output_dir).unwrap();
    let exported = export(&fixture, &output_dir);
    assert_success(&exported);
    let target = output_dir.join("20100017491.tc");
    assert_eq!(
        fs::read(&target).unwrap(),
        b"02/01/2025|3.713|3.723|\r\n15/01/2025|4.006|4.007|\r\n"
    );
    assert_eq!(
        String::from_utf8(exported.stdout).unwrap(),
        format!("{}\n", target.display())
    );

    let protected = output_dir.join("20100017491.tc");
    let before = fs::read(&protected).unwrap();
    let rejected = export(&fixture, &output_dir);
    assert!(!rejected.status.success());
    assert!(String::from_utf8_lossy(&rejected.stderr).contains("cannot create"));
    assert_eq!(fs::read(protected).unwrap(), before);
    assert_eq!(fs::read(&fixture.rates).unwrap(), fixture.original_rates);

    let missing = emit(&fixture, "2025-02");
    assert!(!missing.status.success());
    assert!(String::from_utf8_lossy(&missing.stderr).contains("no US exchange rates"));
    fs::remove_dir_all(fixture.directory).unwrap();
}
