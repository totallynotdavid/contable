use std::{
    fs,
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

#[test]
fn registra_y_consulta_tipos_de_cambio() {
    let dir = std::env::temp_dir().join(format!(
        "contable-cambio-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&dir).unwrap();
    let path = dir.join("rates.csv");
    let original = "date,currency,buy,sell\n2024-02-28,US,3.700000,3.750000\n";
    fs::write(&path, original).unwrap();
    let call = |action: &str, args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_contable"))
            .args(["tipo-cambio", action])
            .arg(&path)
            .args(args)
            .output()
            .unwrap()
    };
    let added = call("agregar", &["2024-02-29", "US", "3.7123456", "3.7600000"]);
    assert!(
        added.status.success(),
        "{}",
        String::from_utf8_lossy(&added.stderr)
    );
    assert_eq!(fs::read_to_string(&path).unwrap(), original);
    let output = String::from_utf8(added.stdout).unwrap();
    assert!(output.contains("2024-02-29,US,3.7123456,3.7600000"));
    fs::write(&path, output).unwrap();
    let found = call("consultar", &["2024-02-29", "US"]);
    assert!(found.status.success());
    assert!(
        String::from_utf8(found.stdout)
            .unwrap()
            .contains("3.7123456,3.7600000")
    );
    let duplicate = call("agregar", &["2024-02-29", "US", "3.70", "3.80"]);
    assert!(!duplicate.status.success());
    assert!(duplicate.stdout.is_empty());
    let invalid = call("agregar", &["2023-02-29", "US", "3.70", "3.80"]);
    assert!(!invalid.status.success());
    let zero = call("agregar", &["2024-03-01", "US", "0.00", "3.80"]);
    assert!(!zero.status.success());
    fs::remove_dir_all(dir).unwrap();
}
