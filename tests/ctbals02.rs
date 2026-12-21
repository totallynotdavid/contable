use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

static NEXT_FIXTURE: AtomicU64 = AtomicU64::new(0);

fn fixture_dir() -> PathBuf {
    let sequence = NEXT_FIXTURE.fetch_add(1, Ordering::Relaxed);
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let directory = std::env::temp_dir().join(format!(
        "contable-ctbals02-{}-{nonce}-{sequence}",
        std::process::id()
    ));
    fs::create_dir(&directory).unwrap();
    directory
}

fn cli(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(args)
        .output()
        .unwrap()
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn assert_success(output: &Output) {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn public_ctbals02_route_lists_searches_edits_and_deletes_workpaper_rows() {
    let directory = fixture_dir();
    let input = directory.join("sunat-review.csv");
    let modified = directory.join("sunat-review-modified.csv");
    let input_data = concat!(
        "sunat_account,sunat_name,indicator,currency,opening_debit,opening_credit,",
        "movement_debit,movement_credit,transfer_debit,transfer_credit,rei_debit,",
        "rei_credit,additions,deductions,adjustment_debit,adjustment_credit\n",
        "101,Caja y bancos,2,MN,100.00,0.00,20.00,0.00,3.00,0.00,0.00,0.00,",
        "0.00,0.00,0.00,0.00\n",
        "101,Caja y bancos,2,US,5.00,0.00,10.00,0.00,0.00,0.00,0.00,0.00,",
        "0.00,0.00,0.00,0.00\n",
        "201,Patrimonio,1,MN,0.00,0.00,0.00,0.00,0.00,0.00,1.00,0.00,",
        "0.00,0.00,0.00,0.00\n"
    );
    fs::write(&input, input_data).unwrap();
    let input_path = input.to_str().unwrap();

    let listed = cli(&["ctbals02", "listar", input_path]);
    assert_success(&listed);
    assert_eq!(stdout(&listed), input_data);

    let consulted = cli(&["ctbals02", "consultar", input_path, "101", "US"]);
    assert_success(&consulted);
    assert_eq!(
        stdout(&consulted),
        concat!(
            "sunat_account,sunat_name,indicator,currency,opening_debit,opening_credit,",
            "movement_debit,movement_credit,transfer_debit,transfer_credit,rei_debit,",
            "rei_credit,additions,deductions,adjustment_debit,adjustment_credit\n",
            "101,Caja y bancos,2,US,5.00,0.00,10.00,0.00,0.00,0.00,0.00,0.00,",
            "0.00,0.00,0.00,0.00\n"
        )
    );

    let searched = cli(&["ctbals02", "buscar", input_path, "CAJA"]);
    assert_success(&searched);
    assert_eq!(stdout(&searched).lines().count(), 3);
    assert!(stdout(&searched).contains("101,Caja y bancos,2,MN"));
    assert!(stdout(&searched).contains("101,Caja y bancos,2,US"));

    let changed = cli(&[
        "ctbals02",
        "modificar",
        input_path,
        "101",
        "MN",
        "transfer_debit",
        "15.00",
    ]);
    assert_success(&changed);
    assert!(stdout(&changed).contains("101,Caja y bancos,2,MN,100.00,0.00,20.00,0.00,15.00"));
    fs::write(&modified, stdout(&changed)).unwrap();

    let deleted = cli(&[
        "ctbals02",
        "eliminar",
        modified.to_str().unwrap(),
        "101",
        "US",
    ]);
    assert_success(&deleted);
    assert_eq!(
        deleted.stdout.iter().filter(|byte| **byte == b'\n').count(),
        3
    );
    assert!(stdout(&deleted).contains("101,Caja y bancos,2,MN"));
    assert!(!stdout(&deleted).contains("101,Caja y bancos,2,US"));
    assert_eq!(fs::read_to_string(&input).unwrap(), input_data);

    fs::remove_dir_all(directory).unwrap();
}
