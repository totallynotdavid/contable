use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    sync::atomic::{AtomicUsize, Ordering},
};

static NEXT_FIXTURE_ID: AtomicUsize = AtomicUsize::new(0);

fn temp_dir() -> PathBuf {
    loop {
        let id = NEXT_FIXTURE_ID.fetch_add(1, Ordering::Relaxed);
        let path =
            std::env::temp_dir().join(format!("contable-ctcier02-{}-{id}", std::process::id()));
        match fs::create_dir(&path) {
            Ok(()) => return path,
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => panic!("create CTCIER02 fixture directory: {error}"),
        }
    }
}

fn path_arg(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

#[test]
fn ctcier02_emits_the_selected_closing_sequence_through_the_legacy_route() {
    let dir = temp_dir();
    let closing = dir.join("closing.csv");
    let original = concat!(
        "sequence,rule,description,voucher,operation,account,target_account\n",
        "001,01,Cerrar ventas,001,T,70X,801101\n",
        "001,02,Cerrar ventas,001,T,701102,801101\n",
        "002,01,Omitir venta,002,X,701102,\n",
    );
    fs::write(&closing, original).unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ctcier02", "emitir"])
        .arg(path_arg(&closing))
        .arg("001")
        .output()
        .unwrap();

    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(fs::read_to_string(&closing).unwrap(), original);
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        concat!(
            "sequence,rule,description,voucher,operation,account,target_account\n",
            "001,01,Cerrar ventas,001,T,70X,801101\n",
            "001,02,Cerrar ventas,001,T,701102,801101\n",
        )
    );

    fs::remove_dir_all(dir).unwrap();
}
