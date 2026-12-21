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
            std::env::temp_dir().join(format!("contable-ctplan07-{}-{id}", std::process::id()));
        match fs::create_dir(&path) {
            Ok(()) => return path,
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => panic!("create CTPLAN07 fixture directory: {error}"),
        }
    }
}

#[test]
fn ctplan07_emits_accounts_for_the_selected_format_table() {
    let dir = temp_dir();
    let accounts = dir.join("accounts.csv");
    let formats = dir.join("formats.csv");
    let accounts_data = concat!(
        "code,name,type,balance_sheet_format,annex_type,requires_cost_center\n",
        "200,Pasivo,P,2,P,false\n",
        "601,Costo,G,,C1,true\n",
        "100,Caja,A,1,0,false\n",
        "300,Sin formato,A,,,false\n",
    );
    let formats_data = "table,code,name\n10,1,Activo\n10,2,Pasivo\n";
    fs::write(&accounts, accounts_data).unwrap();
    fs::write(&formats, formats_data).unwrap();

    let result = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ctplan07"])
        .arg(&accounts)
        .arg(&formats)
        .args(["10", "resumidos"])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert_eq!(
        String::from_utf8(result.stdout).unwrap(),
        concat!(
            "code,name,type,format_code,format_name,annex_type,requires_cost_center\n",
            "100,Caja,A,1,Activo,0,false\n",
            "200,Pasivo,P,2,Pasivo,P,false\n",
        )
    );
    assert_eq!(fs::read_to_string(&accounts).unwrap(), accounts_data);
    assert_eq!(fs::read_to_string(&formats).unwrap(), formats_data);
    fs::remove_dir_all(dir).unwrap();
}
