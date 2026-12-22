use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    sync::atomic::{AtomicUsize, Ordering},
};

static NEXT_DIRECTORY: AtomicUsize = AtomicUsize::new(0);

const REPORT_RECORD_TYPE: usize = 0;
const REPORT_MONTH: usize = 2;
const REPORT_CURRENCY: usize = 3;
const REPORT_SYSTEM_DATE: usize = 11;
const REPORT_ACCOUNT: usize = 12;
const REPORT_ACCOUNT_NAME: usize = 13;
const REPORT_ANNEX_TYPE: usize = 14;
const REPORT_ANNEX: usize = 15;
const REPORT_ANNEX_NAME: usize = 16;
const REPORT_DOCUMENT_TYPE: usize = 17;
const REPORT_DOCUMENT_NUMBER: usize = 18;
const REPORT_DOCUMENT_DATE: usize = 19;
const REPORT_SUBJOURNAL: usize = 20;
const REPORT_VOUCHER: usize = 21;
const REPORT_DATE: usize = 22;
const REPORT_DEBIT: usize = 23;
const REPORT_CREDIT: usize = 24;
const REPORT_BALANCE: usize = 25;

struct Fixture {
    directory: PathBuf,
    periods: PathBuf,
    states: PathBuf,
    journal: PathBuf,
    accounts: PathBuf,
    rates: PathBuf,
    annexes: PathBuf,
    document_types: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let directory = temp_dir();
        let periods = directory.join("periods.csv");
        let states = directory.join("states.csv");
        let journal = directory.join("journal.csv");
        let accounts = directory.join("accounts.csv");
        let rates = directory.join("rates.csv");
        let annexes = directory.join("annexes.csv");
        let document_types = directory.join("document-types.csv");

        fs::write(&periods, "month,status\n").unwrap();
        fs::write(
            &states,
            concat!(
                "date,subjournal,voucher,status,finalized_hash\n",
                "2009-12-31,00,000001,P,\n",
                "2010-12-31,01,000002,P,\n",
            ),
        )
        .unwrap();
        fs::write(&document_types, "table,code,name,side\n06,FV,Factura,\n").unwrap();
        fs::write(
            &journal,
            concat!(
                "date,subjournal,voucher,sequence,currency,account,side,amount,annex_type,annex,document_type,document_number,document_date\n",
                "2009-12-31,00,000001,0001,MN,1010,D,10.00,,,,,\n",
                "2009-12-31,00,000001,0002,MN,2010,H,10.00,,,,,\n",
                "2009-12-31,00,000001,0003,US,1010,D,4.00,,,,,\n",
                "2009-12-31,00,000001,0004,US,2010,H,4.00,,,,,\n",
                "2010-12-31,01,000002,0001,MN,1010,D,100.00,P,P001,FV,F001-001,2010-12-15\n",
                "2010-12-31,01,000002,0002,MN,1010,D,60.00,P,P002,FV,F001-002,2010-12-16\n",
                "2010-12-31,01,000002,0003,MN,2010,H,160.00,,,,,\n",
                "2010-12-31,01,000002,0004,US,1010,D,40.00,P,P001,FV,F001-003,2010-12-17\n",
                "2010-12-31,01,000002,0005,US,1010,D,30.00,P,P002,FV,F001-004,2010-12-18\n",
                "2010-12-31,01,000002,0006,US,2010,H,70.00,,,,,\n",
            ),
        )
        .unwrap();
        fs::write(
            &accounts,
            concat!(
                "code,name,type,annex_type\n",
                "1010,Caja,A,P\n",
                "2010,Proveedores,P,\n",
            ),
        )
        .unwrap();
        fs::write(
            &rates,
            concat!(
                "date,currency,buy,sell\n",
                "2009-12-01,US,3.70,3.80\n",
                "2010-12-01,US,3.70,3.80\n",
            ),
        )
        .unwrap();
        fs::write(
            &annexes,
            concat!(
                "type,code,name,reference,ruc,currency,status\n",
                "P,P001,Proveedor Uno,,,MN,V\n",
                "P,P002,Proveedor Dos,,,MN,V\n",
            ),
        )
        .unwrap();

        for (subjournal, voucher) in [("00", "000001"), ("01", "000002")] {
            let finalized = Command::new(env!("CARGO_BIN_EXE_contable"))
                .args(["comprobantes", "finalizar"])
                .arg(&periods)
                .arg(&states)
                .arg(&journal)
                .arg(&accounts)
                .args([subjournal, voucher])
                .arg("-")
                .arg(&annexes)
                .arg(&document_types)
                .output()
                .unwrap();
            assert!(
                finalized.status.success(),
                "finalizing {subjournal}/{voucher}: {}",
                String::from_utf8_lossy(&finalized.stderr)
            );
            fs::write(&states, finalized.stdout).unwrap();
        }

        for month in ["2009-12", "2010-12"] {
            let consolidated = Command::new(env!("CARGO_BIN_EXE_contable"))
                .args(["consolidacion", "previo"])
                .arg(&periods)
                .arg(&states)
                .arg(&journal)
                .arg(&accounts)
                .arg(&rates)
                .arg(month)
                .arg("-")
                .arg(&annexes)
                .arg(&document_types)
                .output()
                .unwrap();
            assert!(
                consolidated.status.success(),
                "consolidating {month}: {}",
                String::from_utf8_lossy(&consolidated.stderr)
            );
            fs::write(&periods, consolidated.stdout).unwrap();
        }

        Self {
            directory,
            periods,
            states,
            journal,
            accounts,
            rates,
            annexes,
            document_types,
        }
    }

    fn report(
        &self,
        journal: &Path,
        month: &str,
        currency: &str,
        annex_limit: &str,
        include_documents: &str,
        include_opening: &str,
        print_system_date: &str,
        use_extended_company_name: &str,
    ) -> Output {
        Command::new(env!("CARGO_BIN_EXE_contable"))
            .arg("ctbala35")
            .arg(&self.periods)
            .arg(&self.states)
            .arg(journal)
            .arg(&self.accounts)
            .arg(&self.rates)
            .args([
                month,
                currency,
                annex_limit,
                include_documents,
                include_opening,
                print_system_date,
                "Empresa S.A.",
                "Empresa Extendida S.A.",
                use_extended_company_name,
            ])
            .arg("-")
            .arg(&self.annexes)
            .arg(&self.document_types)
            .output()
            .unwrap()
    }

    fn sources(&self) -> [&Path; 7] {
        [
            &self.periods,
            &self.states,
            &self.journal,
            &self.accounts,
            &self.rates,
            &self.annexes,
            &self.document_types,
        ]
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.directory);
    }
}

fn temp_dir() -> PathBuf {
    let root = std::env::temp_dir();
    for _ in 0..100 {
        let id = NEXT_DIRECTORY.fetch_add(1, Ordering::Relaxed);
        let path = root.join(format!("contable-ctbala35-{}-{id}", std::process::id()));
        match fs::create_dir(&path) {
            Ok(()) => return path,
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => panic!("failed to create {}: {error}", path.display()),
        }
    }
    panic!("could not allocate a unique CTBALA35 test directory");
}

fn field(record: &csv::StringRecord, index: usize) -> &str {
    record.get(index).expect("fixture record field")
}

fn records(output: &Output) -> Vec<csv::StringRecord> {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let mut reader = csv::Reader::from_reader(output.stdout.as_slice());
    assert_eq!(
        reader.headers().unwrap().iter().collect::<Vec<_>>(),
        [
            "record_type",
            "parity",
            "month",
            "currency",
            "annex_limit",
            "include_documents",
            "include_opening",
            "print_system_date",
            "company_name",
            "extended_company_name",
            "use_extended_company_name",
            "system_date",
            "account",
            "account_name",
            "annex_type",
            "annex",
            "annex_name",
            "document_type",
            "document_number",
            "document_date",
            "subjournal",
            "voucher",
            "date",
            "debit",
            "credit",
            "balance",
        ]
    );
    reader.records().map(Result::unwrap).collect()
}

fn find_record<'a>(
    records: &'a [csv::StringRecord],
    record_type: &str,
    account: &str,
    annex: &str,
    document_number: &str,
) -> &'a csv::StringRecord {
    records
        .iter()
        .find(|record| {
            field(record, REPORT_RECORD_TYPE) == record_type
                && field(record, REPORT_ACCOUNT) == account
                && field(record, REPORT_ANNEX) == annex
                && field(record, REPORT_DOCUMENT_NUMBER) == document_number
        })
        .unwrap_or_else(|| {
            panic!(
                "missing CTBALA35 {record_type} row for account {account}, annex {annex}, document {document_number}"
            )
        })
}

fn pdf_text(path: &Path) -> String {
    let output = Command::new("pdftotext")
        .args(["-layout"])
        .arg(path)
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
fn ctbala35_route_emits_2010_balances_and_supported_detail_options() {
    let fixture = Fixture::new();
    let sources_before = fixture
        .sources()
        .iter()
        .map(|path| fs::read(path).unwrap())
        .collect::<Vec<_>>();

    let mn = fixture.report(&fixture.journal, "2010-12", "MN", "1", "S", "S", "S", "S");
    let mn_rows = records(&mn);
    assert_eq!(mn_rows.len(), 5);
    assert_eq!(field(&mn_rows[0], REPORT_MONTH), "2010-12");
    assert_eq!(field(&mn_rows[0], REPORT_CURRENCY), "MN");
    assert_eq!(field(&mn_rows[0], REPORT_SYSTEM_DATE).len(), 10);

    let caja = find_record(&mn_rows, "account", "1010", "", "");
    assert_eq!(field(caja, REPORT_ACCOUNT_NAME), "Caja");
    assert_eq!(field(caja, REPORT_DEBIT), "170.00");
    assert_eq!(field(caja, REPORT_CREDIT), "0.00");
    assert_eq!(field(caja, REPORT_BALANCE), "170.00");

    let proveedor = find_record(&mn_rows, "account", "2010", "", "");
    assert_eq!(field(proveedor, REPORT_ACCOUNT_NAME), "Proveedores");
    assert_eq!(field(proveedor, REPORT_DEBIT), "0.00");
    assert_eq!(field(proveedor, REPORT_CREDIT), "170.00");
    assert_eq!(field(proveedor, REPORT_BALANCE), "-170.00");

    let top_annex = find_record(&mn_rows, "annex", "1010", "P001", "");
    assert_eq!(field(top_annex, REPORT_ANNEX_TYPE), "P");
    assert_eq!(field(top_annex, REPORT_ANNEX_NAME), "Proveedor Uno");
    assert_eq!(field(top_annex, REPORT_DEBIT), "100.00");
    assert_eq!(field(top_annex, REPORT_BALANCE), "100.00");
    assert!(
        mn_rows
            .iter()
            .all(|record| field(record, REPORT_ANNEX) != "P002"),
        "annex detail limit emitted a second annex"
    );

    let document = find_record(&mn_rows, "document", "1010", "P001", "F001-001");
    assert_eq!(field(document, REPORT_DOCUMENT_TYPE), "FV");
    assert_eq!(field(document, REPORT_DOCUMENT_DATE), "2010-12-15");
    assert_eq!(field(document, REPORT_SUBJOURNAL), "01");
    assert_eq!(field(document, REPORT_VOUCHER), "000002");
    assert_eq!(field(document, REPORT_DATE), "2010-12-31");
    assert_eq!(field(document, REPORT_DEBIT), "100.00");
    assert_eq!(field(document, REPORT_CREDIT), "0.00");
    assert_eq!(field(document, REPORT_BALANCE), "100.00");

    let us = records(&fixture.report(&fixture.journal, "2010-12", "US", "1", "N", "N", "N", "N"));
    assert_eq!(us.len(), 4);
    let us_caja = find_record(&us, "account", "1010", "", "");
    assert_eq!(field(us_caja, REPORT_DEBIT), "70.00");
    assert_eq!(field(us_caja, REPORT_BALANCE), "70.00");
    let us_proveedor = find_record(&us, "account", "2010", "", "");
    assert_eq!(field(us_proveedor, REPORT_CREDIT), "70.00");
    assert_eq!(field(us_proveedor, REPORT_BALANCE), "-70.00");
    let us_top_annex = find_record(&us, "annex", "1010", "P001", "");
    assert_eq!(field(us_top_annex, REPORT_DEBIT), "40.00");
    assert!(
        us.iter()
            .all(|record| field(record, REPORT_RECORD_TYPE) != "document")
    );

    let csv_path = fixture.directory.join("report.csv");
    fs::write(&csv_path, &mn.stdout).unwrap();
    let pdf = fixture.directory.join("report.pdf");
    let compiled = Command::new("typst")
        .args(["compile", "--root", "/", "--input"])
        .arg(format!("data={}", csv_path.display()))
        .arg(format!(
            "{}/reports/ctbala35.typ",
            env!("CARGO_MANIFEST_DIR")
        ))
        .arg(&pdf)
        .output()
        .unwrap();
    assert!(
        compiled.status.success(),
        "{}",
        String::from_utf8_lossy(&compiled.stderr)
    );
    let text = pdf_text(&pdf);
    for expected in [
        "CTBALA35",
        "Portación parcial",
        "Empresa Extendida S.A.",
        "2010-12",
        "Moneda: MN",
        "Proveedor Uno",
        "F001-001",
        "170.00",
        "-170.00",
    ] {
        assert!(text.contains(expected), "missing {expected:?} in {text}");
    }
    let table = text
        .split("Registro")
        .nth(1)
        .expect("CTBALA35 table header");
    let mut cursor = 0;
    for expected in ["1010", "Proveedor Uno", "F001-001", "2010", "-170.00"] {
        let offset = table[cursor..]
            .find(expected)
            .unwrap_or_else(|| panic!("missing or out-of-order {expected:?} in {table}"));
        cursor += offset + expected.len();
    }

    let sources_after = fixture
        .sources()
        .iter()
        .map(|path| fs::read(path).unwrap())
        .collect::<Vec<_>>();
    assert_eq!(sources_after, sources_before);

    let tampered_journal = fixture.directory.join("tampered-journal.csv");
    let original_journal = fs::read_to_string(&fixture.journal).unwrap();
    fs::write(
        &tampered_journal,
        original_journal.replace(
            "2009-12-31,00,000001,0001,MN,1010,D,10.00",
            "2009-12-31,00,000001,0001,MN,1010,D,11.00",
        ),
    )
    .unwrap();
    let invalid_outside_selection =
        fixture.report(&tampered_journal, "2010-12", "MN", "1", "N", "N", "N", "N");
    assert!(!invalid_outside_selection.status.success());
    assert!(
        String::from_utf8_lossy(&invalid_outside_selection.stderr)
            .contains("changed since finalization"),
        "{}",
        String::from_utf8_lossy(&invalid_outside_selection.stderr)
    );
    assert!(invalid_outside_selection.stdout.is_empty());
}

#[test]
fn ctbala35_route_rejects_out_of_range_year_and_invalid_selection() {
    let fixture = Fixture::new();

    let out_of_range = fixture.report(&fixture.journal, "2011-01", "MN", "1", "N", "N", "N", "N");
    assert!(!out_of_range.status.success());
    assert!(String::from_utf8_lossy(&out_of_range.stderr).contains("through 2010"));
    assert!(out_of_range.stdout.is_empty());

    let invalid_flag = fixture.report(&fixture.journal, "2010-12", "MN", "1", "Y", "N", "N", "N");
    assert!(!invalid_flag.status.success());
    assert!(
        String::from_utf8_lossy(&invalid_flag.stderr).contains("include documents must be S or N")
    );
    assert!(invalid_flag.stdout.is_empty());
}
