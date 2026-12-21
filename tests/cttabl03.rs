use std::{
    fs,
    path::Path,
    process::{Command, Output},
    sync::atomic::{AtomicUsize, Ordering},
};

static NEXT_FIXTURE_ID: AtomicUsize = AtomicUsize::new(0);

fn temp_dir() -> std::path::PathBuf {
    loop {
        let id = NEXT_FIXTURE_ID.fetch_add(1, Ordering::Relaxed);
        let path =
            std::env::temp_dir().join(format!("contable-cttabl03-{}-{id}", std::process::id()));
        match fs::create_dir(&path) {
            Ok(()) => return path,
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => panic!("create CTTABL03 fixture directory: {error}"),
        }
    }
}

fn cli(source: &Path, selected_table: Option<&str>) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_contable"));
    command.arg("cttabl03").arg(source);
    if let Some(table) = selected_table {
        command.arg(table);
    }
    command.output().unwrap()
}

fn assert_success(output: &Output) {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn cttabl03_emits_selected_and_all_active_tables_through_the_legacy_route() {
    let dir = temp_dir();
    let source = dir.join("CTG.csv");
    let report_csv = dir.join("general-tables.csv");
    let report_pdf = dir.join("general-tables.pdf");
    let original = concat!(
        "_deleted,TCOD,TCLAVE,TDESCRI\n",
        "false,02,01,Compras\n",
        "false,26,01,Administración 009\n",
        "true,02,02,Deleted\n",
        "false,02,03,Diario\n",
    );
    fs::write(&source, original).unwrap();

    let selected = cli(&source, Some("02"));
    assert_success(&selected);
    assert_eq!(fs::read_to_string(&source).unwrap(), original);
    assert_eq!(
        String::from_utf8(selected.stdout).unwrap(),
        "table,code,name\n02,01,Compras\n02,03,Diario\n"
    );

    let all = cli(&source, None);
    assert_success(&all);
    assert_eq!(fs::read_to_string(&source).unwrap(), original);
    let all_csv = String::from_utf8(all.stdout).unwrap();
    assert_eq!(
        all_csv,
        concat!(
            "table,code,name\n",
            "02,01,Compras\n",
            "26,01,Administración 009\n",
            "02,03,Diario\n",
        )
    );
    fs::write(&report_csv, &all_csv).unwrap();

    let rendered = Command::new("typst")
        .args(["compile", "--root", "/", "--input"])
        .arg(format!("data={}", report_csv.display()))
        .arg(format!(
            "{}/reports/tablas-generales.typ",
            env!("CARGO_MANIFEST_DIR")
        ))
        .arg(&report_pdf)
        .output()
        .unwrap();
    assert_success(&rendered);
    let extracted = Command::new("pdftotext")
        .arg(&report_pdf)
        .arg("-")
        .output()
        .unwrap();
    assert_success(&extracted);
    let text = String::from_utf8(extracted.stdout).unwrap();
    assert!(text.contains("Compras"));
    assert!(text.contains("Administración 009"));
    assert!(text.contains("Diario"));
    assert!(!text.contains("Deleted"));
    assert!(text.contains("Trabajo parcial"));
    fs::remove_dir_all(dir).unwrap();
}
