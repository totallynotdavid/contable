use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

static NEXT_DIR: AtomicU64 = AtomicU64::new(0);

const HEADER: &str = "bank,date,subjournal,voucher,sequence,account,currency,side,document_type,document_number,document_date,description,amount,status\n";

fn workdir() -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "contable-ctconp08-{}-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos(),
        NEXT_DIR.fetch_add(1, Ordering::Relaxed)
    ));
    fs::create_dir(&dir).unwrap();
    dir
}

fn route(verb: &str, entries: &Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_contable"));
    command.args(["ctconp08", verb]).arg(entries);
    command
}

fn succeed(output: &Output, verb: &str) {
    assert!(
        output.status.success(),
        "ctconp08 {verb}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn sql_module_alias_runs_initial_entry_maintenance_and_print_routes() {
    let directory = workdir();
    let entries = directory.join("initial-entries.csv");
    let banks = directory.join("bank-accounts.csv");
    let types = directory.join("document-types.csv");
    fs::write(&entries, HEADER).unwrap();
    fs::write(
        &banks,
        concat!(
            "code,description,bank_name,account_number,currency,financial_entity,report_account_type,report_order,ledger_account\n",
            "011,Cuenta soles,Banco Uno,000123,MN,002,1,,10401\n",
        ),
    )
    .unwrap();
    fs::write(
        &types,
        "table,code,name,side\n15,CH,Cheque,H\n15,EN,Depósito,D\n",
    )
    .unwrap();

    let before_add = fs::read(&entries).unwrap();
    let added = route("agregar", &entries)
        .arg(&banks)
        .arg(&types)
        .args([
            "011",
            "2024-12-31",
            "120001",
            "0001",
            "CH",
            "001234",
            "2024-12-20",
            "Cheque, proveedor",
            "1500.5",
        ])
        .output()
        .unwrap();
    succeed(&added, "agregar");
    assert_eq!(fs::read(&entries).unwrap(), before_add);
    let cheque = concat!(
        "011,2024-12-31,90,120001,0001,10401,MN,H,CH,001234,2024-12-20,\"Cheque, proveedor\",1500.50,P\n",
    );
    assert_eq!(
        String::from_utf8(added.stdout.clone()).unwrap(),
        format!("{HEADER}{cheque}")
    );
    fs::write(&entries, &added.stdout).unwrap();

    let before_list = fs::read(&entries).unwrap();
    let listed = route("listar", &entries).arg("Cheque").output().unwrap();
    succeed(&listed, "listar");
    assert_eq!(fs::read(&entries).unwrap(), before_list);
    assert_eq!(
        String::from_utf8(listed.stdout).unwrap(),
        format!("{HEADER}{cheque}")
    );

    let before_modify = fs::read(&entries).unwrap();
    let modified = route("modificar", &entries)
        .arg(&banks)
        .arg(&types)
        .args([
            "011",
            "2024-12-31",
            "120001",
            "0001",
            "EN",
            "DEP-1",
            "2024-12-29",
            "Depósito en tránsito",
            "80",
        ])
        .output()
        .unwrap();
    succeed(&modified, "modificar");
    assert_eq!(fs::read(&entries).unwrap(), before_modify);
    let deposit = "011,2024-12-31,90,120001,0001,10401,MN,D,EN,DEP-1,2024-12-29,Depósito en tránsito,80.00,P\n";
    assert_eq!(
        String::from_utf8(modified.stdout.clone()).unwrap(),
        format!("{HEADER}{deposit}")
    );
    fs::write(&entries, &modified.stdout).unwrap();

    let before_print = fs::read(&entries).unwrap();
    let printed = route("imprimir", &entries).output().unwrap();
    succeed(&printed, "imprimir");
    assert_eq!(fs::read(&entries).unwrap(), before_print);
    assert_eq!(
        String::from_utf8(printed.stdout).unwrap(),
        format!("{HEADER}{deposit}")
    );

    let before_delete = fs::read(&entries).unwrap();
    let deleted = route("eliminar", &entries)
        .args(["011", "120001", "0001"])
        .output()
        .unwrap();
    succeed(&deleted, "eliminar");
    assert_eq!(fs::read(&entries).unwrap(), before_delete);
    assert_eq!(String::from_utf8(deleted.stdout).unwrap(), HEADER);

    fs::remove_dir_all(directory).unwrap();
}
