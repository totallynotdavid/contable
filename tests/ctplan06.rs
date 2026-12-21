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
