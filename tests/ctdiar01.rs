use std::{
    fs,
    io::ErrorKind,
    path::PathBuf,
    process::{Command, Output},
    sync::atomic::{AtomicU64, Ordering},
};

static NEXT_FIXTURE: AtomicU64 = AtomicU64::new(0);

struct Fixture(PathBuf);

impl Fixture {
    fn new() -> Self {
        let dir = loop {
            let dir = std::env::temp_dir().join(format!(
                "contable-ctdiar01-{}-{}",
                std::process::id(),
                NEXT_FIXTURE.fetch_add(1, Ordering::Relaxed)
            ));
            match fs::create_dir(&dir) {
                Ok(()) => break dir,
                Err(error) if error.kind() == ErrorKind::AlreadyExists => continue,
                Err(error) => panic!("create CTDIAR01 fixture: {error}"),
            }
        };
        fs::write(
            dir.join("accounts.csv"),
            "code,name,type\n101,Caja,A\n201,Capital,P\n",
        )
        .unwrap();
        fs::write(
            dir.join("subjournals.csv"),
            "code,name\n01,Diario\n02,Otros\n",
        )
        .unwrap();
        fs::write(
            dir.join("journal.csv"),
            concat!(
                "date,subjournal,voucher,account,side,mn_amount,us_amount\n",
                "2024-06-12,01,000123,201,H,125.00,35.00\n",
                "2024-06-12,01,000123,101,D,125.00,35.00\n",
                "2024-06-12,02,000124,101,D,80.00,20.00\n",
                "2024-06-12,02,000124,201,H,80.00,20.00\n",
            ),
        )
        .unwrap();
        Self(dir)
    }

    fn emit(&self, options: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_contable"))
            .current_dir(&self.0)
            .args([
                "ctdiar01",
                "journal.csv",
                "accounts.csv",
                "subjournals.csv",
                "01",
                "01",
            ])
            .args(options)
            .output()
            .unwrap()
    }

    fn render(&self, workpaper: &[u8], options: &[&str]) -> String {
        let csv = self.0.join("diario.csv");
        let pdf = self.0.join("diario.pdf");
        fs::write(&csv, workpaper).unwrap();
        let template = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("reports/ctdiar01.typ");
        let output = Command::new("typst")
            .args(["compile", "--root", "/", "--input"])
            .arg(format!("data={}", csv.display()))
            .args([
                "--input",
                "subjournal-start=01",
                "--input",
                "subjournal-end=01",
            ])
            .args(options)
            .arg(template)
            .arg(&pdf)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let output = Command::new("pdftotext")
            .arg("-layout")
            .arg(pdf)
            .arg("-")
            .output()
            .unwrap();
        String::from_utf8(successful_stdout(output)).unwrap()
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn successful_stdout(output: Output) -> Vec<u8> {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    output.stdout
}

#[test]
fn defaults_to_bimonetary_totals_and_accepts_explicit_overrides() {
    let fixture = Fixture::new();
    let default = successful_stdout(fixture.emit(&[]));
    assert_eq!(default, successful_stdout(fixture.emit(&["S"])));

    let debit = "detail,2024-06-12,01,000123,101,Caja,125.00,0.00,35.00,0.00,partial,01,01,";
    let credit = "detail,2024-06-12,01,000123,201,Capital,0.00,125.00,0.00,35.00,partial,01,01,";
    let total = "voucher_total,2024-06-12,01,000123,,Total comprobante,125.00,125.00,35.00,35.00,partial,01,01,S";
    let default_csv = std::str::from_utf8(&default).unwrap();
    assert_eq!(
        default_csv.lines().skip(2).collect::<Vec<_>>(),
        [format!("{debit}S"), format!("{credit}S"), total.to_owned()]
    );

    let without_totals = successful_stdout(fixture.emit(&["N"]));
    assert_eq!(
        std::str::from_utf8(&without_totals)
            .unwrap()
            .lines()
            .skip(2)
            .collect::<Vec<_>>(),
        [format!("{debit}N"), format!("{credit}N")]
    );

    let default_pdf = fixture.render(&default, &[]);
    assert!(default_pdf.find("Caja").unwrap() < default_pdf.find("Capital").unwrap());
    let total_line = default_pdf
        .lines()
        .find(|line| line.contains("Total comprobante"))
        .unwrap();
    assert_eq!(total_line.matches("125.00").count(), 2);
    assert_eq!(total_line.matches("35.00").count(), 2);
    assert!(default_pdf.contains("Trabajo parcial"));
    let without_totals_pdf = fixture.render(&without_totals, &["--input", "voucher-totals=N"]);
    assert!(without_totals_pdf.contains("125.00"));
    assert!(without_totals_pdf.contains("35.00"));
    assert!(!without_totals_pdf.contains("Total comprobante"));
    assert!(without_totals_pdf.contains("Trabajo parcial"));
}

#[test]
fn rejects_unbalanced_vouchers_outside_the_subjournal_range() {
    let fixture = Fixture::new();
    let path = fixture.0.join("journal.csv");
    let journal = fs::read_to_string(&path).unwrap();
    fs::write(
        &path,
        journal.replace("201,H,80.00,20.00", "201,H,79.00,20.00"),
    )
    .unwrap();
    let output = fixture.emit(&[]);
    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    assert!(String::from_utf8_lossy(&output.stderr).contains("unbalanced voucher"));
}
