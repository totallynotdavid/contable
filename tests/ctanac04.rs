use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
    sync::atomic::{AtomicUsize, Ordering},
};

static NEXT_TEMP_DIR: AtomicUsize = AtomicUsize::new(0);

struct Fixture {
    directory: PathBuf,
    balances: PathBuf,
    accounts: PathBuf,
    annexes: PathBuf,
}

fn fixture() -> Fixture {
    let directory = loop {
        let sequence = NEXT_TEMP_DIR.fetch_add(1, Ordering::Relaxed);
        let directory = std::env::temp_dir().join(format!(
            "contable-ctanac04-{}-{sequence}",
            std::process::id(),
        ));
        match fs::create_dir(&directory) {
            Ok(()) => break directory,
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => panic!("create temporary fixture directory: {error}"),
        }
    };
    let balances = directory.join("ctanar.csv");
    let accounts = directory.join("accounts.csv");
    let annexes = directory.join("annexes.csv");
    let mut account_data =
        String::from("code,name,type,balance_level,annex_type,requires_cost_center\n");
    let mut balance_data = String::from(
        "AACUENTA,AACODANE,AAUSSALAN,AAUSSALDO,AAMNSALAN,AAMNSALDO,AAVANEXO,_deleted\n",
    );
    for account in 100..=106 {
        let level = if account % 2 == 0 { "2" } else { "3" };
        account_data.push_str(&format!("{account},Account {account},A,{level},C,false\n"));
    }
    account_data.push_str("400,Control,P,,,false\n");
    balance_data.push_str(concat!(
        "100,A001,30.00,40.00,80.00,100.00,C,false\n",
        "100,A002,0.00,0.00,10.00,15.00,C,false\n",
        "101,A001,5.00,5.00,0.00,-10.00,C,false\n",
        "101,A002,15.00,20.00,0.00,0.00,C,false\n",
        "102,A001,1.00,2.00,1.00,1.00,C,false\n",
        "103,A001,1.00,2.00,1.00,1.00,C,false\n",
        "104,A001,1.00,2.00,1.00,1.00,C,false\n",
        "105,A001,1.00,2.00,1.00,1.00,C,false\n",
        "106,A001,1.00,2.00,1.00,1.00,C,false\n",
        "100,S001,0.00,99.00,0.00,99.00,S,false\n",
        "100,A001,9.00,9.00,9.00,9.00,C,true\n",
    ));
    fs::write(&accounts, account_data).unwrap();
    fs::write(&balances, balance_data).unwrap();
    fs::write(
        &annexes,
        concat!(
            "type,code,name,reference,ruc,currency,status\n",
            "C,A001,Client One,,20100000001,MN,V\n",
            "C,A002,Client Two,,20100000002,US,V\n",
            "S,S001,Supplier One,,20100000003,MN,V\n",
        ),
    )
    .unwrap();
    Fixture {
        directory,
        balances,
        accounts,
        annexes,
    }
}

fn report(
    fixture: &Fixture,
    annex_type: &str,
    annex_start: &str,
    annex_end: &str,
    account_start: &str,
    account_end: &str,
    currency: &str,
) -> Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ctanac04"])
        .arg(&fixture.balances)
        .arg(&fixture.accounts)
        .arg(&fixture.annexes)
        .args([
            annex_type,
            annex_start,
            annex_end,
            account_start,
            account_end,
            currency,
        ])
        .output()
        .unwrap()
}

fn records(output: &Output) -> Vec<csv::StringRecord> {
    let mut reader = csv::Reader::from_reader(output.stdout.as_slice());
    reader.records().map(Result::unwrap).collect()
}

fn index(output: &Output, name: &str) -> usize {
    let mut reader = csv::Reader::from_reader(output.stdout.as_slice());
    reader
        .headers()
        .unwrap()
        .iter()
        .position(|header| header == name)
        .unwrap()
}

#[test]
fn pivots_current_balances_by_annex_account_and_selected_currency() {
    let fixture = fixture();
    let output = report(&fixture, "C", "A001", "A002", "100", "106", "BIM");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let rows = records(&output);
    let kind = index(&output, "record_type");
    let annex = index(&output, "annex");
    let total_mn = index(&output, "total_mn");
    let total_us = index(&output, "total_us");
    let annexe_rows: Vec<_> = rows.iter().filter(|row| &row[kind] == "annex").collect();
    assert_eq!(annexe_rows.len(), 2);
    assert_eq!(&annexe_rows[0][annex], "A001");
    assert_eq!(&annexe_rows[0][total_mn], "95.00");
    assert_eq!(&annexe_rows[0][total_us], "55.00");
    assert_eq!(&annexe_rows[1][annex], "A002");
    assert_eq!(&annexe_rows[1][total_mn], "15.00");
    assert_eq!(&annexe_rows[1][total_us], "20.00");
    assert_eq!(
        &annexe_rows[0][index(&output, "100 · Account 100 (MN)")],
        "100.00"
    );
    assert_eq!(
        &annexe_rows[0][index(&output, "101 · Account 101 (US)")],
        "5.00"
    );
    assert_eq!(
        &annexe_rows[1][index(&output, "100 · Account 100 (US)")],
        "0.00"
    );
    let grand_total = rows.iter().find(|row| &row[kind] == "grand_total").unwrap();
    assert_eq!(&grand_total[total_mn], "110.00");
    assert_eq!(&grand_total[total_us], "75.00");
    assert!(
        !rows
            .iter()
            .any(|row| &row[annex] == "S001" || &row[annex] == "A003")
    );
    fs::remove_dir_all(fixture.directory).unwrap();
}

#[test]
fn selects_a_single_currency_and_rejects_invalid_ranges() {
    let fixture = fixture();
    let output = report(&fixture, "C", "A002", "A002", "100", "106", "MN");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let rows = records(&output);
    let annex = index(&output, "annex");
    let kind = index(&output, "record_type");
    let details: Vec<_> = rows.iter().filter(|row| &row[kind] == "annex").collect();
    assert_eq!(details.len(), 1);
    assert_eq!(&details[0][annex], "A002");
    assert_eq!(index(&output, "100 · Account 100 (MN)"), 12);
    assert!(!String::from_utf8_lossy(&output.stdout).contains("(US)"));

    for (annex_type, start, end, account_start, account_end, currency, error) in [
        ("C", "A002", "A001", "100", "106", "MN", "annex range"),
        ("C", "A001", "A002", "101", "100", "MN", "account range"),
        (
            "Z",
            "A001",
            "A002",
            "100",
            "106",
            "MN",
            "unknown annex type",
        ),
        ("S", "S001", "S001", "100", "106", "MN", "account range"),
        ("C", "A001", "A002", "100", "106", "UZ", "currency"),
    ] {
        let output = report(
            &fixture,
            annex_type,
            start,
            end,
            account_start,
            account_end,
            currency,
        );
        assert!(!output.status.success());
        assert!(
            String::from_utf8_lossy(&output.stderr).contains(error),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
    fs::remove_dir_all(fixture.directory).unwrap();
}

#[test]
fn renders_wide_bimonetary_output_across_account_column_pages() {
    if Command::new("typst").arg("--version").output().is_err()
        || Command::new("pdftotext").arg("-v").output().is_err()
        || Command::new("pdfinfo").arg("-v").output().is_err()
    {
        eprintln!("skipping PDF check: typst, pdftotext, and pdfinfo are required");
        return;
    }
    let fixture = fixture();
    let output = report(&fixture, "C", "A001", "A002", "100", "106", "BIM");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let csv_path = fixture.directory.join("report.csv");
    let pdf_path = fixture.directory.join("report.pdf");
    fs::write(&csv_path, &output.stdout).unwrap();
    let rendered = Command::new("typst")
        .args(["compile", "--root", "/", "--input"])
        .arg(format!("data={}", csv_path.display()))
        .arg("reports/ctanac04.typ")
        .arg(&pdf_path)
        .output()
        .unwrap();
    assert!(
        rendered.status.success(),
        "{}",
        String::from_utf8_lossy(&rendered.stderr)
    );
    let text = Command::new("pdftotext")
        .arg(&pdf_path)
        .arg("-")
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&text.stdout);
    assert!(text.contains("Saldos por Anexo/Cuenta en columna"));
    assert!(text.contains("Client One"));
    assert!(text.contains("100 · Account 100") && text.contains("(MN)"));
    assert!(text.contains("106 · Account 106") && text.contains("(US)"));
    let info = Command::new("pdfinfo").arg(&pdf_path).output().unwrap();
    let info = String::from_utf8_lossy(&info.stdout);
    assert!(
        info.lines()
            .any(|line| line.starts_with("Pages:") && line.split_once(':').unwrap().1.trim() == "2")
    );
    assert!(info.contains("1190.55 x 841.89 pts"), "{info}");
    fs::remove_dir_all(fixture.directory).unwrap();
}
