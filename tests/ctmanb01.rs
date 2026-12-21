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
            std::env::temp_dir().join(format!("contable-ctmanb01-{}-{id}", std::process::id()));
        match fs::create_dir(&path) {
            Ok(()) => return path,
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => panic!("create CTMANB01 fixture directory: {error}"),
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
fn ctmanb01_imports_movement_and_detail_tables_through_the_legacy_route() {
    let dir = temp_dir();
    let cbc = dir.join("CBC01.csv");
    let cbd = dir.join("CBD01.csv");
    let cbc_source = concat!(
        "_deleted,CTIPMOV,CCODMOV,CDESMOV,CTIPDOC,CFECCRE,CFECMOD,CUSER\n",
        "false,E,02,Ingresos por intereses,EN,20250101,20250102,ABCD\n",
        "false,E,01,Pagos de clientes,EN,20250101,20250102,ABCD\n",
        "true,S,99,Movimiento eliminado,CH,20250101,20250102,ABCD\n",
    );
    let cbd_source = concat!(
        "_deleted,DTIPMOV,DCODMOV,DSECUE,DDESCRI,DCUENTA,DDH,DTIPLIN\n",
        "false,E,01,2,Intereses,772101,H,V\n",
        "false,E,01,1,Depósitos,104101,H,S\n",
        "true,S,99,1,Eliminado,631101,D,S\n",
    );
    fs::write(&cbc, cbc_source).unwrap();
    fs::write(&cbd, cbd_source).unwrap();

    let cbc_arg = path_arg(&cbc);
    let cbd_arg = path_arg(&cbd);
    let movements = run(&["ctmanb01", "movimientos", "importar", &cbc_arg]);
    let details = run(&["ctmanb01", "detalles", "importar", &cbd_arg]);
    assert_success(&movements);
    assert_success(&details);
    assert_eq!(fs::read_to_string(&cbc).unwrap(), cbc_source);
    assert_eq!(fs::read_to_string(&cbd).unwrap(), cbd_source);
    assert_eq!(
        String::from_utf8(movements.stdout).unwrap(),
        concat!(
            "movement_type,movement_code,description,document_type,legacy_created_at,legacy_modified_at,legacy_user\n",
            "E,01,Pagos de clientes,EN,20250101,20250102,ABCD\n",
            "E,02,Ingresos por intereses,EN,20250101,20250102,ABCD\n",
        )
    );
    assert_eq!(
        String::from_utf8(details.stdout).unwrap(),
        concat!(
            "movement_type,movement_code,sequence,description,account,side,line_type\n",
            "E,01,1,Depósitos,104101,H,S\n",
            "E,01,2,Intereses,772101,H,V\n",
        )
    );

    fs::remove_dir_all(dir).unwrap();
}
