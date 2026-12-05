use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
    time::{SystemTime, UNIX_EPOCH},
};

fn temp_dir() -> PathBuf {
    let directory = std::env::temp_dir().join(format!(
        "contable-tipos-pago-programa-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&directory).unwrap();
    directory
}

fn cli(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(args)
        .output()
        .unwrap()
}

#[test]
fn imports_table_51_and_pgp_rows_into_native_csv() {
    let directory = temp_dir();
    let table_51 = directory.join("CTG.csv");
    fs::write(
        &table_51,
        concat!(
            "_deleted,TCOD,TCLAVE,TDESCRI\n",
            "false,51,02,Transferencia\n",
            "false,06,01,Factura\n",
            "false,51,01,Efectivo\n",
            "true,51,03,Eliminado\n",
        ),
    )
    .unwrap();
    let methods = cli(&[
        "tipo-pago-programa",
        "medios",
        "importar",
        table_51.to_str().unwrap(),
    ]);
    assert!(
        methods.status.success(),
        "{}",
        String::from_utf8_lossy(&methods.stderr)
    );
    assert_eq!(
        String::from_utf8(methods.stdout).unwrap(),
        "code,name\n01,Efectivo\n02,Transferencia\n"
    );

    let legacy = directory.join("PGP01.csv");
    fs::write(
        &legacy,
        concat!(
            "_deleted,CP_CPROGRA,CP_CMEDPAG,CP_CUSUCRE,CP_DFECCRE,CP_CMODULO\n",
            "false,CTMOVI09,02,ADMIN,2025-01-03,SP\n",
            "true,CTMOVI09,01,ADMIN,2025-01-03,SP\n",
        ),
    )
    .unwrap();
    let imported = cli(&[
        "tipo-pago-programa",
        "importar",
        "PGP01",
        legacy.to_str().unwrap(),
    ]);
    assert!(
        imported.status.success(),
        "{}",
        String::from_utf8_lossy(&imported.stderr)
    );
    assert_eq!(
        String::from_utf8(imported.stdout).unwrap(),
        concat!(
            "source_table,program,payment_method,module,created_by,created_date\n",
            "PGP01,CTMOVI09,02,SP,ADMIN,2025-01-03\n",
        )
    );
    fs::remove_dir_all(directory).unwrap();
}

#[test]
fn configuration_replaces_one_program_module_and_table_scope() {
    let directory = temp_dir();
    let settings = directory.join("settings.csv");
    let methods = directory.join("methods.csv");
    let selection = directory.join("selection.csv");
    fs::write(
        &settings,
        concat!(
            "source_table,program,payment_method,module,created_by,created_date\n",
            "PGP01,CTCHEQ01,01,SP,OLD,2025-01-01\n",
            "PGP01,CTCHEQ01,02,SP,OLD,2025-01-01\n",
            "PGP01,CTMOVI09,01,SP,OLD,2025-01-01\n",
            "PGP01,CTCHEQ01,01,CO,OLD,2025-01-01\n",
            "PGP02,CTCHEQ01,01,SP,OLD,2025-01-01\n",
        ),
    )
    .unwrap();
    fs::write(
        &methods,
        "code,name\n01,Efectivo\n02,Transferencia\n03,Cheque\n",
    )
    .unwrap();
    fs::write(&selection, "code\n02\n03\n").unwrap();

    let configured = cli(&[
        "tipo-pago-programa",
        "configurar",
        settings.to_str().unwrap(),
        methods.to_str().unwrap(),
        "PGP01",
        "SP",
        "CTCHEQ01",
        "DUBU",
        "2026-12-05",
        selection.to_str().unwrap(),
    ]);
    assert!(
        configured.status.success(),
        "{}",
        String::from_utf8_lossy(&configured.stderr)
    );
    let configured = String::from_utf8(configured.stdout).unwrap();
    assert!(configured.contains("PGP01,CTCHEQ01,02,SP,DUBU,2026-12-05\n"));
    assert!(configured.contains("PGP01,CTCHEQ01,03,SP,DUBU,2026-12-05\n"));
    assert!(!configured.contains("PGP01,CTCHEQ01,01,SP,"));
    assert!(configured.contains("PGP01,CTMOVI09,01,SP,OLD,2025-01-01\n"));
    assert!(configured.contains("PGP01,CTCHEQ01,01,CO,OLD,2025-01-01\n"));
    assert!(configured.contains("PGP02,CTCHEQ01,01,SP,OLD,2025-01-01\n"));

    fs::write(&selection, "code\n99\n").unwrap();
    let unknown_method = cli(&[
        "tipo-pago-programa",
        "configurar",
        settings.to_str().unwrap(),
        methods.to_str().unwrap(),
        "PGP01",
        "SP",
        "CTCHEQ01",
        "DUBU",
        "2026-12-05",
        selection.to_str().unwrap(),
    ]);
    assert!(!unknown_method.status.success());
    assert!(String::from_utf8_lossy(&unknown_method.stderr).contains("unknown payment method 99"));

    fs::write(&selection, "code\n").unwrap();
    let cleared = cli(&[
        "tipo-pago-programa",
        "configurar",
        settings.to_str().unwrap(),
        methods.to_str().unwrap(),
        "PGP01",
        "SP",
        "CTCHEQ01",
        "DUBU",
        "2026-12-05",
        selection.to_str().unwrap(),
    ]);
    assert!(
        cleared.status.success(),
        "{}",
        String::from_utf8_lossy(&cleared.stderr)
    );
    let cleared = String::from_utf8(cleared.stdout).unwrap();
    assert!(!cleared.contains("PGP01,CTCHEQ01,,SP,"));
    assert!(!cleared.contains("PGP01,CTCHEQ01,01,SP,"));
    assert!(cleared.contains("PGP01,CTMOVI09,01,SP,OLD,2025-01-01\n"));

    fs::remove_dir_all(directory).unwrap();
}
