use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
    time::{SystemTime, UNIX_EPOCH},
};

fn temp_dir() -> PathBuf {
    let path = std::env::temp_dir().join(format!(
        "contable-ctdocf01-audit-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&path).unwrap();
    path
}

fn cli(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(args)
        .output()
        .expect("run Contable CLI")
}

fn dcr_row(path: &PathBuf, code: &str) -> csv::StringRecord {
    let mut reader = csv::Reader::from_path(path).unwrap();
    reader
        .records()
        .map(Result::unwrap)
        .find(|row| row.get(0) == Some(code))
        .unwrap()
}

fn table06_row(path: &PathBuf, code: &str) -> csv::StringRecord {
    let mut reader = csv::Reader::from_path(path).unwrap();
    reader
        .records()
        .map(Result::unwrap)
        .find(|row| row.get(0) == Some("06") && row.get(1) == Some(code))
        .unwrap()
}

#[test]
fn adding_a_reference_type_can_store_creation_audit_and_update_table_06() {
    let dir = temp_dir();
    let dcr = dir.join("DCR.csv");
    let general_tables = dir.join("general-tables.csv");
    let added_dir = dir.join("added");
    let modified_dir = dir.join("modified");
    let old_description = format!("{:<58}07", "Nota de crédito");
    fs::write(
        &dcr,
        concat!(
            "CTIPDOR,CNOMDOR,CCODSNT,CUSUCRE,DFECCRE\n",
            "07,Nota de crédito,07,SIST,2024-01-02\n",
        ),
    )
    .unwrap();
    fs::write(
        &general_tables,
        format!(
            "table,code,name\n06,07,{old_description}\n06,08,{: <60}\n02,A1,General\n",
            "Factura"
        ),
    )
    .unwrap();

    let added = cli(&[
        "ctdocf01",
        "agregar",
        dcr.to_str().unwrap(),
        general_tables.to_str().unwrap(),
        added_dir.to_str().unwrap(),
        "15",
        "Boleta de prueba",
        "99",
        "--audit-user",
        "CONTA",
    ]);
    assert!(
        added.status.success(),
        "{}",
        String::from_utf8_lossy(&added.stderr)
    );

    let added_dcr = added_dir.join("DCR.csv");
    let added_tables = added_dir.join("general-tables.csv");
    let added_row = dcr_row(&added_dcr, "15");
    assert_eq!(added_row.get(1), Some("Boleta de prueba"));
    assert_eq!(added_row.get(2), Some("99"));
    assert_eq!(added_row.get(3), Some("CONTA"));
    let created_date = added_row.get(4).unwrap();
    assert_eq!(created_date.len(), 8);
    assert!(created_date.bytes().all(|byte| byte.is_ascii_digit()));

    let added_table_row = table06_row(&added_tables, "15");
    let description = added_table_row.get(2).unwrap();
    assert_eq!(description.chars().count(), 60);
    assert_eq!(&description[..58], &format!("{:<58}", "Boleta de prueba"));
    assert_eq!(&description[58..], "99");
    assert_eq!(
        table06_row(&added_tables, "07").get(2),
        Some(old_description.as_str())
    );

    let modified = cli(&[
        "ctdocf01",
        "modificar",
        added_dcr.to_str().unwrap(),
        added_tables.to_str().unwrap(),
        modified_dir.to_str().unwrap(),
        "15",
        "Boleta emitida",
        "98",
    ]);
    assert!(
        modified.status.success(),
        "{}",
        String::from_utf8_lossy(&modified.stderr)
    );
    let modified_row = dcr_row(&modified_dir.join("DCR.csv"), "15");
    assert_eq!(modified_row.get(1), Some("Boleta emitida"));
    assert_eq!(modified_row.get(2), Some("98"));
    assert_eq!(modified_row.get(3), Some("CONTA"));
    assert_eq!(modified_row.get(4), Some(created_date));
    let modified_description = table06_row(&modified_dir.join("general-tables.csv"), "15");
    assert_eq!(
        modified_description.get(2).unwrap(),
        format!("{:<58}98", "Boleta emitida")
    );

    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn new_reference_types_without_an_audit_user_leave_both_audit_fields_empty() {
    let dir = temp_dir();
    let dcr = dir.join("DCR.csv");
    let general_tables = dir.join("general-tables.csv");
    let output_dir = dir.join("added");
    fs::write(&dcr, "CTIPDOR,CNOMDOR,CCODSNT,CUSUCRE,DFECCRE\n").unwrap();
    fs::write(&general_tables, "table,code,name\n").unwrap();

    let added = cli(&[
        "ctdocf01",
        "agregar",
        dcr.to_str().unwrap(),
        general_tables.to_str().unwrap(),
        output_dir.to_str().unwrap(),
        "15",
        "Boleta de prueba",
        "99",
    ]);
    assert!(
        added.status.success(),
        "{}",
        String::from_utf8_lossy(&added.stderr)
    );
    let row = dcr_row(&output_dir.join("DCR.csv"), "15");
    assert_eq!(row.get(3), Some(""));
    assert_eq!(row.get(4), Some(""));

    fs::remove_dir_all(dir).unwrap();
}
