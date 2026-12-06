use std::{
    fs,
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

fn cli(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(args)
        .output()
        .unwrap()
}

#[test]
fn imports_and_maintains_table_26_areas_with_journal_reference_protection() {
    let dir = std::env::temp_dir().join(format!(
        "contable-areas-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&dir).unwrap();
    let ctg = dir.join("CTG.csv");
    let areas = dir.join("areas.csv");
    let journal = dir.join("journal.csv");
    fs::write(
        &ctg,
        concat!(
            "_deleted,TCOD,TCLAVE,TDESCRI,TDATE,THORA\n",
            "false,91,000,APERTURA,20231126,03:57\n",
            "false,91,101,INGRESOS,20231126,03:57\n",
            "false,91,201,EGRESOS,20231126,03:57\n",
            "true,91,999,Deleted,20231126,03:57\n",
            "false,26,001,Administración   000,20231126,03:57\n",
            "false,26,002,Operaciones,20231126,03:57\n",
            "false,26,010,Cobranza a clientes   101,20231126,03:57\n",
            "false,02,01,Compras,20231126,03:57\n",
            "true,26,999,Deleted,20231126,03:57\n"
        ),
    )
    .unwrap();

    let imported = cli(&["areas", "importar", ctg.to_str().unwrap()]);
    assert!(
        imported.status.success(),
        "{}",
        String::from_utf8_lossy(&imported.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&imported.stdout),
        "code,name,group_code\n001,Administración,000\n002,Operaciones,\n010,Cobranza a clientes,101\n"
    );
    let groups = cli(&["areas", "grupos", "importar", ctg.to_str().unwrap()]);
    assert!(groups.status.success());
    assert_eq!(
        String::from_utf8_lossy(&groups.stdout),
        "code,name\n000,APERTURA\n101,INGRESOS\n201,EGRESOS\n"
    );
    let groups_path = dir.join("groups.csv");
    fs::write(&groups_path, &groups.stdout).unwrap();
    fs::write(&areas, &imported.stdout).unwrap();
    let original = fs::read(&areas).unwrap();

    let listed = cli(&["areas", "listar", areas.to_str().unwrap(), "admin"]);
    assert!(listed.status.success());
    assert_eq!(
        String::from_utf8(listed.stdout).unwrap(),
        "code,name,group_code\n001,Administración,000\n"
    );

    let added = cli(&[
        "areas",
        "agregar",
        areas.to_str().unwrap(),
        "003",
        "Almacén",
    ]);
    assert!(added.status.success());
    assert_eq!(fs::read(&areas).unwrap(), original);
    assert!(String::from_utf8_lossy(&added.stdout).contains("003,Almacén"));
    assert!(String::from_utf8_lossy(&added.stdout).contains("003,Almacén,"));
    let duplicate = cli(&[
        "areas",
        "agregar",
        areas.to_str().unwrap(),
        "001",
        "Duplicada",
    ]);
    assert!(!duplicate.status.success());
    let long_code = cli(&["areas", "agregar", areas.to_str().unwrap(), "0001", "Larga"]);
    assert!(!long_code.status.success());
    let long_name = "x".repeat(61);
    let long_description = cli(&[
        "areas",
        "agregar",
        areas.to_str().unwrap(),
        "003",
        &long_name,
    ]);
    assert!(!long_description.status.success());

    fs::write(&areas, &added.stdout).unwrap();
    let modified = cli(&[
        "areas",
        "modificar",
        areas.to_str().unwrap(),
        "003",
        "Depósito",
    ]);
    assert!(modified.status.success());
    assert!(String::from_utf8_lossy(&modified.stdout).contains("003,Depósito"));
    fs::write(&areas, &modified.stdout).unwrap();

    let assigned = cli(&[
        "areas",
        "asignar-grupo",
        areas.to_str().unwrap(),
        groups_path.to_str().unwrap(),
        "003",
        "201",
    ]);
    assert!(assigned.status.success());
    assert!(String::from_utf8_lossy(&assigned.stdout).contains("003,Depósito,201"));
    let unknown_group = cli(&[
        "areas",
        "asignar-grupo",
        areas.to_str().unwrap(),
        groups_path.to_str().unwrap(),
        "003",
        "999",
    ]);
    assert!(!unknown_group.status.success());
    let cleared = cli(&[
        "areas",
        "asignar-grupo",
        areas.to_str().unwrap(),
        groups_path.to_str().unwrap(),
        "003",
        "-",
    ]);
    assert!(cleared.status.success());
    assert!(String::from_utf8_lossy(&cleared.stdout).contains("003,Depósito,"));
    fs::write(&areas, &assigned.stdout).unwrap();

    fs::write(
        &journal,
        "date,subjournal,voucher,currency,account,area,side,amount\n2024-03-01,01,1,PEN,101,001,D,10.00\n",
    )
    .unwrap();
    let referenced = cli(&[
        "areas",
        "eliminar",
        areas.to_str().unwrap(),
        journal.to_str().unwrap(),
        "001",
    ]);
    assert!(!referenced.status.success());
    assert!(String::from_utf8_lossy(&referenced.stderr).contains("used by the journal"));

    let deleted = cli(&[
        "areas",
        "eliminar",
        areas.to_str().unwrap(),
        journal.to_str().unwrap(),
        "003",
    ]);
    assert!(deleted.status.success());
    assert!(!String::from_utf8_lossy(&deleted.stdout).contains("003,"));
    fs::remove_dir_all(dir).unwrap();
}
