use std::{
    fs,
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

#[test]
fn sql_module_route_modifies_and_lists_native_csv_counters() {
    let root = std::env::temp_dir().join(format!(
        "contable-ctnume01-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir_all(&root).unwrap();
    let numbering = root.join("numbering.csv");
    let subjournals = root.join("subjournals.csv");
    fs::write(
        &numbering,
        "month,subjournal,last_number\n2026-03,A1,0004\n",
    )
    .unwrap();
    fs::write(&subjournals, "code,name\nA1,General\n").unwrap();

    let modified = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ctnume01", "modificar"])
        .arg(&numbering)
        .arg(&subjournals)
        .args(["2026-03", "A1", "0012"])
        .output()
        .unwrap();
    assert!(
        modified.status.success(),
        "{}",
        String::from_utf8_lossy(&modified.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&modified.stdout),
        "month,subjournal,last_number\n2026-03,A1,0012\n"
    );
    fs::write(&numbering, &modified.stdout).unwrap();

    let listed = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ctnume01", "listar"])
        .arg(&numbering)
        .arg("0012")
        .output()
        .unwrap();
    assert!(listed.status.success());
    assert_eq!(
        String::from_utf8_lossy(&listed.stdout),
        "month,subjournal,last_number\n2026-03,A1,0012\n"
    );
    fs::remove_dir_all(root).unwrap();
}
