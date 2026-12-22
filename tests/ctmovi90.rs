use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    sync::atomic::{AtomicUsize, Ordering},
};

static NEXT_DIRECTORY: AtomicUsize = AtomicUsize::new(0);

const JOURNAL_FIELDS: [&str; 24] = [
    "date",
    "subjournal",
    "voucher",
    "sequence",
    "currency",
    "account",
    "side",
    "amount",
    "annex",
    "cost_center",
    "document_type",
    "document_number",
    "document_date",
    "tax_rate_type",
    "tax_rate",
    "tax_base",
    "igv_rate_code",
    "igv_rate",
    "igv_amount",
    "igv_without_credit",
    "sales_igv_rate_code",
    "sales_igv_rate",
    "sales_igv_amount",
    "memo",
];

struct Fixture {
    directory: PathBuf,
    journal: PathBuf,
    accounts: PathBuf,
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.directory);
    }
}

fn fixture() -> Fixture {
    let directory = temp_dir();
    let journal = directory.join("journal.csv");
    let accounts = directory.join("accounts.csv");
    fs::write(
        &accounts,
        concat!(
            "code,name,type,requires_cost_center,balance_level\n",
            "100,Cash,A,false,1\n",
            "400,Contra,P,false,1\n",
        ),
    )
    .unwrap();
    Fixture {
        directory,
        journal,
        accounts,
    }
}

fn temp_dir() -> PathBuf {
    let parent = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target");
    fs::create_dir_all(&parent).unwrap();
    loop {
        let path = parent.join(format!(
            "contable-ctmovi90-{}-{}",
            std::process::id(),
            NEXT_DIRECTORY.fetch_add(1, Ordering::Relaxed)
        ));
        match fs::create_dir(&path) {
            Ok(()) => return path,
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => panic!("could not create {}: {error}", path.display()),
        }
    }
}

fn row(values: &[(&str, &str)]) -> Vec<String> {
    let mut row = vec![String::new(); JOURNAL_FIELDS.len()];
    for (name, value) in values {
        let column = JOURNAL_FIELDS
            .iter()
            .position(|field| field == name)
            .unwrap();
        row[column] = (*value).to_owned();
    }
    row
}

fn write_journal(path: &Path, rows: &[Vec<String>]) {
    let mut writer = csv::Writer::from_path(path).unwrap();
    writer.write_record(JOURNAL_FIELDS).unwrap();
    for row in rows {
        writer.write_record(row).unwrap();
    }
    writer.flush().unwrap();
}

fn detail(
    date: &str,
    voucher: &str,
    account: &str,
    side: &str,
    amount: &str,
    additional: &[(&str, &str)],
) -> Vec<String> {
    let mut values = vec![
        ("date", date),
        ("subjournal", "01"),
        ("voucher", voucher),
        ("sequence", "001"),
        ("currency", "MN"),
        ("account", account),
        ("side", side),
        ("amount", amount),
    ];
    values.extend_from_slice(additional);
    row(&values)
}

fn cli(fixture: &Fixture, month: &str) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ctmovi90"])
        .arg(&fixture.journal)
        .arg(&fixture.accounts)
        .arg(month)
        .output()
        .unwrap()
}

fn column(headers: &csv::StringRecord, name: &str) -> usize {
    headers.iter().position(|header| header == name).unwrap()
}

fn value<'a>(row: &'a csv::StringRecord, headers: &csv::StringRecord, name: &str) -> &'a str {
    row.get(column(headers, name)).unwrap()
}

#[test]
fn legacy_route_validates_the_chart_and_renders_selected_stored_tax_fields() {
    let fixture = fixture();
    let selected = detail(
        "2025-03-10",
        "000001",
        "100",
        "D",
        "100.00",
        &[
            ("tax_rate_type", "1"),
            ("tax_rate", "18.00"),
            ("tax_base", "100.00"),
            ("igv_rate_code", "18"),
            ("igv_amount", "18.00"),
            ("memo", "March taxed line"),
        ],
    );
    let march_counter = detail(
        "2025-03-10",
        "000001",
        "400",
        "H",
        "100.00",
        &[("sequence", "002")],
    );
    let untaxed = detail("2025-03-11", "000002", "100", "D", "5.00", &[]);
    let untaxed_counter = detail("2025-03-11", "000002", "400", "H", "5.00", &[]);
    let april_tax = detail(
        "2025-04-01",
        "000003",
        "100",
        "D",
        "20.00",
        &[("tax_rate", "18.00")],
    );
    let april_counter = detail("2025-04-01", "000003", "400", "H", "20.00", &[]);
    write_journal(
        &fixture.journal,
        &[
            selected,
            march_counter,
            untaxed,
            untaxed_counter,
            april_tax,
            april_counter,
        ],
    );
    let original_journal = fs::read(&fixture.journal).unwrap();
    let original_accounts = fs::read(&fixture.accounts).unwrap();

    let output = cli(&fixture, "2025-03");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let report = fixture.directory.join("ctmovi90.csv");
    fs::write(&report, &output.stdout).unwrap();
    let report_input =
        PathBuf::from("..").join(report.strip_prefix(env!("CARGO_MANIFEST_DIR")).unwrap());
    let mut reader = csv::Reader::from_reader(output.stdout.as_slice());
    let headers = reader.headers().unwrap().clone();
    let rows: Vec<_> = reader.records().map(Result::unwrap).collect();
    assert_eq!(rows.len(), 2);
    assert_eq!(value(&rows[0], &headers, "record_type"), "criteria");
    assert_eq!(value(&rows[1], &headers, "record_type"), "detail");
    assert_eq!(value(&rows[1], &headers, "voucher"), "000001");
    assert_eq!(value(&rows[1], &headers, "tax_rate"), "18.00");
    assert_eq!(value(&rows[1], &headers, "tax_base"), "100.00");
    assert_eq!(value(&rows[1], &headers, "igv_amount"), "18.00");
    assert_eq!(value(&rows[1], &headers, "memo"), "March taxed line");
    assert_eq!(fs::read(&fixture.journal).unwrap(), original_journal);
    assert_eq!(fs::read(&fixture.accounts).unwrap(), original_accounts);

    let pdf = fixture.directory.join("ctmovi90.pdf");
    let compiled = Command::new("typst")
        .args(["compile", "--root", ".", "--input"])
        .arg(format!("data={}", report_input.display()))
        .arg("reports/ctmovi90.typ")
        .arg(&pdf)
        .output()
        .expect("run pinned Typst tool");
    assert!(
        compiled.status.success(),
        "{}",
        String::from_utf8_lossy(&compiled.stderr)
    );
    let extracted = Command::new("pdftotext")
        .arg(&pdf)
        .arg("-")
        .output()
        .expect("run PDF text extraction tool");
    assert!(
        extracted.status.success(),
        "{}",
        String::from_utf8_lossy(&extracted.stderr)
    );
    let text = String::from_utf8(extracted.stdout).unwrap();
    assert!(text.contains("Reporte parcial"));
    assert!(text.contains("000001"));
    assert!(text.contains("100.00"));
    assert!(text.contains("18.00"));
    assert!(!text.contains("000003"));
}

#[test]
fn validates_unselected_vouchers_before_publishing_the_workpaper() {
    let fixture = fixture();
    let selected = detail("2025-03-10", "000001", "100", "D", "100.00", &[]);
    let selected_counter = detail("2025-03-10", "000001", "400", "H", "100.00", &[]);
    let outside = detail("2025-04-01", "000002", "100", "D", "20.00", &[]);
    let outside_counter = detail("2025-04-01", "000002", "400", "H", "19.00", &[]);
    write_journal(
        &fixture.journal,
        &[selected, selected_counter, outside, outside_counter],
    );

    let output = cli(&fixture, "2025-03");
    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    assert!(String::from_utf8_lossy(&output.stderr).contains("unbalanced voucher"));
}
