use std::{
    fs,
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

#[test]
fn mantiene_tipos_de_cambio() {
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
    fs::write(&path, &output).unwrap();
    let non_month_end = call("agregar", &["2024-02-28", "UZ", "3.70", "3.80"]);
    assert!(!non_month_end.status.success());
    let month_end = call("agregar", &["2024-02-29", "UZ", "3.70", "3.80"]);
    assert!(month_end.status.success());
    let month_output = String::from_utf8(month_end.stdout).unwrap();
    assert!(month_output.contains("2024-02-29,UZ,3.70,3.80"));
    let month_rates = dir.join("month-rates.csv");
    fs::write(&month_rates, &month_output).unwrap();
    let emitted = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["tipo-cambio", "emitir"])
        .arg(&month_rates)
        .arg("2024-02-29")
        .output()
        .unwrap();
    assert!(emitted.status.success());
    let emitted = String::from_utf8(emitted.stdout).unwrap();
    assert!(emitted.contains("2024-02-29,US,3.7123456,3.7600000"));
    assert!(emitted.contains("2024-02-29,UZ,3.70,3.80"));
    assert!(!emitted.contains("2024-02-28"));
    let no_rates = call("emitir", &["2024-03-01"]);
    assert!(!no_rates.status.success());
    assert!(
        String::from_utf8_lossy(&no_rates.stderr).contains("exchange rates not found for date")
    );
    let invalid_report = call("emitir", &["2023-02-29"]);
    assert!(!invalid_report.status.success());
    assert!(String::from_utf8_lossy(&invalid_report.stderr).contains("invalid date"));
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

    let modified = call("modificar", &["2024-02-29", "US", "3.72", "3.77"]);
    assert!(
        modified.status.success(),
        "{}",
        String::from_utf8_lossy(&modified.stderr)
    );
    assert_eq!(fs::read_to_string(&path).unwrap(), output);
    let updated = String::from_utf8(modified.stdout).unwrap();
    assert!(updated.contains("2024-02-29,US,3.72,3.77"));
    fs::write(&path, &updated).unwrap();
    let found = call("consultar", &["2024-02-29", "US"]);
    assert!(found.status.success());
    assert!(
        String::from_utf8(found.stdout)
            .unwrap()
            .contains("3.72,3.77")
    );

    let deleted = call("eliminar", &["2024-02-29", "US"]);
    assert!(deleted.status.success());
    assert_eq!(fs::read_to_string(&path).unwrap(), updated);
    let deleted_output = String::from_utf8(deleted.stdout).unwrap();
    assert_eq!(
        deleted_output,
        "date,currency,buy,sell\n2024-02-28,US,3.700000,3.750000\n"
    );
    fs::write(&path, deleted_output).unwrap();
    let missing = call("eliminar", &["2024-02-29", "US"]);
    assert!(!missing.status.success());
    assert!(missing.stdout.is_empty());

    let invalid = call("agregar", &["2023-02-29", "US", "3.70", "3.80"]);
    assert!(!invalid.status.success());
    let zero = call("agregar", &["2024-03-01", "US", "0.00", "3.80"]);
    assert!(!zero.status.success());
    fs::remove_dir_all(dir).unwrap();
}
