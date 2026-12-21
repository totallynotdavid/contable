use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
    time::{SystemTime, UNIX_EPOCH},
};

const BANKS: &str = "code,description,bank_name,account_number,currency,financial_entity,report_account_type,report_order,ledger_account\n011,Main account,Example Bank,001234567890,MN,001,1,,10401\n";
const DOCUMENT_TYPES: &str = "table,code,name,side\n15,ND,Debit,H\n15,EN,Credit,D\n";
const STATEMENTS: &str = concat!(
    "bank,number,start_date,end_date,balance_date,charges,credits,opening_balance,legacy_ec_user,legacy_ec_date,legacy_ec_tipori\n",
    "011,000100,2025-02-01,2025-02-28,2025-02-28,10.00,4.00,100.00,operator,2025-02-28,A\n",
);
const MOVEMENTS: &str = concat!(
    "bank,statement,item,date,reference,document_type,document_number,amount,situation\n",
    "011,000100,0001,2025-02-03,Monthly debit,ND,1001,10.00,P\n",
    "011,000100,0002,2025-02-04,Monthly credit,EN,1002,4.00,P\n",
);
const MOVEMENTS_WITH_LEGACY_SIDES: &str = concat!(
    "bank,statement,item,date,reference,document_type,document_number,amount,situation,legacy_ed_ca\n",
    "011,000100,0001,2025-02-03,Monthly debit,ND,1001,10.00,P,D\n",
    "011,000100,0002,2025-02-04,Monthly credit,EN,1002,4.00,P,H\n",
);

struct Fixture {
    directory: PathBuf,
    banks: PathBuf,
    document_types: PathBuf,
    statements: PathBuf,
    movements: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let directory = std::env::temp_dir().join(format!(
            "contable-ctfoes042-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&directory).unwrap();
        let banks = directory.join("bank-accounts.csv");
        let document_types = directory.join("document-types.csv");
        let statements = directory.join("statements.csv");
        let movements = directory.join("statement-movements.csv");
        fs::write(&banks, BANKS).unwrap();
        fs::write(&document_types, DOCUMENT_TYPES).unwrap();
        fs::write(&statements, STATEMENTS).unwrap();
        fs::write(&movements, MOVEMENTS).unwrap();
        Self {
            directory,
            banks,
            document_types,
            statements,
            movements,
        }
    }

    fn detail(&self) -> Output {
        Command::new(env!("CARGO_BIN_EXE_contable"))
            .args(["ctfoes042", "consultar"])
            .arg(&self.banks)
            .arg(&self.document_types)
            .arg(&self.statements)
            .arg(&self.movements)
            .args(["011", "000100"])
            .output()
            .unwrap()
    }

    fn add_statement(&self) -> Output {
        Command::new(env!("CARGO_BIN_EXE_contable"))
            .args(["conciliacion", "estados", "agregar"])
            .arg(&self.banks)
            .arg(&self.document_types)
            .arg(&self.statements)
            .arg(&self.movements)
            .args([
                "011",
                "000101",
                "2025-03-01",
                "2025-03-31",
                "2025-03-31",
                "0.00",
                "0.00",
                "100.00",
            ])
            .output()
            .unwrap()
    }

    fn modify_statement(&self) -> Output {
        Command::new(env!("CARGO_BIN_EXE_contable"))
            .args(["conciliacion", "estados", "modificar"])
            .arg(&self.banks)
            .arg(&self.document_types)
            .arg(&self.statements)
            .arg(&self.movements)
            .args([
                "011",
                "000100",
                "2025-02-01",
                "2025-02-28",
                "2025-02-28",
                "10.00",
                "4.00",
                "100.00",
            ])
            .output()
            .unwrap()
    }

    fn modify_movement(&self) -> Output {
        Command::new(env!("CARGO_BIN_EXE_contable"))
            .args(["conciliacion", "estados", "movimientos", "modificar"])
            .arg(&self.banks)
            .arg(&self.document_types)
            .arg(&self.statements)
            .arg(&self.movements)
            .args([
                "011",
                "000100",
                "0001",
                "2025-02-03",
                "Adjusted debit",
                "ND",
                "1001",
                "10.00",
            ])
            .output()
            .unwrap()
    }

    fn project_sql(&self) -> Output {
        Command::new(env!("CARGO_BIN_EXE_contable"))
            .args(["ctfoes02", "proyectar-sql"])
            .arg(&self.banks)
            .arg(&self.document_types)
            .arg(&self.statements)
            .arg(&self.movements)
            .args(["011", "000100", "operator", "2025-03-01"])
            .arg(self.directory.join("ctestc.csv"))
            .arg(self.directory.join("ctestd.csv"))
            .output()
            .unwrap()
    }

    fn report_text(&self, data: &[u8]) -> String {
        let csv_path = self.directory.join("statement-detail.csv");
        let pdf_path = self.directory.join("statement-detail.pdf");
        fs::write(&csv_path, data).unwrap();
        let compile = Command::new("typst")
            .args(["compile", "--root", "/", "--input"])
            .arg(format!("data={}", csv_path.display()))
            .arg(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("reports/ctfoes042.typ"))
            .arg(&pdf_path)
            .output()
            .unwrap();
        assert!(
            compile.status.success(),
            "{}",
            String::from_utf8_lossy(&compile.stderr)
        );
        let extracted = Command::new("pdftotext")
            .arg(&pdf_path)
            .arg("-")
            .output()
            .unwrap();
        assert!(
            extracted.status.success(),
            "{}",
            String::from_utf8_lossy(&extracted.stderr)
        );
        String::from_utf8(extracted.stdout).unwrap()
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.directory);
    }
}

#[test]
fn detail_displays_statement_metadata_and_running_balances() {
    let fixture = Fixture::new();
    let result = fixture.detail();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let mut reader = csv::Reader::from_reader(result.stdout.as_slice());
    let rows: Vec<_> = reader.records().map(Result::unwrap).collect();
    assert_eq!(rows.len(), 3);
    assert_eq!(rows[0].get(0), Some("statement"));
    assert_eq!(rows[0].get(10), Some("94.00"));
    assert_eq!(rows[0].get(11), Some("operator"));
    assert_eq!(rows[0].get(12), Some("2025-02-28"));
    assert_eq!(rows[0].get(13), Some("AUTOMATICO"));
    assert_eq!(rows[1].get(19), Some("10.00"));
    assert_eq!(rows[1].get(21), Some("90.00"));
    assert_eq!(rows[2].get(20), Some("4.00"));
    assert_eq!(rows[2].get(21), Some("94.00"));
}

#[test]
fn detail_maps_non_automatic_legacy_origin_to_manual() {
    let fixture = Fixture::new();
    fs::write(&fixture.statements, STATEMENTS.replace(",A\n", ",M\n")).unwrap();
    let result = fixture.detail();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let rows: Vec<_> = csv::Reader::from_reader(result.stdout.as_slice())
        .records()
        .map(Result::unwrap)
        .collect();
    assert_eq!(rows[0].get(13), Some("MANUAL"));
}

#[test]
fn detail_uses_persisted_legacy_side_over_document_type_catalog() {
    let fixture = Fixture::new();
    fs::write(
        &fixture.statements,
        STATEMENTS.replace(",10.00,4.00,100.00", ",4.00,10.00,100.00"),
    )
    .unwrap();
    fs::write(&fixture.movements, MOVEMENTS_WITH_LEGACY_SIDES).unwrap();

    let result = fixture.detail();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let rows: Vec<_> = csv::Reader::from_reader(result.stdout.as_slice())
        .records()
        .map(Result::unwrap)
        .collect();
    assert_eq!(rows[0].get(8), Some("4.00"));
    assert_eq!(rows[0].get(9), Some("10.00"));
    assert_eq!(rows[0].get(10), Some("106.00"));
    assert_eq!(rows[1].get(19), Some("0.00"));
    assert_eq!(rows[1].get(20), Some("10.00"));
    assert_eq!(rows[1].get(21), Some("110.00"));
    assert_eq!(rows[2].get(19), Some("4.00"));
    assert_eq!(rows[2].get(20), Some("0.00"));
    assert_eq!(rows[2].get(21), Some("106.00"));

    let report = fixture.report_text(&result.stdout);
    assert!(report.contains("Monthly debit"));
    assert!(report.contains("110.00"));
    assert!(report.contains("106.00"));
}

#[test]
fn movement_maintenance_preserves_persisted_legacy_side() {
    let fixture = Fixture::new();
    fs::write(&fixture.movements, MOVEMENTS_WITH_LEGACY_SIDES).unwrap();

    let result = fixture.modify_movement();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    fs::write(&fixture.movements, &result.stdout).unwrap();
    let mut reader = csv::Reader::from_reader(result.stdout.as_slice());
    let side_column = reader
        .headers()
        .unwrap()
        .iter()
        .position(|header| header == "legacy_ed_ca")
        .expect("legacy side column is preserved");
    let rows: Vec<_> = reader.records().map(Result::unwrap).collect();
    assert_eq!(rows[0].get(side_column), Some("D"));

    let detail = fixture.detail();
    assert!(
        detail.status.success(),
        "{}",
        String::from_utf8_lossy(&detail.stderr)
    );
    let rows: Vec<_> = csv::Reader::from_reader(detail.stdout.as_slice())
        .records()
        .map(Result::unwrap)
        .collect();
    assert_eq!(rows[1].get(20), Some("10.00"));
    assert_eq!(rows[1].get(21), Some("110.00"));
}

#[test]
fn sql_projection_preserves_persisted_legacy_side() {
    let fixture = Fixture::new();
    fs::write(
        &fixture.statements,
        STATEMENTS.replace(",10.00,4.00,100.00", ",4.00,10.00,100.00"),
    )
    .unwrap();
    fs::write(&fixture.movements, MOVEMENTS_WITH_LEGACY_SIDES).unwrap();

    let result = fixture.project_sql();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let ctestd = fs::read(fixture.directory.join("ctestd.csv")).unwrap();
    let mut reader = csv::Reader::from_reader(ctestd.as_slice());
    let side_column = reader
        .headers()
        .unwrap()
        .iter()
        .position(|header| header == "ED_CA")
        .expect("CTESTD projection contains ED_CA");
    let rows: Vec<_> = reader.records().map(Result::unwrap).collect();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].get(side_column), Some("D"));
    assert_eq!(rows[1].get(side_column), Some("H"));
}

#[test]
fn movement_maintenance_preserves_empty_optional_columns() {
    let fixture = Fixture::new();
    fs::write(
        &fixture.movements,
        concat!(
            "bank,statement,item,date,reference,document_type,document_number,amount,situation,source_document_number,source_running_balance,legacy_ed_ca\n",
            "011,000100,0001,2025-02-03,Monthly debit,ND,1001,10.00,P,,,\n",
            "011,000100,0002,2025-02-04,Monthly credit,EN,1002,4.00,P,,,\n",
        ),
    )
    .unwrap();

    let result = fixture.modify_movement();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let mut reader = csv::Reader::from_reader(result.stdout.as_slice());
    assert_eq!(
        reader.headers().unwrap().iter().collect::<Vec<_>>(),
        [
            "bank",
            "statement",
            "item",
            "date",
            "reference",
            "document_type",
            "document_number",
            "amount",
            "situation",
            "source_document_number",
            "source_running_balance",
            "legacy_ed_ca",
        ]
    );
    let rows: Vec<_> = reader.records().map(Result::unwrap).collect();
    assert_eq!(rows[0].get(9), Some(""));
    assert_eq!(rows[0].get(10), Some(""));
    assert_eq!(rows[0].get(11), Some(""));
}

#[test]
fn statement_maintenance_preserves_legacy_metadata_columns() {
    let fixture = Fixture::new();
    let result = fixture.add_statement();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let mut reader = csv::Reader::from_reader(result.stdout.as_slice());
    assert_eq!(
        reader.headers().unwrap().iter().collect::<Vec<_>>(),
        [
            "bank",
            "number",
            "start_date",
            "end_date",
            "balance_date",
            "charges",
            "credits",
            "opening_balance",
            "legacy_ec_user",
            "legacy_ec_date",
            "legacy_ec_tipori",
        ]
    );
    let rows: Vec<_> = reader.records().map(Result::unwrap).collect();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].get(1), Some("000100"));
    assert_eq!(rows[0].get(8), Some("operator"));
    assert_eq!(rows[0].get(9), Some("2025-02-28"));
    assert_eq!(rows[0].get(10), Some("A"));
    assert_eq!(rows[1].get(1), Some("000101"));
    assert_eq!(rows[1].get(8), Some(""));
}

#[test]
fn statement_modification_preserves_legacy_metadata_values() {
    let fixture = Fixture::new();
    let result = fixture.modify_statement();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let mut reader = csv::Reader::from_reader(result.stdout.as_slice());
    let rows: Vec<_> = reader.records().map(Result::unwrap).collect();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].get(8), Some("operator"));
    assert_eq!(rows[0].get(9), Some("2025-02-28"));
    assert_eq!(rows[0].get(10), Some("A"));
}
