use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    sync::atomic::{AtomicU64, Ordering},
};

static NEXT_FIXTURE: AtomicU64 = AtomicU64::new(0);

const BANKS: &str = concat!(
    "code,description,bank_name,account_number,currency,financial_entity,report_account_type,report_order,ledger_account\n",
    "011,Cuenta corriente,Banco Uno,001-0001,MN,002,1,,10401\n",
);
const CHEQUES: &str = concat!(
    "_deleted,CH_CNUMCTA,CH_DFECCHE,CH_CNUMCHE,CH_NIMPOCH,CH_CCODMON,CH_CNOMCHE,CH_CVANEXO,CH_CCODIGO,CH_CESTADO,CH_CSITUAC,CH_CSUBDIA,CH_CNUMCOM,CH_CCONCEP,CH_CUSUARI,CH_DFECDIF\n",
    "false,011,20250102,0001,75.50,MN,Proveedor Uno,P,001,P,P,EG,000,Abono por servicios,ANA,20241231\n",
    "false,011,20250103,0002,125.00,MN,Proveedor Dos,P,001,P,P,EG,001,Compra,ANA,20241231\n",
);
const JOURNAL: &str = concat!(
    "date,subjournal,voucher,sequence,account,annex,cost_center,area,document_type,document_number,document_reference_2_type,document_reference_2_number,currency,side,amount,memo\n",
    "2025-01-02,EG,000,1,10401,011,,, ,,,,MN,H,75.50,Cheque emitido\n",
    "2025-01-02,EG,000,2,63101,P001,01,02,FT,F002,,,MN,D,75.50,Servicio profesional\n",
    "2025-01-03,EG,001,1,10401,011,,,,,,,MN,H,125.00,Cheque emitido\n",
);
const ANNEXES: &str = concat!(
    "type,code,name,reference,ruc,currency,status\n",
    "P,001,Proveedor Uno,001,20100000001,MN,A\n",
);
const ACCOUNTS: &str = concat!(
    "code,name,type,annex_type\n",
    "10401,Banco Uno,A,\n",
    "63101,Servicios profesionales,G,P\n",
);
const FORMAT: &str = concat!(
    "control,row,column,value_type,display_format,width,field_state,field_kind,label\n",
    "txtNUMCHE,000,000,,,,V,C,\n",
    "txtFECCHE,000,010,D,DD/MM/CCYY,,V,H,\n",
    "txtNOMCIA,000,070,,,12,V,H,\n",
    "txtLINEAS,000,050,,,8,V,A,\n",
    "txtNOMCHE,001,000,,,,V,H,\n",
    "X35,002,000,,,32,V,X,CUENTA ANEXO DEBE HABER\n",
    "txtNOMCTA,003,000,,,12,V,D,\n",
    "txtCUENTA,003,013,,,8,V,D,\n",
    "txtCARGO,003,022,N,\"#,###,###.##\",,V,D,\n",
    "txtABONO,003,038,N,\"#,###,###.##\",,V,D,\n",
    "txtTOTCAR,005,000,N,\"#,###,###.##\",,V,T,\n",
    "txtTOTABO,005,020,N,\"#,###,###.##\",,V,T,\n",
);

struct Fixture {
    directory: PathBuf,
    cheques: PathBuf,
    banks: PathBuf,
    journal: PathBuf,
    annexes: PathBuf,
    accounts: PathBuf,
    format: PathBuf,
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.directory);
    }
}

fn fixture() -> Fixture {
    let directory = loop {
        let candidate = std::env::temp_dir().join(format!(
            "contable-ctcheq05-{}-{}",
            std::process::id(),
            NEXT_FIXTURE.fetch_add(1, Ordering::Relaxed)
        ));
        match fs::create_dir(&candidate) {
            Ok(()) => break candidate,
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => panic!("create CTCHEQ05 fixture {}: {error}", candidate.display()),
        }
    };
    let fixture = Fixture {
        cheques: directory.join("PCH01.csv"),
        banks: directory.join("bank-accounts.csv"),
        journal: directory.join("journal.csv"),
        annexes: directory.join("annexes.csv"),
        accounts: directory.join("accounts.csv"),
        format: directory.join("cheque-format.csv"),
        directory,
    };
    fs::write(&fixture.cheques, CHEQUES).unwrap();
    fs::write(&fixture.banks, BANKS).unwrap();
    fs::write(&fixture.journal, JOURNAL).unwrap();
    fs::write(&fixture.annexes, ANNEXES).unwrap();
    fs::write(&fixture.accounts, ACCOUNTS).unwrap();
    fs::write(&fixture.format, FORMAT).unwrap();
    fixture
}

fn run(fixture: &Fixture, density: Option<&str>) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_contable"));
    command
        .args(["ctcheq05"])
        .arg(&fixture.cheques)
        .arg(&fixture.banks)
        .arg(&fixture.journal)
        .arg(&fixture.annexes)
        .arg(&fixture.accounts)
        .arg(&fixture.format)
        .args(["011", "0001", "0001"]);
    if let Some(density) = density {
        command.arg(density);
    }
    command.output().unwrap()
}

fn success(output: Output) -> String {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap()
}

#[test]
fn renders_the_active_format_controls_and_voucher_details_as_positioned_csv() {
    let fixture = fixture();
    let csv = success(run(&fixture, None));
    let mut reader = csv::Reader::from_reader(csv.as_bytes());
    let headers = reader.headers().unwrap().clone();
    let rows: Vec<_> = reader.records().collect::<Result<_, _>>().unwrap();
    let field = |name: &str| headers.iter().position(|header| header == name).unwrap();
    let kind = field("record_type");
    let line = field("line_text");
    let number = field("line_number");
    let parity = field("parity");
    let unmapped = field("unmapped_controls");
    let density = field("characters_per_inch");
    assert_eq!(&rows[0][density], "12");
    assert!(rows[0][unmapped].contains("txtNOMCIA"));
    assert!(rows[0][unmapped].contains("txtLINEAS"));
    let lines: Vec<_> = rows.iter().filter(|row| &row[kind] == "line").collect();
    assert_eq!(lines.len(), 6);
    assert!(rows.iter().all(|row| &row[parity] == "partial"));
    assert_eq!(&lines[0][number], "0");
    assert!(lines[0][line].starts_with("0001      02/01/2025"));
    assert!(lines[1][line].starts_with("Proveedor Uno"));
    assert!(lines[2][line].starts_with("CUENTA ANEXO DEBE HABER"));
    assert!(lines[3][line].starts_with("Banco Uno"));
    assert!(lines[3][line].contains("75.50"));
    assert!(lines[4][line].starts_with("Servicios pr"));
    assert!(lines[4][line].contains("75.50"));
    assert!(lines[5][line].contains("75.50"));
    assert_eq!(fs::read_to_string(&fixture.cheques).unwrap(), CHEQUES);
    assert_eq!(fs::read_to_string(&fixture.banks).unwrap(), BANKS);
    assert_eq!(fs::read_to_string(&fixture.journal).unwrap(), JOURNAL);
    assert_eq!(fs::read_to_string(&fixture.annexes).unwrap(), ANNEXES);
    assert_eq!(fs::read_to_string(&fixture.accounts).unwrap(), ACCOUNTS);
    assert_eq!(fs::read_to_string(&fixture.format).unwrap(), FORMAT);
}

#[test]
fn accepts_only_recovered_printer_densities() {
    let fixture = fixture();
    let output = run(&fixture, Some("11"));
    assert!(!output.status.success());
    assert!(
        String::from_utf8_lossy(&output.stderr)
            .contains("characters per inch must be 10, 12, 15, or 20")
    );
    assert!(output.stdout.is_empty());
}

#[test]
fn renders_the_custom_cheque_voucher_with_typst() {
    let fixture = fixture();
    let csv = fixture.directory.join("ctcheq05.csv");
    let pdf = fixture.directory.join("ctcheq05.pdf");
    let output = run(&fixture, Some("12"));
    assert!(output.status.success());
    fs::write(&csv, output.stdout).unwrap();
    let rendered = Command::new("typst")
        .args(["compile", "--root", "/", "--input"])
        .arg(format!("data={}", csv.display()))
        .arg(format!(
            "{}/reports/ctcheq05.typ",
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
        "0001",
        "02/01/2025",
        "Proveedor Uno",
        "CUENTA ANEXO DEBE HABER",
        "Controles sin mapa: txtLINEAS; txtNOMCIA",
        "Paridad parcial",
    ] {
        assert!(text.contains(expected), "missing {expected:?}: {text}");
    }
    let date_position = text
        .find("02/01/2025")
        .expect("selected cheque date is rendered");
    let payee_position = text
        .find("Proveedor Uno")
        .expect("selected cheque payee is rendered");
    assert!(
        date_position < payee_position,
        "voucher lines render in order"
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
