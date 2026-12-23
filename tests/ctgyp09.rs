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
                "contable-ctgyp09-{}-{}",
                std::process::id(),
                NEXT_FIXTURE.fetch_add(1, Ordering::Relaxed)
            ));
            match fs::create_dir(&candidate) {
                Ok(()) => break candidate,
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(error) => panic!("create CTGYP09 fixture {}: {error}", candidate.display()),
            }
        };
        let annexes = dir.join("annexes.csv");
        fs::write(
            &annexes,
            concat!(
                "type,code,name,reference,ruc,currency,status\n",
                "L,L002,Linea 002,,,,\n",
                "C,0000,Clientes varios,,,,\n",
                "L,L001,Linea 001,,,,\n",
            ),
        )
        .unwrap();
        let costs = dir.join("costs.csv");
        fs::write(
            &costs,
            concat!(
                "CT_CUENTA,CT_CENCOS,CT_FECPRO2,CT_MNDEBE,CT_MNHABER,CT_USDEBE,CT_USHABER,_deleted\n",
                "601,L001,202401,10.00,1.00,4.00,0.50,false\n",
                "601,L001,202402,3.50,2.00,0.00,1.25,false\n",
                "602,L001,202402,5.00,0.00,0.00,0.00,false\n",
                "601,L002,202402,99.00,0.00,0.00,0.00,false\n",
                "601,L001,202403,100.00,0.00,0.00,0.00,false\n",
                "601,L001,202301,70.00,0.00,0.00,0.00,false\n",
                "601,L001,202402,1000.00,0.00,0.00,0.00,true\n",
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
            "{}/reports/ctgyp09.typ",
            env!("CARGO_MANIFEST_DIR")
        ))
        .arg(pdf)
        .output()
        .unwrap()
}

fn pdf_text(pdf: &Path) -> String {
    let output = Command::new("pdftotext")
        .args(["-layout"])
        .arg(pdf)
        .arg("-")
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap()
}

#[test]
fn lists_only_type_l_lines_through_the_ctgyp09_route() {
    let fixture = Fixture::new();
    let source_before = fs::read(&fixture.annexes).unwrap();
    let output = fixture.run(&["ctgyp09", "lineas", fixture.annexes.to_str().unwrap()]);

    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "code,name\nL001,Linea 001\nL002,Linea 002\n"
    );
    assert_eq!(fs::read(&fixture.annexes).unwrap(), source_before);
}

#[test]
fn emits_month_and_year_to_month_values_and_renders_partial_report() {
    let fixture = Fixture::new();
    let costs_before = fs::read(&fixture.costs).unwrap();
    let output = fixture.run(&[
        "ctgyp09",
        "movimientos",
        fixture.costs.to_str().unwrap(),
        "2024-02",
        "MN",
        "L001",
        "ambos",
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
    let detail = |account: &str, scope: &str| {
        rows.iter()
            .find(|row| {
                row.get(column("record_type")) == Some("detail")
                    && row.get(column("account")) == Some(account)
                    && row.get(column("scope")) == Some(scope)
            })
            .unwrap()
    };
    let total = |scope: &str| {
        rows.iter()
            .find(|row| {
                row.get(column("record_type")) == Some("total")
                    && row.get(column("scope")) == Some(scope)
            })
            .unwrap()
    };

    assert_eq!(rows.len(), 7);
    assert_eq!(&rows[0][column("parity")], "partial");
    assert_eq!(&rows[0][column("month")], "2024-02");
    assert_eq!(&rows[0][column("currency")], "MN");
    assert_eq!(&rows[0][column("line_code")], "L001");
    assert_eq!(&detail("601", "mes")[column("debit")], "3.50");
    assert_eq!(&detail("601", "mes")[column("credit")], "2.00");
    assert_eq!(&detail("601", "acumulado")[column("debit")], "13.50");
    assert_eq!(&detail("601", "acumulado")[column("credit")], "3.00");
    assert_eq!(&detail("602", "mes")[column("debit")], "5.00");
    assert_eq!(&detail("602", "acumulado")[column("debit")], "5.00");
    assert_eq!(&total("mes")[column("debit")], "8.50");
    assert_eq!(&total("mes")[column("credit")], "2.00");
    assert_eq!(&total("acumulado")[column("debit")], "18.50");
    assert_eq!(&total("acumulado")[column("credit")], "3.00");

    let csv_path = fixture.dir.join("ctgyp09.csv");
    fs::write(&csv_path, csv_text).unwrap();
    let pdf_path = fixture.dir.join("ctgyp09.pdf");
    let rendered = compile_report(&csv_path, &pdf_path);
    assert!(
        rendered.status.success(),
        "{}",
        String::from_utf8_lossy(&rendered.stderr)
    );
    let text = pdf_text(&pdf_path);
    assert!(text.contains("Estado de ganancias y pérdidas por línea"));
    assert!(text.contains("L001"));
    assert!(text.contains("13.50"));
    assert!(text.contains("Trabajo parcial"));
    assert_eq!(fs::read(&fixture.costs).unwrap(), costs_before);
}

#[test]
fn rejects_an_unmatched_line_without_emitting_csv() {
    let fixture = Fixture::new();
    let output = fixture.run(&[
        "ctgyp09",
        "movimientos",
        fixture.costs.to_str().unwrap(),
        "2024-02",
        "MN",
        "L999",
        "mes",
    ]);

    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    assert!(String::from_utf8_lossy(&output.stderr).contains("no CTCOST rows match"));
}

#[test]
fn selects_us_amounts_and_accumulated_scope() {
    let fixture = Fixture::new();
    let output = fixture.run(&[
        "ctgyp09",
        "movimientos",
        fixture.costs.to_str().unwrap(),
        "2024-02",
        "US",
        "L001",
        "acumulado",
    ]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );

    let mut reader = csv::Reader::from_reader(output.stdout.as_slice());
    let headers = reader.headers().unwrap().clone();
    let rows = reader.records().collect::<Result<Vec<_>, _>>().unwrap();
    let column = |name: &str| headers.iter().position(|header| header == name).unwrap();
    let account = rows
        .iter()
        .find(|row| row.get(column("account")) == Some("601"))
        .unwrap();
    assert_eq!(&account[column("scope")], "acumulado");
    assert_eq!(&account[column("debit")], "4.00");
    assert_eq!(&account[column("credit")], "1.75");
    assert!(
        rows.iter()
            .all(|row| row.get(column("scope")) != Some("mes"))
    );
}
