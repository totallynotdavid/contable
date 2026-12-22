use std::{
    fs,
    path::Path,
    process::{Command, Output},
    sync::atomic::{AtomicU64, Ordering},
};

static NEXT_FIXTURE: AtomicU64 = AtomicU64::new(0);

struct Fixture {
    dir: std::path::PathBuf,
    annexes: std::path::PathBuf,
    costs: std::path::PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let dir = loop {
            let candidate = std::env::temp_dir().join(format!(
                "contable-ctgyp11-{}-{}",
                std::process::id(),
                NEXT_FIXTURE.fetch_add(1, Ordering::Relaxed)
            ));
            match fs::create_dir(&candidate) {
                Ok(()) => break candidate,
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(error) => panic!("create CTGYP11 fixture {}: {error}", candidate.display()),
            }
        };
        let annexes = dir.join("annexes.csv");
        fs::write(
            &annexes,
            "type,code,name,reference,ruc,currency,status\nL,L001,Linea 001,,,,\nL,L002,Linea 002,,,,\n",
        )
        .unwrap();
        let costs = dir.join("costs.csv");
        fs::write(
            &costs,
            concat!(
                "CT_CUENTA,CT_CENCOS,CT_FECPRO2,CT_MNDEBE,CT_MNHABER,CT_USDEBE,CT_USHABER,_deleted\n",
                "601,L001,202401,10.00,0.00,3.00,0.00,false\n",
                "601,L001,202401,2.50,1.00,0.00,0.00,false\n",
                "601,L001,202402,0.00,4.00,0.00,1.00,false\n",
                "601,L001,202403,90.00,0.00,0.00,0.00,false\n",
                "601,L001,202301,70.00,0.00,0.00,0.00,false\n",
                "601,L002,202401,50.00,0.00,0.00,0.00,false\n",
                "601,L001,202401,100.00,0.00,0.00,0.00,true\n",
            ),
        )
        .unwrap();
        Self {
            dir,
            annexes,
            costs,
        }
    }

    fn run(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_contable"))
            .args(args)
            .current_dir(&self.dir)
            .output()
            .unwrap()
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

fn compile_report(data: &Path, pdf: &Path) -> Output {
    Command::new("typst")
        .args(["compile", "--root", "/", "--input"])
        .arg(format!("data={}", data.display()))
        .arg(format!(
            "{}/reports/ctgyp11.typ",
            env!("CARGO_MANIFEST_DIR")
        ))
        .arg(pdf)
        .output()
        .unwrap()
}

#[test]
fn emits_year_to_cutoff_line_movements_and_renders_typst() {
    let fixture = Fixture::new();
    let output = fixture.run(&[
        "ctgyp11",
        "movimientos",
        fixture.annexes.to_str().unwrap(),
        fixture.costs.to_str().unwrap(),
        "202402",
        "MN",
        "L001",
    ]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );

    let csv_text = String::from_utf8(output.stdout).unwrap();
    let mut reader = csv::Reader::from_reader(csv_text.as_bytes());
    let headers = reader.headers().unwrap().clone();
    let rows = reader.records().collect::<Result<Vec<_>, _>>().unwrap();
    let column = |name: &str| headers.iter().position(|header| header == name).unwrap();
    assert_eq!(rows.len(), 5);
    assert_eq!(&rows[0][column("record_type")], "meta");
    assert_eq!(&rows[0][column("parity")], "partial");
    assert_eq!(&rows[0][column("initial_period")], "202401");
    assert_eq!(&rows[0][column("final_period")], "202402");
    assert_eq!(&rows[1][column("period")], "202401");
    assert_eq!(&rows[1][column("account")], "601");
    assert_eq!(&rows[1][column("debit")], "12.50");
    assert_eq!(&rows[1][column("credit")], "1.00");
    assert_eq!(&rows[2][column("record_type")], "total");
    assert_eq!(&rows[3][column("period")], "202402");
    assert_eq!(&rows[3][column("debit")], "0.00");
    assert_eq!(&rows[3][column("credit")], "4.00");
    assert_eq!(&rows[4][column("record_type")], "total");

    let csv_path = fixture.dir.join("ctgyp11.csv");
    fs::write(&csv_path, csv_text).unwrap();
    let pdf_path = fixture.dir.join("ctgyp11.pdf");
    let rendered = compile_report(&csv_path, &pdf_path);
    assert!(
        rendered.status.success(),
        "{}",
        String::from_utf8_lossy(&rendered.stderr)
    );
    assert!(pdf_path.exists());
}

#[test]
fn rejects_an_invalid_cutoff_period() {
    let fixture = Fixture::new();
    let output = fixture.run(&[
        "ctgyp11",
        "movimientos",
        fixture.annexes.to_str().unwrap(),
        fixture.costs.to_str().unwrap(),
        "202413",
        "MN",
        "L001",
    ]);
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("between 01 and 12"));
}
