use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
    time::{SystemTime, UNIX_EPOCH},
};

const LEGACY: &str = concat!(
    "_deleted,FCAMPO,FFILA,FCOLUMNA,FTIPFORM,FFORMATO,FLONCAM,FESTCAM,FTIPCAM,FTEXTO\n",
    "false,txtNOMCHE,053,022,,,0,V,H,\n",
    "false,txtIMPOCH,049,083,N,\"###,###,###.##\",0,V,H,\n",
    "false,X35,028,002,,,113,V,X,\"CUENTA ANEXO REFERENCIA DEBE HABER\"\n",
    "true,txtELIMINADO,000,000,X,Invalid,0,A,T,\n",
);

struct Fixture {
    directory: PathBuf,
    legacy: PathBuf,
    native: PathBuf,
}

fn fixture() -> Fixture {
    let directory = std::env::temp_dir().join(format!(
        "contable-ctcheq04-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&directory).unwrap();
    let fixture = Fixture {
        legacy: directory.join("FORMATC.csv"),
        native: directory.join("cheque-format.csv"),
        directory,
    };
    fs::write(&fixture.legacy, LEGACY).unwrap();
    fixture
}

fn success(output: Output) -> String {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap()
}

fn failure(output: Output, expected: &str) {
    assert!(!output.status.success());
    assert!(
        String::from_utf8_lossy(&output.stderr).contains(expected),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn imports_and_maintains_the_format_layout_as_csv() {
    let fixture = fixture();
    let imported = success(
        Command::new(env!("CARGO_BIN_EXE_contable"))
            .args(["ctcheq04", "importar"])
            .arg(&fixture.legacy)
            .output()
            .unwrap(),
    );
    assert_eq!(
        imported,
        concat!(
            "control,row,column,value_type,display_format,width,field_state,field_kind,label\n",
            "txtNOMCHE,053,022,,,0,V,H,\n",
            "txtIMPOCH,049,083,N,\"###,###,###.##\",0,V,H,\n",
            "X35,028,002,,,113,V,X,CUENTA ANEXO REFERENCIA DEBE HABER\n"
        )
    );
    fs::write(&fixture.native, imported).unwrap();

    assert_eq!(
        success(
            Command::new(env!("CARGO_BIN_EXE_contable"))
                .args(["ctcheq04", "listar"])
                .arg(&fixture.native)
                .arg("NOMCHE")
                .output()
                .unwrap()
        ),
        concat!(
            "control,row,column,value_type,display_format,width,field_state,field_kind,label\n",
            "txtNOMCHE,053,022,,,0,V,H,\n"
        )
    );
    assert_eq!(
        success(
            Command::new(env!("CARGO_BIN_EXE_contable"))
                .args(["ctcheq04", "consultar"])
                .arg(&fixture.native)
                .arg("txtIMPOCH")
                .output()
                .unwrap()
        ),
        concat!(
            "control,row,column,value_type,display_format,width,field_state,field_kind,label\n",
            "txtIMPOCH,049,083,N,\"###,###,###.##\",0,V,H,\n"
        )
    );

    let modified = success(
        Command::new(env!("CARGO_BIN_EXE_contable"))
            .args(["ctcheq04", "modificar"])
            .arg(&fixture.native)
            .args(["txtNOMCHE", "row", "054"])
            .output()
            .unwrap(),
    );
    assert!(modified.contains("txtNOMCHE,054,022"));
    fs::write(&fixture.native, modified).unwrap();

    let added = success(
        Command::new(env!("CARGO_BIN_EXE_contable"))
            .args(["ctcheq04", "agregar"])
            .arg(&fixture.native)
            .args([
                "txtOBS",
                "056",
                "022",
                "T",
                "-",
                "12",
                "V",
                "H",
                "Observación, breve",
            ])
            .output()
            .unwrap(),
    );
    assert!(added.contains("txtOBS,056,022,T,,12,V,H,\"Observación, breve\""));
    fs::write(&fixture.native, added).unwrap();

    let removed = success(
        Command::new(env!("CARGO_BIN_EXE_contable"))
            .args(["ctcheq04", "eliminar"])
            .arg(&fixture.native)
            .arg("txtOBS")
            .output()
            .unwrap(),
    );
    assert!(!removed.contains("txtOBS"));
    fs::remove_dir_all(fixture.directory).unwrap();
}

#[test]
fn rejects_duplicate_controls_and_invalid_layout_values() {
    let fixture = fixture();
    fs::write(
        &fixture.legacy,
        concat!(
            "_deleted,FCAMPO,FFILA,FCOLUMNA,FTIPFORM,FFORMATO,FLONCAM,FESTCAM,FTIPCAM,FTEXTO\n",
            "false,txtDUP,001,001,,,,,,\n",
            "false,txtDUP,002,002,,,,,,\n"
        ),
    )
    .unwrap();
    failure(
        Command::new(env!("CARGO_BIN_EXE_contable"))
            .args(["ctcheq04", "importar"])
            .arg(&fixture.legacy)
            .output()
            .unwrap(),
        "duplicate control txtDUP",
    );

    fs::write(
        &fixture.native,
        "control,row,column,value_type,display_format,width,field_state,field_kind,label\ntxt,001,001,,,,,,\n",
    )
    .unwrap();
    failure(
        Command::new(env!("CARGO_BIN_EXE_contable"))
            .args(["ctcheq04", "modificar"])
            .arg(&fixture.native)
            .args(["txt", "row", "1000"])
            .output()
            .unwrap(),
        "row must contain three digits",
    );
    failure(
        Command::new(env!("CARGO_BIN_EXE_contable"))
            .args(["ctcheq04", "eliminar"])
            .arg(&fixture.native)
            .arg("missing")
            .output()
            .unwrap(),
        "unknown cheque format control missing",
    );
    fs::remove_dir_all(fixture.directory).unwrap();
}
