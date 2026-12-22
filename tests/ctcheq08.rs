use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    sync::atomic::{AtomicUsize, Ordering},
};

static NEXT_DIRECTORY: AtomicUsize = AtomicUsize::new(0);

struct Fixture(PathBuf);

impl Fixture {
    fn new() -> Self {
        loop {
            let path = std::env::temp_dir().join(format!(
                "contable-ctcheq08-{}-{}",
                std::process::id(),
                NEXT_DIRECTORY.fetch_add(1, Ordering::Relaxed)
            ));
            match fs::create_dir(&path) {
                Ok(()) => return Self(path),
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(error) => panic!("could not create {}: {error}", path.display()),
            }
        }
    }

    fn write(&self, name: &str, contents: &str) -> PathBuf {
        let path = self.0.join(name);
        fs::write(&path, contents).expect("write fixture CSV");
        path
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn run(arguments: &[&str], paths: &[&Path]) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_contable"));
    command.args(arguments);
    for path in paths {
        command.arg(path);
    }
    command.output().expect("run automatic cheque command")
}

#[test]
fn ctcheq08_initializes_table_60_through_legacy_route() {
    let output = run(&["ctcheq08", "conceptos", "inicializar"], &[]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(output.stdout, b"code,account,side,name\n");

    let grouped = run(
        &["comprobantes", "cheques-auto", "conceptos", "inicializar"],
        &[],
    );
    assert!(
        grouped.status.success(),
        "{}",
        String::from_utf8_lossy(&grouped.stderr)
    );
    assert_eq!(grouped.stdout, output.stdout);
}

#[test]
fn ctcheq08_generates_cheque_voucher_from_table_60_concepts() {
    let fixture = Fixture::new();
    let receipt = fixture.write(
        "receipt.csv",
        concat!(
            "date,subjournal,voucher,bank_account,cheque_number,bank_document_type,currency,area,cost_center,payment_method,reference_annex,payee_annex_type,payee_annex,payee_name,concept,amount,conversion_type,rate_date,rate_selection,custom_rate\n",
            "2025-01-31,02,000123,011,000123,CH,MN,-,-,-,-,-,-,-,Pago a proveedor,250.00,M,-,-,-\n",
        ),
    );
    let details = fixture.write("details.csv", "concept_code,amount\nCON01,250.00\n");
    let concepts = fixture.write(
        "concepts.csv",
        "code,account,side,name\nCON01,63101,D,Servicios\n",
    );
    let journal = fixture.write(
        "journal.csv",
        "date,subjournal,voucher,sequence,account,annex,document_type,document_number,document_date,currency,side,amount,memo\n",
    );
    let accounts = fixture.write(
        "accounts.csv",
        concat!(
            "code,name,type,annex_type,bank_reconciliation\n",
            "10401,Bank,A,,S\n",
            "63101,Expense,G,,N\n",
        ),
    );
    let banks = fixture.write(
        "banks.csv",
        "code,description,bank_name,account_number,currency,financial_entity,report_account_type,report_order,ledger_account\n011,Current account,Bank One,001,MN,002,1,,10401\n",
    );
    let subjournals = fixture.write("subjournals.csv", "code,name\n02,Cheques\n");
    let document_types = fixture.write(
        "document-types.csv",
        "table,code,name,side\n06,01,Invoice,\n15,CH,Cheque,H\n",
    );
    let rates = fixture.write(
        "rates.csv",
        "date,currency,buy,sell\n2025-01-31,US,3.7000000,3.8000000\n",
    );
    let sources = [
        &receipt,
        &details,
        &concepts,
        &journal,
        &accounts,
        &banks,
        &subjournals,
        &document_types,
        &rates,
    ];
    let originals = sources
        .iter()
        .map(|path| fs::read(path).expect("read source CSV"))
        .collect::<Vec<_>>();
    let paths = sources
        .iter()
        .map(|path| path.as_path())
        .collect::<Vec<_>>();

    let output = run(&["ctcheq08", "generar"], &paths);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let mut reader = csv::Reader::from_reader(output.stdout.as_slice());
    let headers = reader.headers().expect("cheque output header").clone();
    let field = |name: &str| headers.iter().position(|header| header == name).unwrap();
    let account = field("account");
    let side = field("side");
    let sequence = field("sequence");
    let mn_amount = field("mn_amount");
    let us_amount = field("us_amount");
    let memo = field("memo");
    let rows = reader.records().map(Result::unwrap).collect::<Vec<_>>();
    assert_eq!(rows.len(), 2);
    assert_eq!(
        rows.iter()
            .map(|row| (
                row.get(account).unwrap(),
                row.get(side).unwrap(),
                row.get(sequence).unwrap(),
                row.get(mn_amount).unwrap(),
                row.get(us_amount).unwrap(),
                row.get(memo).unwrap(),
            ))
            .collect::<Vec<_>>(),
        [
            ("10401", "H", "0001", "250.00", "67.57", "Pago a proveedor"),
            ("63101", "D", "0002", "250.00", "67.57", "Servicios"),
        ]
    );

    let grouped = run(&["comprobantes", "cheques-auto", "generar"], &paths);
    assert!(
        grouped.status.success(),
        "{}",
        String::from_utf8_lossy(&grouped.stderr)
    );
    assert_eq!(grouped.stdout, output.stdout);

    for (path, original) in sources.iter().zip(originals) {
        assert_eq!(fs::read(path).expect("read source CSV"), original);
    }
}
