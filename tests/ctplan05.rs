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
            std::env::temp_dir().join(format!("contable-ctplan05-{}-{id}", std::process::id()));
        match fs::create_dir(&path) {
            Ok(()) => return path,
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => panic!("create CTPLAN05 fixture directory: {error}"),
        }
    }
}

fn assert_success(result: &std::process::Output) {
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
fn ctplan05_consults_all_accounts_or_matches_by_code_and_name() {
    let dir = temp_dir();
    let accounts = dir.join("accounts.csv");
    let original = concat!(
        "code,name,type,legacy_note\n",
        "201,Caja chica,A,third\n",
        "101,Caja principal,A,first\n",
        "102,Bancos,P,second\n",
    );
    fs::write(&accounts, original).unwrap();

    let all = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ctplan05"])
        .arg(&accounts)
        .output()
        .unwrap();
    assert_success(&all);
    assert_eq!(
        String::from_utf8(all.stdout).unwrap(),
        "code,name\n101,Caja principal\n102,Bancos\n201,Caja chica\n"
    );

    let code_match = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ctplan05"])
        .arg(&accounts)
        .arg("02")
        .output()
        .unwrap();
    assert_success(&code_match);
    assert_eq!(
        String::from_utf8(code_match.stdout).unwrap(),
        "code,name\n102,Bancos\n"
    );

    let selected = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ctplan05"])
        .arg(&accounts)
        .arg("caja")
        .output()
        .unwrap();
    assert_success(&selected);
    assert_eq!(
        String::from_utf8(selected.stdout).unwrap(),
        "code,name\n101,Caja principal\n201,Caja chica\n"
    );

    assert_eq!(fs::read_to_string(&accounts).unwrap(), original);
    fs::remove_dir_all(dir).unwrap();
}
