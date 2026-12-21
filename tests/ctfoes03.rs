use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

static NEXT_FIXTURE: AtomicU64 = AtomicU64::new(0);

const BANKS: &str = "code,description,bank_name,account_number,currency,financial_entity,report_account_type,report_order,ledger_account\n011,Main account,Example Bank,001234567890,MN,001,1,,10401\n";
const DOCUMENT_TYPES: &str = "table,code,name,side\n15,ND,Debit,H\n";
const FORMAT: &str = concat!(
    "FC_CCODIGO,FC_CBLOQUE,FC_CSECUEN,FC_CCONCEP,FC_CNROCOL,FC_CNROFIL,FC_CPOSINI,FC_CPOSFIN,FC_CCONDIC,FC_CVALDEF,FC_CCONSOL\n",
    "M01,C,01,,A,2,,,,,\n",
    "M01,C,02,,B,2,,,,,\n",
    "M01,D,01,Fecha,C,,,,,,\n",
    "M01,D,02,Referencia,D,,,,,,\n",
    "M01,D,03,Tipo Documento,E,,,,,,\n",
    "M01,D,04,Numero Documento,F,,,,,,\n",
    "M01,D,05,Monto Cargo (-),G,,,,,,\n",
    "M01,D,06,Monto Abono (+),H,,,,,,\n",
    "M01,D,07,Saldo,I,,,,,,\n",
);
const CONDITIONS: &str = "FD_CCODIGO,FD_CBLOQUE,FD_CSECUEN,FD_CCORREL,FD_CPALABR,FD_CPALAB2,FD_CCOLVAL,FD_CTIPDAT,FD_CVALDAT,FD_CNROCOL,FD_CPOSINI,FD_CPOSFIN,FD_CCONSOL\n";
const WORKBOOK: &str = concat!(
    ",,,,,,,,\n",
    "001234567890,500.00,,,,,,,\n",
    ",,2025-02-03,Service fee,ND,1001,40.00,0.00,460.00\n",
);

struct Fixture {
    directory: PathBuf,
    banks: PathBuf,
    document_types: PathBuf,
    format: PathBuf,
    conditions: PathBuf,
    workbook: PathBuf,
}

fn fixture() -> Fixture {
    let directory = std::env::temp_dir().join(format!(
        "contable-ctfoes03-{}-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos(),
        NEXT_FIXTURE.fetch_add(1, Ordering::Relaxed)
    ));
    fs::create_dir(&directory).unwrap();
    let fixture = Fixture {
        banks: directory.join("bank-accounts.csv"),
        document_types: directory.join("document-types.csv"),
        format: directory.join("CTFESC.csv"),
        conditions: directory.join("CTFESD.csv"),
        workbook: directory.join("bank-statement.csv"),
        directory,
    };
    fs::write(&fixture.banks, BANKS).unwrap();
    fs::write(&fixture.document_types, DOCUMENT_TYPES).unwrap();
    fs::write(&fixture.format, FORMAT).unwrap();
    fs::write(&fixture.conditions, CONDITIONS).unwrap();
    fs::write(&fixture.workbook, WORKBOOK).unwrap();
    fixture
}

fn command(fixture: &Fixture, action: &str, format: &str) -> Output {
    command_with_options(fixture, action, format, &[])
}

fn command_with_options(fixture: &Fixture, action: &str, format: &str, options: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ctfoes03", action])
        .arg(&fixture.banks)
        .arg(&fixture.document_types)
        .arg("011")
        .arg(&fixture.workbook)
        .arg(&fixture.format)
        .arg(&fixture.conditions)
        .arg(format)
        .args(options)
        .output()
        .unwrap()
}

fn extract_movements(fixture: &Fixture, format: &str, options: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ctfoes02", "extraer-movimientos"])
        .arg(&fixture.workbook)
        .arg(&fixture.format)
        .arg(&fixture.conditions)
        .arg(format)
        .args(options)
        .output()
        .unwrap()
}

fn m03_m04_fixture(format_code: &str) -> Fixture {
    let fixture = fixture();
    let format = concat!(
        "FC_CCODIGO,FC_CBLOQUE,FC_CSECUEN,FC_CCONCEP,FC_CNROCOL,FC_CNROFIL,FC_CPOSINI,FC_CPOSFIN,FC_CCONDIC,FC_CVALDEF,FC_CCONSOL\n",
        "M03,C,01,,A,2,,,,,\n",
        "M03,C,02,,B,2,,,,,\n",
        "M03,D,01,Fecha,C,,,,,,\n",
        "M03,D,02,Referencia,D,,,,,,\n",
        "M03,D,03,Tipo Documento,E,,,,,,\n",
        "M03,D,04,Numero Documento,F,,,,,,\n",
        "M03,D,05,Monto Cargo (-),G,,,,,,\n",
        "M03,D,06,Monto Abono (+),I,,,,,,\n",
        "M03,D,07,Saldo,J,,,,,,\n",
    );
    let conditions = CONDITIONS;
    fs::write(&fixture.format, format.replace("M03", format_code)).unwrap();
    fs::write(&fixture.conditions, conditions).unwrap();
    fs::write(
        &fixture.document_types,
        concat!(
            "table,code,name,side\n",
            "15,ND,Debit,H\n",
            "15,EN,Entry,H\n",
        ),
    )
    .unwrap();
    fs::write(
        &fixture.workbook,
        concat!(
            ",,,,,,,,,\n",
            "001234567890,500.00,,,,,,,,\n",
            ",,2025-02-03,ITF bank fee,EN,1001,40.00,7.50,0.00,460.00\n",
        ),
    )
    .unwrap();
    fixture
}

fn available(program: &str, argument: &str) -> bool {
    Command::new(program)
        .arg(argument)
        .output()
        .is_ok_and(|output| output.status.success())
}

#[test]
fn previews_mapped_workbook_rows_and_renders_typst_report() {
    let fixture = fixture();
    let output = command(&fixture, "previsualizar", "M01");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let mut reader = csv::Reader::from_reader(output.stdout.as_slice());
    assert_eq!(
        reader.headers().unwrap().iter().collect::<Vec<_>>(),
        [
            "item",
            "source_row",
            "date",
            "reference",
            "document_type",
            "document_number",
            "charge",
            "credit",
            "opening_balance",
            "running_balance",
            "bank",
            "format",
            "source_account_number",
            "parity_status",
        ]
    );
    let rows: Vec<_> = reader.records().collect::<Result<_, _>>().unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(&rows[0][1], "3");
    assert_eq!(&rows[0][2], "2025-02-03");
    assert_eq!(&rows[0][6], "40.00");
    assert_eq!(&rows[0][8], "500.00");
    assert_eq!(&rows[0][9], "460.00");
    assert_eq!(&rows[0][12], "001234567890");
    assert_eq!(&rows[0][13], "partial");

    if !available("typst", "--version") || !available("pdftotext", "-v") {
        eprintln!("skipping PDF assertion: typst and pdftotext are required");
        return;
    }
    let csv_path = fixture.directory.join("preview.csv");
    let pdf_path = fixture.directory.join("preview.pdf");
    fs::write(&csv_path, output.stdout).unwrap();
    let compile = Command::new("typst")
        .args(["compile", "--root", "/", "--input"])
        .arg(format!("data={}", csv_path.display()))
        .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("reports/ctfoes03.typ"))
        .arg(&pdf_path)
        .output()
        .unwrap();
    assert!(
        compile.status.success(),
        "{}",
        String::from_utf8_lossy(&compile.stderr)
    );
    let text = Command::new("pdftotext")
        .arg(&pdf_path)
        .arg("-")
        .output()
        .unwrap();
    assert!(
        text.status.success(),
        "{}",
        String::from_utf8_lossy(&text.stderr)
    );
    let text = String::from_utf8(text.stdout).unwrap();
    assert!(text.contains("CTFOES03"));
    assert!(text.contains("460.00"));
    assert!(text.contains("paridad"));
}

#[test]
fn rejects_a_workbook_account_that_differs_from_the_selected_bank() {
    let fixture = fixture();
    let workbook = WORKBOOK.replace("001234567890", "999999999999");
    fs::write(&fixture.workbook, workbook.as_bytes()).unwrap();
    let output = command(&fixture, "previsualizar", "M01");
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("does not match bank account"));
}

#[test]
fn derives_opening_balance_when_the_c_block_has_no_balance() {
    let fixture = fixture();
    let format = FORMAT
        .lines()
        .filter(|line| !line.starts_with("M01,C,02,"))
        .collect::<Vec<_>>()
        .join("\n")
        + "\n";
    fs::write(&fixture.format, format).unwrap();
    let output = command(&fixture, "previsualizar", "M01");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let mut reader = csv::Reader::from_reader(output.stdout.as_slice());
    let rows: Vec<_> = reader.records().collect::<Result<_, _>>().unwrap();
    assert_eq!(&rows[0][8], "500.00");
    assert_eq!(&rows[0][9], "460.00");
}

#[test]
fn uses_i26_for_m03_when_the_c_block_has_no_balance() {
    let fixture = fixture();
    let format = FORMAT
        .lines()
        .filter(|line| !line.starts_with("M01,C,02,"))
        .map(|line| line.replace("M01", "M03"))
        .collect::<Vec<_>>()
        .join("\n")
        + "\n";
    fs::write(&fixture.format, format).unwrap();
    let mut workbook_rows = vec![",,,,,,,,".to_owned(); 26];
    workbook_rows[1] = "001234567890,500.00,,,,,,,".to_owned();
    workbook_rows[2] = ",,2025-02-03,Service fee,ND,1001,40.00,0.00,460.00".to_owned();
    workbook_rows[25] = ",,,,,,,,700.00".to_owned();
    fs::write(&fixture.workbook, workbook_rows.join("\n") + "\n").unwrap();

    let output = command(&fixture, "previsualizar", "M03");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let mut reader = csv::Reader::from_reader(output.stdout.as_slice());
    let rows: Vec<_> = reader.records().collect::<Result<_, _>>().unwrap();
    assert_eq!(&rows[0][8], "700.00");
    assert_eq!(&rows[0][9], "660.00");
}

#[test]
fn applies_m03_itf_column_h_according_to_the_selected_mode() {
    for format in ["M03", "M04"] {
        let fixture = m03_m04_fixture(format);

        let consolidated = command(&fixture, "previsualizar", format);
        assert!(
            consolidated.status.success(),
            "{format}: {}",
            String::from_utf8_lossy(&consolidated.stderr)
        );
        let mut reader = csv::Reader::from_reader(consolidated.stdout.as_slice());
        let rows: Vec<_> = reader.records().collect::<Result<_, _>>().unwrap();
        assert_eq!(rows.len(), 2, "{format}");
        assert_eq!(&rows[0][4], "ND", "{format}");
        assert_eq!(&rows[0][5], "0909", "{format}");
        assert_eq!(&rows[0][6], "7.50", "{format}");
        assert_eq!(&rows[0][1], "3", "{format}");
        assert_eq!(&rows[1][4], "EN", "{format}");
        assert_eq!(&rows[1][5], "1001", "{format}");
        assert_eq!(&rows[1][6], "40.00", "{format}");
        assert_eq!(&rows[1][1], "3", "{format}");

        let separate =
            command_with_options(&fixture, "previsualizar", format, &["--sin-consolidar-itf"]);
        assert!(
            separate.status.success(),
            "{format}: {}",
            String::from_utf8_lossy(&separate.stderr)
        );
        let mut reader = csv::Reader::from_reader(separate.stdout.as_slice());
        let rows: Vec<_> = reader.records().collect::<Result<_, _>>().unwrap();
        assert_eq!(rows.len(), 1, "{format}");
        assert_eq!(&rows[0][4], "EN", "{format}");
        assert_eq!(&rows[0][6], "47.50", "{format}");
        assert_eq!(&rows[0][1], "3", "{format}");
    }
}

#[test]
fn exports_m03_itf_charge_rows_for_the_selected_mode() {
    let fixture = m03_m04_fixture("M03");

    let consolidated = extract_movements(&fixture, "M03", &[]);
    assert!(
        consolidated.status.success(),
        "{}",
        String::from_utf8_lossy(&consolidated.stderr)
    );
    let mut reader = csv::Reader::from_reader(consolidated.stdout.as_slice());
    let rows: Vec<_> = reader.records().collect::<Result<_, _>>().unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(&rows[0][2], "ND");
    assert_eq!(&rows[0][3], "0909");
    assert_eq!(&rows[0][4], "7.50");
    assert_eq!(&rows[0][7], "S");
    assert_eq!(&rows[1][2], "EN");
    assert_eq!(&rows[1][4], "40.00");

    let separate = extract_movements(&fixture, "M03", &["--sin-consolidar-itf"]);
    assert!(
        separate.status.success(),
        "{}",
        String::from_utf8_lossy(&separate.stderr)
    );
    let mut reader = csv::Reader::from_reader(separate.stdout.as_slice());
    let rows: Vec<_> = reader.records().collect::<Result<_, _>>().unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(&rows[0][2], "EN");
    assert_eq!(&rows[0][4], "47.50");
}

#[test]
fn validates_the_selected_model_workbook_under_the_ctfoes03_route() {
    let fixture = fixture();
    let workbook = WORKBOOK.replace("001234567890", "999999999999");
    fs::write(&fixture.workbook, workbook.as_bytes()).unwrap();
    let output = command(&fixture, "validar", "M01");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let mut reader = csv::Reader::from_reader(output.stdout.as_slice());
    assert_eq!(
        reader.headers().unwrap().iter().collect::<Vec<_>>(),
        ["code", "source_column", "source_row", "description"]
    );
    let rows: Vec<_> = reader.records().collect::<Result<_, _>>().unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(&rows[0][0], "V002");
    assert_eq!(&rows[0][1], "A");
    assert_eq!(&rows[0][2], "2");
}
