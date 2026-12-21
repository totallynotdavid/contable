use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

static NEXT_TEMP_DIR: AtomicU64 = AtomicU64::new(0);

const INPUT: &str = "provider_document_type,provider_document_number,paternal_surname,maternal_surname,names,domiciled,double_tax_treaty,receipt_type,series,number,total_service_amount,issue_date,payment_date,rent_withholding,pension_regime,pension_amount\n\
06,20123456789,Quispe,Huaman,Ana,1,0,R,E001,00000001,1000.50,2025-03-03,2025-03-10,1,2,12.50\n\
06,20123456789,Quispe,Huaman,Ana,1,0,R,E001,00000002,250,2025-03-04,2025-03-15,0,3,\n\
7,AB123,,,Mina,2,1,O,,,50,2025-03-05,2025-03-20,0,3,\n";

fn temp_dir() -> PathBuf {
    let sequence = NEXT_TEMP_DIR.fetch_add(1, Ordering::Relaxed);
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let path = std::env::temp_dir().join(format!(
        "contable-ctcuar01-{}-{nonce}-{sequence}",
        std::process::id()
    ));
    fs::create_dir(&path).unwrap();
    path
}

fn command() -> Command {
    Command::new(env!("CARGO_BIN_EXE_contable"))
}

fn successful(output: Output) -> String {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap()
}

fn save_output(output: Output, path: &Path) {
    fs::write(path, successful(output)).unwrap();
}

#[test]
fn legacy_module_cli_exposes_plame_maintenance_and_generation() {
    let dir = temp_dir();

    let initialized = successful(
        command()
            .args(["ctcuar01", "inicializar"])
            .output()
            .unwrap(),
    );
    assert_eq!(initialized, format!("{}\n", INPUT.lines().next().unwrap()));
    let input = dir.join("records.csv");
    fs::write(&input, INPUT).unwrap();

    let listed = successful(
        command()
            .args(["ctcuar01", "listar"])
            .arg(&input)
            .output()
            .unwrap(),
    );
    assert_eq!(listed, INPUT);

    let consulted = successful(
        command()
            .args(["ctcuar01", "consultar"])
            .arg(&input)
            .args(["06", "20123456789"])
            .output()
            .unwrap(),
    );
    assert!(consulted.contains("00000001"));
    assert!(consulted.contains("00000002"));
    assert!(!consulted.contains("AB123"));

    let new_entry = dir.join("entry.csv");
    fs::write(
        &new_entry,
        format!(
            "{}\n06,20123456789,Quispe,Huaman,Ana,1,0,R,E001,00000003,75,2025-03-08,2025-03-21,0,3,\n",
            INPUT.lines().next().unwrap()
        ),
    )
    .unwrap();
    let added = dir.join("added.csv");
    save_output(
        command()
            .args(["ctcuar01", "agregar"])
            .arg(&input)
            .arg(&new_entry)
            .output()
            .unwrap(),
        &added,
    );
    assert!(fs::read_to_string(&added).unwrap().contains("00000003"));

    let replacement = dir.join("replacement.csv");
    fs::write(
        &replacement,
        format!(
            "{}\n06,20123456789,Quispe,Huaman,Ana,1,0,R,E001,00000001,1001.50,2025-03-03,2025-03-10,1,2,12.50\n",
            INPUT.lines().next().unwrap()
        ),
    )
    .unwrap();
    let modified = dir.join("modified.csv");
    save_output(
        command()
            .args(["ctcuar01", "modificar"])
            .arg(&added)
            .args(["06", "20123456789", "R", "E001", "00000001"])
            .arg(&replacement)
            .output()
            .unwrap(),
        &modified,
    );
    assert!(fs::read_to_string(&modified).unwrap().contains("1001.50"));

    let provider_update = dir.join("provider.csv");
    fs::write(
        &provider_update,
        "paternal_surname,maternal_surname,names,domiciled,double_tax_treaty\nQuispe,Huaman,Ana María,1,0\n",
    )
    .unwrap();
    let provider_modified = dir.join("provider-modified.csv");
    save_output(
        command()
            .args(["ctcuar01", "modificar-proveedor"])
            .arg(&modified)
            .args(["06", "20123456789"])
            .arg(&provider_update)
            .output()
            .unwrap(),
        &provider_modified,
    );
    assert!(
        fs::read_to_string(&provider_modified)
            .unwrap()
            .contains("Ana María")
    );

    let receipt_deleted = dir.join("receipt-deleted.csv");
    save_output(
        command()
            .args(["ctcuar01", "eliminar"])
            .arg(&provider_modified)
            .args(["06", "20123456789", "R", "E001", "00000001"])
            .output()
            .unwrap(),
        &receipt_deleted,
    );
    assert!(
        !fs::read_to_string(&receipt_deleted)
            .unwrap()
            .contains("00000001")
    );

    let provider_deleted = dir.join("provider-deleted.csv");
    save_output(
        command()
            .args(["ctcuar01", "eliminar-proveedor"])
            .arg(&receipt_deleted)
            .args(["06", "20123456789"])
            .output()
            .unwrap(),
        &provider_deleted,
    );
    assert!(
        !fs::read_to_string(&provider_deleted)
            .unwrap()
            .contains("20123456789")
    );

    let original = fs::read_to_string(&input).unwrap();
    let output = successful(
        command()
            .args(["ctcuar01", "generar", "202503", "20123456789"])
            .arg(&input)
            .arg(&dir)
            .output()
            .unwrap(),
    );
    assert!(output.contains("2 providers, 3 receipts"));
    assert_eq!(
        fs::read_to_string(dir.join("060120250320123456789.ps4")).unwrap(),
        "06|20123456789|Quispe|Huaman|Ana|1|0\n7|AB123|||Mina|2|1\n"
    );
    assert_eq!(
        fs::read_to_string(dir.join("060120250320123456789.4ta")).unwrap(),
        "06|20123456789|R|E001|00000001|1000.50|03/03/2025|10/03/2025|1|2|12.50\n06|20123456789|R|E001|00000002|250|04/03/2025|15/03/2025|0|3|\n7|AB123|O|||50|05/03/2025|20/03/2025|0|3|\n"
    );
    assert_eq!(fs::read_to_string(&input).unwrap(), original);

    fs::remove_dir_all(dir).unwrap();
}
