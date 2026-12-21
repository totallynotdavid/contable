use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    sync::atomic::{AtomicUsize, Ordering},
};

static NEXT_FIXTURE_ID: AtomicUsize = AtomicUsize::new(0);

fn temp_dir() -> PathBuf {
    loop {
        let id = NEXT_FIXTURE_ID.fetch_add(1, Ordering::Relaxed);
        let path =
            std::env::temp_dir().join(format!("contable-ctcier01-{}-{id}", std::process::id()));
        match fs::create_dir(&path) {
            Ok(()) => return path,
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => panic!("create CTCIER01 fixture directory: {error}"),
        }
    }
}

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(args)
        .output()
        .unwrap()
}

fn path_arg(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

fn assert_success(output: &Output) {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn ctcier01_maintains_closing_rules_through_the_legacy_route() {
    let dir = temp_dir();
    let closing = dir.join("closing.csv");
    let accounts = dir.join("accounts.csv");
    let original = "sequence,rule,description,voucher,operation,account,target_account\n";
    fs::write(&closing, original).unwrap();
    fs::write(
        &accounts,
        "code,name,type\n701101,Venta principal,V\n801101,Resultado,P\n",
    )
    .unwrap();

    let closing_arg = path_arg(&closing);
    let accounts_arg = path_arg(&accounts);
    let added = run(&[
        "ctcier01",
        "agregar",
        &closing_arg,
        &accounts_arg,
        "001",
        "01",
        "Cerrar ventas",
        "001",
        "T",
        "70X",
        "801101",
    ]);
    assert_success(&added);
    assert_eq!(fs::read_to_string(&closing).unwrap(), original);
    let added_csv = String::from_utf8(added.stdout).unwrap();
    assert_eq!(
        added_csv,
        concat!(
            "sequence,rule,description,voucher,operation,account,target_account\n",
            "001,01,Cerrar ventas,001,T,70X,801101\n",
        )
    );
    fs::write(&closing, &added_csv).unwrap();

    let list = run(&["ctcier01", "listar", &closing_arg]);
    assert_success(&list);
    assert_eq!(
        String::from_utf8(list.stdout.clone()).unwrap(),
        concat!(
            "sequence,rule,description,voucher,operation,account,target_account,row\n",
            "001,01,Cerrar ventas,001,T,70X,801101,1\n",
        )
    );

    let search = run(&["ctcier01", "buscar", &closing_arg, "801101"]);
    assert_success(&search);
    assert_eq!(search.stdout, list.stdout);

    let detail = run(&["ctcier01", "consultar", &closing_arg, "001"]);
    assert_success(&detail);
    assert_eq!(
        String::from_utf8(detail.stdout).unwrap(),
        concat!(
            "sequence,rule,description,voucher,operation,account,target_account\n",
            "001,01,Cerrar ventas,001,T,70X,801101\n",
        )
    );

    let before_modify = fs::read(&closing).unwrap();
    let modified = run(&[
        "ctcier01",
        "modificar",
        &closing_arg,
        &accounts_arg,
        "1",
        "001",
        "01",
        "Cierre de ventas",
        "001",
        "T",
        "70X",
        "801101",
    ]);
    assert_success(&modified);
    assert_eq!(fs::read(&closing).unwrap(), before_modify);
    assert_eq!(
        String::from_utf8(modified.stdout.clone()).unwrap(),
        concat!(
            "sequence,rule,description,voucher,operation,account,target_account\n",
            "001,01,Cierre de ventas,001,T,70X,801101\n",
        )
    );
    fs::write(&closing, &modified.stdout).unwrap();

    let before_delete = fs::read(&closing).unwrap();
    let deleted = run(&["ctcier01", "eliminar", &closing_arg, "1"]);
    assert_success(&deleted);
    assert_eq!(fs::read(&closing).unwrap(), before_delete);
    assert_eq!(String::from_utf8(deleted.stdout).unwrap(), original);

    fs::remove_dir_all(dir).unwrap();
}
