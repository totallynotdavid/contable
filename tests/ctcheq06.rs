use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    sync::atomic::{AtomicU64, Ordering},
};

static NEXT_FIXTURE: AtomicU64 = AtomicU64::new(0);

const BANKS: &str = concat!(
    "code,description,bank_name,account_number,currency,financial_entity,report_account_type,report_order,ledger_account\n",
    "011,Cuenta corriente,Banco Uno,001-0001,MN,002,1,,10401\n",
);

const CHEQUES: &str = concat!(
    "_deleted,CH_CNUMCTA,CH_DFECCHE,CH_CNUMCHE,CH_NIMPOCH,CH_CCODMON,CH_CNOMCHE,CH_CVANEXO,CH_CCODIGO,CH_CESTADO,CH_CSITUAC,CH_CSUBDIA,CH_CNUMCOM\n",
    "false,011,20250103,0002,125.00,MN,Proveedor Dos,P,001,E,A,EG,001\n",
    "false,011,20250102,0001,75.50,MN,Proveedor Uno,P,001,P,P,EG,000\n",
    "false,011,20250104,0003,30.00,MN,Fuera de rango,,,P,P,EG,003\n",
    "false,012,20250102,0001,50.00,MN,Otra cuenta,P,001,P,P,EG,004\n",
    "true,011,20250103,0002,999.00,MN,Eliminado,P,001,P,P,EG,009\n",
);

const JOURNAL: &str = concat!(
    "date,subjournal,voucher,sequence,account,annex,cost_center,area,document_type,document_number,document_reference_2_type,document_reference_2_number,currency,side,amount,memo\n",
    "2025-01-03,EG,001,1,10401,011,,,,,,,MN,H,125.00,Cheque emitido\n",
    "2025-01-03,EG,001,2,42101,P001,01,02,FT,F001,NC,N001,MN,D,125.00,Factura proveedor\n",
    "2025-01-02,EG,000,1,10401,011,,,,,,,MN,H,75.50,Cheque emitido\n",
    "2025-01-02,EG,000,2,63101,P001,01,02,FT,F002,,,MN,D,75.50,Gasto proveedor\n",
    "2025-01-04,EG,003,1,10401,011,,,,,,,MN,H,30.00,No seleccionado\n",
);

const ANNEXES: &str = concat!(
    "type,code,name,reference,ruc,currency,status\n",
    "P,001,Proveedor Uno,001,20100000001,MN,A\n",
);

struct Fixture {
    directory: PathBuf,
    cheques: PathBuf,
    banks: PathBuf,
    journal: PathBuf,
    annexes: PathBuf,
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.directory);
    }
}

fn fixture() -> Fixture {
    let directory = loop {
        let candidate = std::env::temp_dir().join(format!(
            "contable-ctcheq06-{}-{}",
            std::process::id(),
            NEXT_FIXTURE.fetch_add(1, Ordering::Relaxed)
        ));
        match fs::create_dir(&candidate) {
            Ok(()) => break candidate,
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => panic!("create CTCHEQ06 fixture {}: {error}", candidate.display()),
        }
    };
    let fixture = Fixture {
        cheques: directory.join("PCH01.csv"),
        banks: directory.join("bank-accounts.csv"),
        journal: directory.join("journal.csv"),
        annexes: directory.join("annexes.csv"),
        directory,
    };
    fs::write(&fixture.cheques, CHEQUES).unwrap();
    fs::write(&fixture.banks, BANKS).unwrap();
    fs::write(&fixture.journal, JOURNAL).unwrap();
    fs::write(&fixture.annexes, ANNEXES).unwrap();
    fixture
}

fn run(fixture: &Fixture, start: &str, end: &str) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ctcheq06"])
        .arg(&fixture.cheques)
        .arg(&fixture.banks)
        .arg(&fixture.journal)
        .arg(&fixture.annexes)
        .args(["011", start, end])
        .output()
        .unwrap()
}

#[test]
fn prints_the_inclusive_cheque_range_with_linked_voucher_lines() {
    let fixture = fixture();
    let output = run(&fixture, "0001", "0002");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let mut reader = csv::Reader::from_reader(output.stdout.as_slice());
    let headers = reader.headers().unwrap().clone();
    let rows: Vec<_> = reader.records().collect::<Result<_, _>>().unwrap();
    let field = |name: &str| headers.iter().position(|header| header == name).unwrap();
    let kind = field("record_type");
    let number = field("cheque_number");
    let amount = field("cheque_amount");
    let parity = field("parity");
    let annex_name = field("annex_name");
    let account = field("line_account");
    let side = field("side");
    let total_debit = field("total_debit");
    let total_credit = field("total_credit");
    let cheques: Vec<_> = rows.iter().filter(|row| &row[kind] == "cheque").collect();
    assert_eq!(cheques.len(), 2);
    assert_eq!(&cheques[0][number], "0001");
    assert_eq!(&cheques[0][amount], "75.50");
    assert_eq!(&cheques[0][annex_name], "Proveedor Uno");
    assert_eq!(&cheques[1][number], "0002");
    assert_eq!(&cheques[1][amount], "125.00");
    assert!(rows.iter().all(|row| &row[parity] == "partial"));

    let details: Vec<_> = rows.iter().filter(|row| &row[kind] == "detail").collect();
    assert_eq!(details.len(), 4);
    assert_eq!(&details[0][account], "10401");
    assert_eq!(&details[0][side], "H");
    assert_eq!(&details[1][account], "63101");
    assert_eq!(&details[2][account], "10401");
    assert_eq!(&details[3][account], "42101");

    let totals: Vec<_> = rows.iter().filter(|row| &row[kind] == "total").collect();
    assert_eq!(totals.len(), 2);
    assert_eq!(&totals[0][total_debit], "75.50");
    assert_eq!(&totals[0][total_credit], "75.50");
    assert_eq!(&totals[1][total_debit], "125.00");
    assert_eq!(&totals[1][total_credit], "125.00");
    assert_eq!(fs::read_to_string(&fixture.cheques).unwrap(), CHEQUES);
    assert_eq!(fs::read_to_string(&fixture.banks).unwrap(), BANKS);
    assert_eq!(fs::read_to_string(&fixture.journal).unwrap(), JOURNAL);
    assert_eq!(fs::read_to_string(&fixture.annexes).unwrap(), ANNEXES);
}

#[test]
fn requires_both_cheque_range_endpoints_for_the_selected_bank() {
    let fixture = fixture();
    let output = run(&fixture, "0001", "0999");
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("ending cheque 0999 does not exist"));
    assert!(output.stdout.is_empty());
}

#[test]
fn renders_the_manual_voucher_with_typst() {
    let fixture = fixture();
    let csv = fixture.directory.join("ctcheq06.csv");
    let pdf = fixture.directory.join("ctcheq06.pdf");
    let output = run(&fixture, "0001", "0002");
    assert!(output.status.success());
    fs::write(&csv, output.stdout).unwrap();
    let rendered = Command::new("typst")
        .args(["compile", "--root", "/", "--input"])
        .arg(format!("data={}", csv.display()))
        .arg(format!(
            "{}/reports/ctcheq06.typ",
            env!("CARGO_MANIFEST_DIR")
        ))
        .arg(&pdf)
        .output()
        .unwrap();
    assert!(
        rendered.status.success(),
        "{}",
        String::from_utf8_lossy(&rendered.stderr)
    );
    let text = pdf_text(&pdf);
    for expected in [
        "CTCHEQ06",
        "Cheque: 0001",
        "Proveedor Uno",
        "Estado exportado: P",
        "Situación exportada: P",
        "Gasto proveedor",
        "Total MN",
        "Paridad parcial",
    ] {
        assert!(text.contains(expected), "missing {expected:?}: {text}");
    }
    let first_cheque = text.find("Cheque: 0001").unwrap();
    let second_cheque = text.find("Cheque: 0002").unwrap();
    assert!(
        first_cheque < second_cheque,
        "cheques render in source order"
    );
}

fn pdf_text(pdf: &Path) -> String {
    let output = Command::new("pdftotext")
        .args(["-layout"])
        .arg(pdf)
        .arg("-")
        .output()
        .unwrap();
    assert!(output.status.success());
    String::from_utf8(output.stdout).unwrap()
}
