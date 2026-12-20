use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

static NEXT_FIXTURE_ID: AtomicU64 = AtomicU64::new(0);

struct Fixture {
    root: PathBuf,
    source: PathBuf,
    tables: PathBuf,
    mappings: PathBuf,
    accounts: PathBuf,
    output: PathBuf,
}

impl Fixture {
    fn new(journal: &str) -> Self {
        let fixture_id = NEXT_FIXTURE_ID.fetch_add(1, Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!(
            "contable-ctutil60-{}-{}-{fixture_id}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let source = root.join("source");
        fs::create_dir_all(source.join("journal")).unwrap();
        fs::write(source.join("journal/CTCOMD.csv"), journal).unwrap();
        fs::write(source.join("company.txt"), "preserve this file\n").unwrap();
        let tables = root.join("tables.csv");
        fs::write(
            &tables,
            "source_table,path,key_columns,account_fields\nCTCOMD,journal/CTCOMD.csv,\"subjournal,voucher\",account\n",
        )
        .unwrap();
        let mappings = root.join("mappings.csv");
        fs::write(&mappings, "source_account,target_account\n100,300\n").unwrap();
        let accounts = root.join("accounts.csv");
        fs::write(&accounts, "code,name\n200,Existing\n300,Replacement\n").unwrap();
        let output = root.join("migrated");
        Self {
            root,
            source,
            tables,
            mappings,
            accounts,
            output,
        }
    }

    fn run(&self) -> Output {
        Command::new(env!("CARGO_BIN_EXE_contable"))
            .args(["ctutil60", "homologar"])
            .arg(&self.source)
            .arg(&self.tables)
            .arg(&self.mappings)
            .arg(&self.accounts)
            .arg("accounts.csv")
            .arg(&self.output)
            .output()
            .unwrap()
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn csv_contents(path: &Path) -> Vec<Vec<String>> {
    let mut reader = csv::Reader::from_path(path).unwrap();
    reader
        .records()
        .map(|record| record.unwrap().iter().map(str::to_owned).collect())
        .collect()
}

#[test]
fn homologation_copies_dataset_and_rewrites_only_manifest_fields() {
    let fixture = Fixture::new(concat!(
        "subjournal,voucher,account,amount\n",
        "00,000001,100,15.00\n",
        "00,000002,200,20.00\n",
    ));
    let result = fixture.run();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert_eq!(
        fs::read_to_string(fixture.source.join("journal/CTCOMD.csv")).unwrap(),
        concat!(
            "subjournal,voucher,account,amount\n",
            "00,000001,100,15.00\n",
            "00,000002,200,20.00\n",
        )
    );
    assert_eq!(
        fs::read_to_string(fixture.output.join("journal/CTCOMD.csv")).unwrap(),
        concat!(
            "subjournal,voucher,account,amount\n",
            "00,000001,300,15.00\n",
            "00,000002,200,20.00\n",
        )
    );
    assert_eq!(
        fs::read_to_string(fixture.output.join("company.txt")).unwrap(),
        "preserve this file\n"
    );
    assert_eq!(
        fs::read_to_string(fixture.output.join("accounts.csv")).unwrap(),
        "code,name\n200,Existing\n300,Replacement\n"
    );
    let report = csv_contents(&fixture.output.join("CTUTIL60-HOMOLOGACION.csv"));
    assert_eq!(report.len(), 2);
    assert_eq!(report[0][..2], ["criteria", "partial"]);
    assert_eq!(
        report[1],
        [
            "detail",
            "partial",
            "CTCOMD",
            r#"[["subjournal","00"],["voucher","000001"]]"#,
            "account",
            "100",
            "300",
        ]
    );
    let report_name = format!(
        "ctutil60-homologation-{}-{}.csv",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    );
    let report_data = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("target")
        .join(&report_name);
    fs::copy(
        fixture.output.join("CTUTIL60-HOMOLOGACION.csv"),
        &report_data,
    )
    .unwrap();
    let report_pdf = report_data.with_extension("pdf");
    let typst = Command::new("typst")
        .args(["compile", "--root", env!("CARGO_MANIFEST_DIR"), "--input"])
        .arg(format!("data=../target/{report_name}"))
        .arg(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/reports/ctutil60-homologacion.typ"
        ))
        .arg(&report_pdf)
        .output()
        .unwrap();
    let pdf_exists = report_pdf.is_file();
    let _ = fs::remove_file(&report_data);
    let _ = fs::remove_file(&report_pdf);
    assert!(
        typst.status.success(),
        "{}",
        String::from_utf8_lossy(&typst.stderr)
    );
    assert!(pdf_exists);
}

#[test]
fn homologation_rejects_unmapped_missing_account_without_publishing_output() {
    let fixture = Fixture::new("subjournal,voucher,account,amount\n00,000001,999,15.00\n");
    let result = fixture.run();
    assert!(!result.status.success());
    assert!(String::from_utf8_lossy(&result.stderr).contains("add an explicit mapping"));
    assert!(!fixture.output.exists());
    assert_eq!(
        fs::read_to_string(fixture.source.join("journal/CTCOMD.csv")).unwrap(),
        "subjournal,voucher,account,amount\n00,000001,999,15.00\n"
    );
}
