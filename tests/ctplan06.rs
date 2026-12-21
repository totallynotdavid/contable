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
            std::env::temp_dir().join(format!("contable-ctplan06-{}-{id}", std::process::id()));
        match fs::create_dir(&path) {
            Ok(()) => return path,
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => panic!("create CTPLAN06 fixture directory: {error}"),
        }
    }
}

#[test]
fn ctplan06_emits_the_inclusive_active_account_range_through_the_cli_route() {
    let dir = temp_dir();
    let accounts = dir.join("accounts.csv");
    let original = concat!(
        "_deleted,code,name,type\n",
        "false,103,Bancos,A\n",
        "true,102,Deleted,P\n",
        "false,099,Before,A\n",
        "false,101,Caja,A\n",
        "false,104,After,P\n",
    );
    fs::write(&accounts, original).unwrap();

    let result = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ctplan06"])
        .arg(&accounts)
        .args(["101", "103"])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert_eq!(
        String::from_utf8(result.stdout).unwrap(),
        "_deleted,code,name,type\nfalse,101,Caja,A\nfalse,103,Bancos,A\n"
    );
    assert_eq!(fs::read_to_string(&accounts).unwrap(), original);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn ctplan06_route_renders_the_selected_accounts_with_the_typst_template() {
    let dir = temp_dir();
    let accounts = dir.join("accounts.csv");
    let report_data = dir.join("report-data.csv");
    let pdf = dir.join("report.pdf");
    let original = concat!(
        "_deleted,code,name,type,balance_level,annex_type,requires_cost_center,balance_sheet_format\n",
        "false,103,Bancos,A,2,0,true,10\n",
        "true,102,Deleted,P,1,,false,20\n",
        "false,099,Before,A,1,,false,10\n",
        "false,101,Caja,A,1,0,false,10\n",
        "false,104,After,P,1,,false,20\n",
    );
    fs::write(&accounts, original).unwrap();

    let result = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ctplan06"])
        .arg(&accounts)
        .args(["101", "103"])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    fs::write(&report_data, result.stdout).unwrap();

    let template = format!("{}/reports/ctplan06.typ", env!("CARGO_MANIFEST_DIR"));
    let result = Command::new("typst")
        .args(["compile", "--root", "/", "--input"])
        .arg(format!("data={}", report_data.display()))
        .args([
            "--input",
            "start=101",
            "--input",
            "end=103",
            "--input",
            "help=S",
            "--input",
            "spacing=2",
        ])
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
    let text = String::from_utf8(text.stdout).unwrap();
    let caja = text.find("Caja").unwrap();
    let bancos = text.find("Bancos").unwrap();
    assert!(caja < bancos);
    assert!(text.contains("Ayuda del plan de cuentas"));
    assert!(text.contains("Espaciado: 2"));
    assert!(text.contains("Paridad parcial"));
    assert!(!text.contains("Deleted"));
    assert!(!text.contains("Before"));
    assert!(!text.contains("After"));
    assert_eq!(fs::read_to_string(&accounts).unwrap(), original);
    fs::remove_dir_all(dir).unwrap();
}
