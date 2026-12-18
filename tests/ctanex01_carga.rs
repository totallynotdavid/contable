use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
    time::{SystemTime, UNIX_EPOCH},
};

fn temp_dir() -> PathBuf {
    let path = std::env::temp_dir().join(format!(
        "contable-ctanex01-carga-{}-{}",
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
        .unwrap()
}

fn write_inputs(dir: &std::path::Path, source: &str) -> (PathBuf, PathBuf, PathBuf, PathBuf) {
    let source_path = dir.join("source.csv");
    let annexes_path = dir.join("annexes.csv");
    let types_path = dir.join("annex-types.csv");
    let tables_path = dir.join("general-tables.csv");
    fs::write(&source_path, source).unwrap();
    fs::write(
        &annexes_path,
        "type,code,name,reference,ruc,currency,status\n",
    )
    .unwrap();
    fs::write(&types_path, "code,name\nC,Clientes\n").unwrap();
    fs::write(
        &tables_path,
        "table,code,name\nR2,PER,PERUANO\nR2,USA,ESTADOS UNIDOS\n",
    )
    .unwrap();
    (source_path, annexes_path, types_path, tables_path)
}

#[test]
fn batch_import_maps_the_recovered_sheet_into_native_annex_profiles() {
    let dir = temp_dir();
    let template = cli(&["ctanex01", "plantilla-carga"]);
    assert!(
        template.status.success(),
        "{}",
        String::from_utf8_lossy(&template.stderr)
    );
    assert_eq!(
        String::from_utf8(template.stdout).unwrap(),
        concat!(
            "Tipo Anexo,Código Anexo,Razon Social o Descripción,Direccion de Referencia,",
            "Tipo de Persona,Apellido Paterno,Apellido Materno,Nombres,RUC,",
            "Tipo Documento Identidad,Número Documento Identidad,Tipo,Moneda,Nacionalidad,¿Domiciliado?\n"
        )
    );

    let source = concat!(
        "Tipo Anexo,Código Anexo,Razon Social o Descripción,Direccion de Referencia,",
        "Tipo de Persona,Apellido Paterno,Apellido Materno,Nombres,RUC,",
        "Tipo Documento Identidad,Número Documento Identidad,Tipo,Moneda,Nacionalidad,¿Domiciliado?\n",
        "C,20100000001,,Av. Lima 123,N,Pérez,Rojas,Ana,,1,12345678,N,MN,,SI\n"
    );
    let (source_path, annexes_path, types_path, tables_path) = write_inputs(&dir, source);
    let output = cli(&[
        "ctanex01",
        "importar-csv",
        source_path.to_str().unwrap(),
        annexes_path.to_str().unwrap(),
        types_path.to_str().unwrap(),
        tables_path.to_str().unwrap(),
    ]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );

    let mut reader = csv::Reader::from_reader(output.stdout.as_slice());
    let headers = reader.headers().unwrap().clone();
    let index = |name: &str| headers.iter().position(|header| header == name).unwrap();
    let row = reader.records().next().unwrap().unwrap();
    assert_eq!(row.get(index("name")), Some("Pérez Rojas Ana"));
    assert_eq!(row.get(index("reference")), Some("Av. Lima 123"));
    assert_eq!(row.get(index("ruc")), Some("12345678"));
    assert_eq!(row.get(index("currency")), Some("MN"));
    assert_eq!(row.get(index("status")), Some("V"));
    assert_eq!(row.get(index("person_type")), Some("N"));
    assert_eq!(row.get(index("identity_document_type")), Some("1"));
    assert_eq!(row.get(index("identity_document_number")), Some("12345678"));
    assert_eq!(row.get(index("national_foreign_type_code")), Some("N"));
    assert_eq!(row.get(index("nationality")), Some("PER"));
    assert_eq!(row.get(index("tax_residency_status")), Some("domiciled"));
    assert_eq!(reader.records().count(), 0);
    assert_eq!(fs::read(source_path).unwrap(), source.as_bytes());
    assert_eq!(
        fs::read(annexes_path).unwrap(),
        b"type,code,name,reference,ruc,currency,status\n"
    );
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn batch_import_rejects_invalid_rows_without_emitting_partial_dataset() {
    let dir = temp_dir();
    let source = concat!(
        "Tipo Anexo,Código Anexo,Razon Social o Descripción,Direccion de Referencia,",
        "Tipo de Persona,Apellido Paterno,Apellido Materno,Nombres,RUC,",
        "Tipo Documento Identidad,Número Documento Identidad,Tipo,Moneda,Nacionalidad,¿Domiciliado?\n",
        "C,20100000001,,Av. Lima 123,N,Pérez,Rojas,Ana,,1,12345678,N,MN,,SI\n",
        "C,20100000002,Empresa,,J,,,,,6,1234567,N,MN,,SI\n"
    );
    let (source_path, annexes_path, types_path, tables_path) = write_inputs(&dir, source);
    let output = cli(&[
        "ctanex01",
        "importar-csv",
        source_path.to_str().unwrap(),
        annexes_path.to_str().unwrap(),
        types_path.to_str().unwrap(),
        tables_path.to_str().unwrap(),
    ]);
    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    assert!(String::from_utf8_lossy(&output.stderr).contains("row 3"));
    assert_eq!(fs::read(source_path).unwrap(), source.as_bytes());
    assert_eq!(
        fs::read(annexes_path).unwrap(),
        b"type,code,name,reference,ruc,currency,status\n"
    );
    fs::remove_dir_all(dir).unwrap();
}
