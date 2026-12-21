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
            std::env::temp_dir().join(format!("contable-ctanex01-{}-{id}", std::process::id()));
        match fs::create_dir(&path) {
            Ok(()) => return path,
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => panic!("create CTANEX01 fixture directory: {error}"),
        }
    }
}

fn cli(operation: &str, annexes: &Path, types: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .arg("ctanex01")
        .arg(operation)
        .arg(annexes)
        .arg(types)
        .args(args)
        .output()
        .unwrap()
}

fn assert_success(output: &Output) {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn ctanex01_maintains_annexes_through_the_legacy_cli_route() {
    let dir = temp_dir();
    let annexes = dir.join("annexes.csv");
    let types = dir.join("annex-types.csv");
    let empty_annexes = "type,code,name,reference,ruc,currency,status\n";
    let types_data = "code,name\nC,CLIENTES\nP,PROVEEDORES\n";
    fs::write(&annexes, empty_annexes).unwrap();
    fs::write(&types, types_data).unwrap();

    let added_client = cli(
        "agregar",
        &annexes,
        &types,
        &["C", "20100000001", "Cliente", "-", "20100000001", "MN", "V"],
    );
    assert_success(&added_client);
    assert_eq!(fs::read_to_string(&annexes).unwrap(), empty_annexes);
    assert_eq!(fs::read_to_string(&types).unwrap(), types_data);
    let client_csv = String::from_utf8(added_client.stdout).unwrap();
    assert_eq!(
        client_csv,
        "type,code,name,reference,ruc,currency,status\nC,20100000001,Cliente,,20100000001,MN,V\n"
    );
    fs::write(&annexes, client_csv).unwrap();

    let annexes_before_supplier = fs::read(&annexes).unwrap();
    let added_supplier = cli(
        "agregar",
        &annexes,
        &types,
        &["P", "P001", "Proveedor", "-", "20100000002", "US", "V"],
    );
    assert_success(&added_supplier);
    assert_eq!(fs::read(&annexes).unwrap(), annexes_before_supplier);
    assert_eq!(fs::read_to_string(&types).unwrap(), types_data);
    let both_annexes = String::from_utf8(added_supplier.stdout).unwrap();
    assert_eq!(
        both_annexes,
        concat!(
            "type,code,name,reference,ruc,currency,status\n",
            "C,20100000001,Cliente,,20100000001,MN,V\n",
            "P,P001,Proveedor,,20100000002,US,V\n",
        )
    );
    fs::write(&annexes, &both_annexes).unwrap();

    let annexes_before_list = fs::read(&annexes).unwrap();
    let listed = cli("listar", &annexes, &types, &[]);
    assert_success(&listed);
    assert_eq!(fs::read(&annexes).unwrap(), annexes_before_list);
    assert_eq!(
        String::from_utf8(listed.stdout).unwrap(),
        concat!(
            "type,code,name,reference,ruc,currency,status,row\n",
            "C,20100000001,Cliente,,20100000001,MN,V,1\n",
            "P,P001,Proveedor,,20100000002,US,V,2\n",
        )
    );

    let modified = cli(
        "modificar",
        &annexes,
        &types,
        &[
            "1",
            "C",
            "20100000001",
            "Cliente actualizado",
            "Av. Lima",
            "20100000001",
            "MN",
            "A",
        ],
    );
    assert_success(&modified);
    assert_eq!(fs::read(&annexes).unwrap(), annexes_before_list);
    let modified_csv = String::from_utf8(modified.stdout).unwrap();
    assert_eq!(
        modified_csv,
        concat!(
            "type,code,name,reference,ruc,currency,status\n",
            "C,20100000001,Cliente actualizado,Av. Lima,20100000001,MN,A\n",
            "P,P001,Proveedor,,20100000002,US,V\n",
        )
    );
    fs::write(&annexes, modified_csv).unwrap();

    let annexes_before_delete = fs::read(&annexes).unwrap();
    let deleted = cli("eliminar", &annexes, &types, &["2"]);
    assert_success(&deleted);
    assert_eq!(fs::read(&annexes).unwrap(), annexes_before_delete);
    assert_eq!(
        String::from_utf8(deleted.stdout).unwrap(),
        "type,code,name,reference,ruc,currency,status\nC,20100000001,Cliente actualizado,Av. Lima,20100000001,MN,A\n"
    );
    assert_eq!(fs::read_to_string(&types).unwrap(), types_data);
    fs::remove_dir_all(dir).unwrap();
}
