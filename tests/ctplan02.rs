use std::{
    fs,
    process::Command,
    sync::atomic::{AtomicUsize, Ordering},
};

static NEXT_FIXTURE_ID: AtomicUsize = AtomicUsize::new(0);

fn temp_dir() -> std::path::PathBuf {
    loop {
        let id = NEXT_FIXTURE_ID.fetch_add(1, Ordering::Relaxed);
        let path =
            std::env::temp_dir().join(format!("contable-ctplan02-{}-{id}", std::process::id()));
        match fs::create_dir(&path) {
            Ok(()) => return path,
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => panic!("create CTPLAN02 fixture directory: {error}"),
        }
    }
}

#[test]
fn ctplan02_emits_automatic_accounts_in_the_inclusive_range_through_cli_route() {
    let dir = temp_dir();
    let accounts = dir.join("accounts.csv");
    let original = concat!(
        "code,name,type,registration_mode\n",
        "103,After,P,A\n",
        "101,First,A,A\n",
        "102,Manual,P,M\n",
        "100,Start,P,A\n",
        "099,Before,G,A\n",
    );
    fs::write(&accounts, original).unwrap();

    let result = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ctplan02"])
        .arg(&accounts)
        .args(["100", "103"])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert_eq!(
        String::from_utf8(result.stdout).unwrap(),
        "code,name,type\n100,Start,P\n101,First,A\n103,After,P\n"
    );
    assert_eq!(fs::read_to_string(&accounts).unwrap(), original);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn ctplan02_route_renders_selected_automatic_accounts_with_partial_parity() {
    let dir = temp_dir();
    let accounts = dir.join("accounts.csv");
    let report_data = dir.join("report-data.csv");
    let pdf = dir.join("report.pdf");
    let original = concat!(
        "code,name,type,registration_mode\n",
        "103,After,P,A\n",
        "101,First,A,A\n",
        "102,Manual,P,M\n",
        "100,Start,P,A\n",
        "099,Before,G,A\n",
    );
    fs::write(&accounts, original).unwrap();

    let result = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ctplan02"])
        .arg(&accounts)
        .args(["100", "103"])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let report_csv = String::from_utf8(result.stdout).unwrap();
    assert_eq!(
        report_csv,
        "code,name,type\n100,Start,P\n101,First,A\n103,After,P\n"
    );
    fs::write(&report_data, report_csv).unwrap();

    let template = format!(
        "{}/reports/plan-cuentas-automaticas.typ",
        env!("CARGO_MANIFEST_DIR")
    );
    let result = Command::new("typst")
        .args(["compile", "--root", "/", "--input"])
        .arg(format!("data={}", report_data.display()))
        .arg(template)
        .arg(&pdf)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );

    let text = Command::new("pdftotext")
        .arg(&pdf)
        .arg("-")
        .output()
        .unwrap();
    assert!(text.status.success());
    let text = String::from_utf8(text.stdout)
        .unwrap()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    let start = text.find("Start").unwrap();
    let first = text.find("First").unwrap();
    let after = text.find("After").unwrap();
    assert!(start < first && first < after);
    assert!(text.contains("Paridad parcial"));
    assert!(!text.contains("Manual"));
    assert!(!text.contains("Before"));
    assert_eq!(fs::read_to_string(&accounts).unwrap(), original);
    fs::remove_dir_all(dir).unwrap();
}
