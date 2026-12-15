use std::{
    fs,
    process::{Command, Output},
    time::{SystemTime, UNIX_EPOCH},
};

fn cli(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(args)
        .output()
        .unwrap()
}

fn stdout(output: Output) -> String {
    String::from_utf8(output.stdout).unwrap()
}

#[test]
fn imports_and_maintains_annexes_against_table_07() {
    let dir = std::env::temp_dir().join(format!(
        "contable-anexos-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&dir).unwrap();
    let ctg = dir.join("CTG.csv");
    let types = dir.join("annex-types.csv");
    let can = dir.join("CAN.csv");
    let annexes = dir.join("annexes.csv");
    fs::write(
        &ctg,
        concat!(
            "_deleted,TCOD,TCLAVE,TDESCRI,TDATE,THORA\n",
            "false,00,07,PLAN - TIPO DE ANEXO,20231126,03:57\n",
            "false,07,,SIN ANEXO,20231126,03:57\n",
            "false,07,C,CLIENTES,20231126,03:57\n",
            "false,07,P,PROVEEDORES,20231126,03:57\n",
            "false,07,V,VARIOS,20231126,03:57\n",
            "true,07,Z,TIPO BORRADO,20231126,03:57\n"
        ),
    )
    .unwrap();

    let imported_types = cli(&["anexos", "tipos", "importar", ctg.to_str().unwrap()]);
    assert!(
        imported_types.status.success(),
        "{}",
        String::from_utf8_lossy(&imported_types.stderr)
    );
    assert_eq!(
        stdout(imported_types),
        concat!(
            "code,name\n",
            ",SIN ANEXO\n",
            "C,CLIENTES\n",
            "P,PROVEEDORES\n",
            "V,VARIOS\n"
        )
    );
    fs::write(
        &types,
        "code,name\n,SIN ANEXO\nC,CLIENTES\nP,PROVEEDORES\nV,VARIOS\n",
    )
    .unwrap();

    let original_types = fs::read(&types).unwrap();
    let added_type = cli(&[
        "anexos",
        "tipos",
        "agregar",
        types.to_str().unwrap(),
        "Z",
        "OTROS",
    ]);
    assert!(added_type.status.success());
    assert_eq!(fs::read(&types).unwrap(), original_types);
    assert_eq!(
        stdout(added_type),
        concat!(
            "code,name\n",
            ",SIN ANEXO\n",
            "C,CLIENTES\n",
            "P,PROVEEDORES\n",
            "V,VARIOS\n",
            "Z,OTROS\n"
        )
    );
    fs::write(
        &types,
        "code,name\n,SIN ANEXO\nC,CLIENTES\nP,PROVEEDORES\nV,VARIOS\nZ,OTROS\n",
    )
    .unwrap();
    let type_list = cli(&[
        "anexos",
        "tipos",
        "listar",
        types.to_str().unwrap(),
        "proveedores",
    ]);
    assert!(type_list.status.success());
    assert_eq!(stdout(type_list), "code,name\nP,PROVEEDORES\n");

    fs::write(
        &can,
        concat!(
            "_deleted,AVANEXO,ACODANE,ADESANE,AREFANE,ARUC,ACODMON,AESTADO,ADATE,AHORA,AVRETE,APORRE\n",
            "false,C,0000,CLIENTES VARIOS,,,,V,20231126,03:57,Y,0.000\n",
            "false,C,20100000001,CLIENTE DE PRUEBA,AV. EJEMPLO 123,20100000001,MN,V,20231126,03:57,N,0.000\n",
            "false,P,EXT0001,PROVEEDOR EXTRANJERO,REFERENCIA,EXT001,,V,20231126,03:57,N,0.000\n",
            "true,P,ELIMINADO,NO IMPORTAR,,20100000002,MN,V,20231126,03:57,N,0.000\n"
        ),
    )
    .unwrap();

    let imported = cli(&[
        "anexos",
        "importar",
        can.to_str().unwrap(),
        types.to_str().unwrap(),
    ]);
    assert!(
        imported.status.success(),
        "{}",
        String::from_utf8_lossy(&imported.stderr)
    );
    let imported_csv = stdout(imported);
    assert_eq!(
        imported_csv,
        concat!(
            "type,code,name,reference,ruc,currency,status,legacy_adate,legacy_ahora,legacy_avrete,legacy_aporre,person_type,paternal_surname,maternal_surname,given_names,identity_document_type,identity_document_number,nationality,national_foreign_type_code,tax_residency_status,phone,address,province,department,country,postal_code,provider_sex,provider_email,provider_essalud_vida,provider_domicile_code,provider_road_type,provider_road_name,provider_road_number,provider_interior,provider_zone_type,provider_zone_name,provider_reference,provider_ubigeo,provider_situation,provider_double_tax_treaty\n",
            "C,0000,CLIENTES VARIOS,,,,V,20231126,03:57,Y,0.000,,,,,,,,,,,,,,,,,,,,,,,,,,,,,\n",
            "C,20100000001,CLIENTE DE PRUEBA,AV. EJEMPLO 123,20100000001,MN,V,20231126,03:57,N,0.000,,,,,,,,,,,,,,,,,,,,,,,,,,,,,\n",
            "P,EXT0001,PROVEEDOR EXTRANJERO,REFERENCIA,EXT001,,V,20231126,03:57,N,0.000,,,,,,,,,,,,,,,,,,,,,,,,,,,,,\n"
        )
    );
    fs::write(&annexes, imported_csv).unwrap();

    let source = fs::read(&annexes).unwrap();
    let listed = cli(&[
        "anexos",
        "listar",
        annexes.to_str().unwrap(),
        types.to_str().unwrap(),
        "proveedor extranjero",
    ]);
    assert!(listed.status.success());
    assert_eq!(fs::read(&annexes).unwrap(), source);
    assert_eq!(
        stdout(listed),
        concat!(
            "type,code,name,reference,ruc,currency,status,legacy_adate,legacy_ahora,legacy_avrete,legacy_aporre,person_type,paternal_surname,maternal_surname,given_names,identity_document_type,identity_document_number,nationality,national_foreign_type_code,tax_residency_status,phone,address,province,department,country,postal_code,provider_sex,provider_email,provider_essalud_vida,provider_domicile_code,provider_road_type,provider_road_name,provider_road_number,provider_interior,provider_zone_type,provider_zone_name,provider_reference,provider_ubigeo,provider_situation,provider_double_tax_treaty,row\n",
            "P,EXT0001,PROVEEDOR EXTRANJERO,REFERENCIA,EXT001,,V,20231126,03:57,N,0.000,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,3\n"
        )
    );

    let added = cli(&[
        "anexos",
        "agregar",
        annexes.to_str().unwrap(),
        types.to_str().unwrap(),
        "P",
        "EXT0002",
        "OTRO PROVEEDOR",
        "-",
        "EXTENDED-ID-123456",
        "US",
        "V",
    ]);
    assert!(added.status.success());
    assert_eq!(fs::read(&annexes).unwrap(), source);
    fs::write(&annexes, &added.stdout).unwrap();
    let modify_input = fs::read(&annexes).unwrap();

    let unknown_type = cli(&[
        "anexos",
        "agregar",
        annexes.to_str().unwrap(),
        types.to_str().unwrap(),
        "X",
        "001",
        "UNKNOWN TYPE",
        "-",
        "123",
        "MN",
        "V",
    ]);
    assert!(!unknown_type.status.success());
    assert!(String::from_utf8_lossy(&unknown_type.stderr).contains("unknown annex type X"));
    assert!(unknown_type.stdout.is_empty());

    let missing_ruc = cli(&[
        "anexos",
        "agregar",
        annexes.to_str().unwrap(),
        types.to_str().unwrap(),
        "C",
        "999",
        "MISSING RUC",
        "-",
        "-",
        "-",
        "V",
    ]);
    assert!(!missing_ruc.status.success());
    assert!(
        String::from_utf8_lossy(&missing_ruc.stderr)
            .contains("RUC is required for client and supplier annexes")
    );
    assert!(missing_ruc.stdout.is_empty());

    let invalid_currency = cli(&[
        "anexos",
        "agregar",
        annexes.to_str().unwrap(),
        types.to_str().unwrap(),
        "V",
        "BANK",
        "Bank",
        "-",
        "-",
        "GB",
        "V",
    ]);
    assert!(!invalid_currency.status.success());
    assert!(
        String::from_utf8_lossy(&invalid_currency.stderr)
            .contains("annex currency must be MN, US, or empty")
    );
    assert!(invalid_currency.stdout.is_empty());

    let duplicate = cli(&[
        "anexos",
        "agregar",
        annexes.to_str().unwrap(),
        types.to_str().unwrap(),
        "C",
        "0000",
        "DUPLICATE",
        "-",
        "-",
        "-",
        "V",
    ]);
    assert!(!duplicate.status.success());
    assert!(String::from_utf8_lossy(&duplicate.stderr).contains("duplicate annex C/0000"));

    let modified = cli(&[
        "anexos",
        "modificar",
        annexes.to_str().unwrap(),
        types.to_str().unwrap(),
        "2",
        "C",
        "20100000001",
        "CLIENTE MODIFICADO",
        "REFERENCIA NUEVA",
        "20100000001",
        "US",
        "A",
    ]);
    assert!(
        modified.status.success(),
        "{}",
        String::from_utf8_lossy(&modified.stderr)
    );
    assert_eq!(fs::read(&annexes).unwrap(), modify_input);
    assert!(String::from_utf8_lossy(&modified.stdout).contains(
        "C,20100000001,CLIENTE MODIFICADO,REFERENCIA NUEVA,20100000001,US,A,20231126,03:57,N,0.000"
    ));
    fs::write(&annexes, &modified.stdout).unwrap();

    let deleted_input = fs::read(&annexes).unwrap();
    let removed = cli(&[
        "anexos",
        "eliminar",
        annexes.to_str().unwrap(),
        types.to_str().unwrap(),
        "1",
    ]);
    assert!(removed.status.success());
    assert_eq!(fs::read(&annexes).unwrap(), deleted_input);
    assert!(!String::from_utf8_lossy(&removed.stdout).contains("CLIENTES VARIOS"));

    fs::write(
        &annexes,
        "type,code,name,reference,ruc,currency,status\nC,123\n",
    )
    .unwrap();
    let malformed = cli(&[
        "anexos",
        "listar",
        annexes.to_str().unwrap(),
        types.to_str().unwrap(),
    ]);
    assert!(!malformed.status.success());
    assert!(malformed.stdout.is_empty());

    fs::remove_dir_all(dir).unwrap();
}
