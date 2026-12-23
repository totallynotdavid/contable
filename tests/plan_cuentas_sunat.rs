use std::{
    fs,
    process::{Command, Output},
    sync::atomic::{AtomicUsize, Ordering},
};

static NEXT_TEMP_DIR: AtomicUsize = AtomicUsize::new(0);

fn temp_dir() -> std::path::PathBuf {
    loop {
        let sequence = NEXT_TEMP_DIR.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "contable-plan-cuentas-sunat-{}-{sequence}",
            std::process::id()
        ));
        match fs::create_dir(&path) {
            Ok(()) => return path,
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => panic!("create temporary fixture directory: {error}"),
        }
    }
}

fn cli(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(args)
        .output()
        .unwrap()
}

fn text(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn error(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

#[test]
fn imports_and_maintains_the_independent_sunat_chart_through_the_cli() {
    let dir = temp_dir();
    let source = dir.join("source.csv");
    let chart = dir.join("sunat-accounts.csv");
    let source_data = concat!(
        "code,name,indicator\n",
        "20,Patrimony,2\n",
        "10,Assets,2\n",
        "30,Results,3\n"
    );
    fs::write(&source, source_data).unwrap();

    let initialized = cli(&["plan-cuentas-sunat", "inicializar"]);
    assert!(initialized.status.success(), "{}", error(&initialized));
    assert_eq!(text(&initialized), "code,name,indicator\n");

    let imported = cli(&["plan-cuentas-sunat", "importar", source.to_str().unwrap()]);
    assert!(imported.status.success(), "{}", error(&imported));
    assert_eq!(text(&imported), source_data);
    assert_eq!(fs::read_to_string(&source).unwrap(), source_data);
    fs::write(&chart, text(&imported)).unwrap();

    let listed = cli(&["plan-cuentas-sunat", "listar", chart.to_str().unwrap()]);
    assert!(listed.status.success(), "{}", error(&listed));
    assert_eq!(text(&listed), source_data);

    let sorted = cli(&["plan-cuentas-sunat", "ordenar", chart.to_str().unwrap()]);
    assert!(sorted.status.success(), "{}", error(&sorted));
    assert_eq!(
        text(&sorted),
        "code,name,indicator\n10,Assets,2\n20,Patrimony,2\n30,Results,3\n"
    );

    let found = cli(&[
        "plan-cuentas-sunat",
        "consultar",
        chart.to_str().unwrap(),
        "20",
    ]);
    assert!(found.status.success(), "{}", error(&found));
    assert_eq!(text(&found), "code,name,indicator\n20,Patrimony,2\n");

    let searched = cli(&[
        "plan-cuentas-sunat",
        "buscar",
        chart.to_str().unwrap(),
        "patri",
    ]);
    assert!(searched.status.success(), "{}", error(&searched));
    assert_eq!(text(&searched), "code,name,indicator\n20,Patrimony,2\n");

    let added = cli(&[
        "plan-cuentas-sunat",
        "agregar",
        chart.to_str().unwrap(),
        "40",
        "Long term liabilities",
        "2",
    ]);
    assert!(added.status.success(), "{}", error(&added));
    fs::write(&chart, text(&added)).unwrap();

    let modified = cli(&[
        "plan-cuentas-sunat",
        "modificar",
        chart.to_str().unwrap(),
        "40",
        "41",
        "Short term liabilities",
        "2",
    ]);
    assert!(modified.status.success(), "{}", error(&modified));
    assert!(text(&modified).contains("41,Short term liabilities,2\n"));
    fs::write(&chart, text(&modified)).unwrap();

    let deleted = cli(&[
        "plan-cuentas-sunat",
        "eliminar",
        chart.to_str().unwrap(),
        "41",
    ]);
    assert!(deleted.status.success(), "{}", error(&deleted));
    assert!(!text(&deleted).contains("Short term liabilities"));
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn rejects_invalid_codes_indicators_and_duplicate_accounts() {
    let dir = temp_dir();
    let chart = dir.join("sunat-accounts.csv");
    fs::write(&chart, "code,name,indicator\n10,Assets,2\n20,Patrimony,2\n").unwrap();

    let invalid_code = cli(&[
        "plan-cuentas-sunat",
        "agregar",
        chart.to_str().unwrap(),
        "1",
        "Invalid code",
        "1",
    ]);
    assert!(!invalid_code.status.success());
    assert!(error(&invalid_code).contains("two to five digits"));

    let invalid_indicator = cli(&[
        "plan-cuentas-sunat",
        "agregar",
        chart.to_str().unwrap(),
        "30",
        "Invalid indicator",
        "4",
    ]);
    assert!(!invalid_indicator.status.success());
    assert!(error(&invalid_indicator).contains("indicator must be 1, 2, or 3"));

    let duplicate = cli(&[
        "plan-cuentas-sunat",
        "agregar",
        chart.to_str().unwrap(),
        "10",
        "Duplicate",
        "2",
    ]);
    assert!(!duplicate.status.success());
    assert!(error(&duplicate).contains("duplicate SUNAT account 10"));
    fs::remove_dir_all(dir).unwrap();
}
