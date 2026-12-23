use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
    sync::atomic::{AtomicUsize, Ordering},
};

static NEXT_FIXTURE_ID: AtomicUsize = AtomicUsize::new(0);

const CANDIDATE_HEADERS: [&str; 24] = [
    "subjournal",
    "account",
    "account_name",
    "balance_level",
    "annex_type",
    "annex",
    "reference_annex",
    "document_type",
    "document_number",
    "document_date",
    "due_date",
    "document_reference_2_type",
    "document_reference_2_number",
    "document_reference_2_date",
    "reference_currency",
    "reference_balance",
    "other_currency",
    "current_balance",
    "rate_type",
    "closing_rate",
    "target_balance",
    "adjustment",
    "gain_account",
    "loss_account",
];

struct Fixture(PathBuf);

impl Fixture {
    fn new() -> Self {
        let directory = loop {
            let id = NEXT_FIXTURE_ID.fetch_add(1, Ordering::Relaxed);
            let path =
                std::env::temp_dir().join(format!("contable-ctfasb02-{}-{id}", std::process::id()));
            match fs::create_dir(&path) {
                Ok(()) => break path,
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(error) => panic!("create CTFASB02 fixture: {error}"),
            }
        };
        Self(directory)
    }

    fn path(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }

    fn run(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_contable"))
            .args(["ctfasb02"])
            .args(args)
            .output()
            .unwrap()
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

fn assert_success(output: &Output) {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

fn assert_failure(output: &Output, message: &str) {
    assert!(!output.status.success());
    assert!(
        String::from_utf8_lossy(&output.stderr).contains(message),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(output.stdout.is_empty());
}

fn candidate(
    account: &str,
    name: &str,
    document_number: &str,
    reference_currency: &str,
    reference_balance: &str,
    current_balance: &str,
    target_balance: &str,
    adjustment: &str,
) -> Vec<String> {
    let mut row = vec![String::new(); CANDIDATE_HEADERS.len()];
    row[0] = "56".to_owned();
    row[1] = account.to_owned();
    row[2] = name.to_owned();
    row[3] = "3".to_owned();
    row[4] = "C".to_owned();
    row[5] = "A001".to_owned();
    row[7] = "FT".to_owned();
    row[8] = document_number.to_owned();
    row[9] = "2024-03-31".to_owned();
    row[14] = reference_currency.to_owned();
    row[15] = reference_balance.to_owned();
    row[16] = if reference_currency == "MN" {
        "US".to_owned()
    } else {
        "MN".to_owned()
    };
    row[17] = current_balance.to_owned();
    row[18] = "VC".to_owned();
    row[19] = "3.70".to_owned();
    row[20] = target_balance.to_owned();
    row[21] = adjustment.to_owned();
    row[22] = "779".to_owned();
    row[23] = "669".to_owned();
    row
}

fn candidate_csv(rows: Vec<Vec<String>>) -> Vec<u8> {
    let mut writer = csv::Writer::from_writer(Vec::new());
    writer.write_record(CANDIDATE_HEADERS).unwrap();
    for row in rows {
        writer.write_record(row).unwrap();
    }
    writer.into_inner().unwrap()
}

#[test]
fn ctfasb02_projects_currency_balances_and_exports_selected_candidates() {
    let fixture = Fixture::new();
    let path = fixture.path("fasb52-candidates.csv");
    let source = candidate_csv(vec![
        candidate(
            "101", "Cash", "A-01", "MN", "100.00", "370.00", "102.00", "2.00",
        ),
        candidate(
            "121",
            "Receivable",
            "A-02",
            "US",
            "50.00",
            "185.00",
            "49.00",
            "-1.00",
        ),
    ]);
    fs::write(&path, &source).unwrap();

    let listed = fixture.run(&["listar", path.to_str().unwrap()]);
    assert_success(&listed);
    assert_eq!(
        String::from_utf8(listed.stdout).unwrap(),
        concat!(
            "row,account,document_type,document_number,reference_currency,us_balance,",
            "mn_balance,adjusted_balance,difference\n",
            "1,101,FT,A-01,MN,370.00,100.00,102.00,2.00\n",
            "2,121,FT,A-02,US,50.00,185.00,49.00,-1.00\n"
        )
    );

    let queried = fixture.run(&["consultar", path.to_str().unwrap(), "2"]);
    assert_success(&queried);
    let queried = String::from_utf8(queried.stdout).unwrap();
    assert!(queried.starts_with(&format!("{}\n", CANDIDATE_HEADERS.join(","))));
    assert!(queried.ends_with(&format!(
        "{}\n",
        candidate("121", "Receivable", "A-02", "US", "50.00", "185.00", "49.00", "-1.00")
            .join(",")
    )));

    let removed = fixture.run(&["eliminar", path.to_str().unwrap(), "1"]);
    assert_success(&removed);
    let removed = String::from_utf8(removed.stdout).unwrap();
    assert!(removed.starts_with(&format!("{}\n", CANDIDATE_HEADERS.join(","))));
    assert!(removed.contains(",121,Receivable,"));
    assert!(!removed.contains(",101,Cash,"));
    assert_eq!(fs::read(&path).unwrap(), source);
}

#[test]
fn ctfasb02_rejects_unknown_currency_before_emitting_grid_rows() {
    let fixture = Fixture::new();
    let path = fixture.path("fasb52-candidates.csv");
    fs::write(
        &path,
        candidate_csv(vec![candidate(
            "101", "Cash", "A-01", "XX", "100.00", "370.00", "102.00", "2.00",
        )]),
    )
    .unwrap();

    let listed = fixture.run(&["listar", path.to_str().unwrap()]);
    assert_failure(&listed, "invalid reference_currency");
}
