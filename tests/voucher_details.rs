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

fn temp_dir() -> std::path::PathBuf {
    let path = std::env::temp_dir().join(format!(
        "contable-voucher-details-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&path).unwrap();
    path
}

fn journal() -> &'static str {
    concat!(
        "date,subjournal,voucher,currency,account,side,amount,annex,reference_annex,",
        "document_type,document_number,document_date,due_date,",
        "document_reference_2_type,document_reference_2_number,document_reference_2_date\n",
        "2024-01-02,00,000001,MN,101,D,10.00,A1,R1,XA,INV-1,2024-01-01,2024-02-01,",
        "XA,REF-1,2024-01-02\n",
        "2024-01-02,00,000001,MN,201,H,10.00,,,,,,,,,\n",
    )
}

#[test]
fn imports_document_types_and_validates_voucher_references() {
    let dir = temp_dir();
    let ctg = dir.join("CTG.csv");
    let document_types = dir.join("document-types.csv");
    let table_15_debit = format!("{:<59}D", "Abono bancario");
    let table_15_credit = format!("{:<59}H", "Cheque");
    fs::write(
        &ctg,
        format!(
            "_deleted,TCOD,TCLAVE,TDESCRI\nfalse,06,BA,Transferencia\nfalse,15,XA,{table_15_debit}\nfalse,15,CH,{table_15_credit}\ntrue,15,ZZ,Tipo eliminado\nfalse,07,C,Clientes\n"
        ),
    )
    .unwrap();
    let imported = cli(&["tipos-documento", "importar", ctg.to_str().unwrap()]);
    assert!(
        imported.status.success(),
        "{}",
        String::from_utf8_lossy(&imported.stderr)
    );
    assert_eq!(
        String::from_utf8(imported.stdout.clone()).unwrap(),
        "table,code,name,side\n06,BA,Transferencia,\n15,CH,Cheque,H\n15,XA,Abono bancario,D\n"
    );
    fs::write(&document_types, imported.stdout).unwrap();

    let accounts = dir.join("accounts.csv");
    fs::write(
        &accounts,
        concat!(
            "code,name,type,balance_level,annex_type,reference_annex_type,",
            "requires_document_reference,requires_due_date,",
            "requires_document_reference_2,reference_currency,bank_reconciliation\n",
            "101,Receivable,A,2,C,C,S,S,S,,S\n",
            "201,Offset,P,,,,N,N,N,,N\n",
        ),
    )
    .unwrap();
    let annexes = dir.join("annexes.csv");
    fs::write(
        &annexes,
        concat!(
            "type,code,name,reference,ruc,currency,status\n",
            "C,A1,Client,,20100000001,MN,V\n",
            "C,R1,Reference client,,20100000002,MN,V\n",
        ),
    )
    .unwrap();
    let voucher = dir.join("voucher.csv");
    fs::write(&voucher, journal()).unwrap();
    let journal_path = dir.join("journal.csv");
    fs::write(
        &journal_path,
        "date,subjournal,voucher,currency,account,side,amount,annex,reference_annex,document_type,document_number,document_date,due_date,document_reference_2_type,document_reference_2_number,document_reference_2_date\n",
    )
    .unwrap();

    let check = cli(&[
        "journal-check",
        voucher.to_str().unwrap(),
        accounts.to_str().unwrap(),
        "-",
        annexes.to_str().unwrap(),
        document_types.to_str().unwrap(),
    ]);
    assert!(
        check.status.success(),
        "{}",
        String::from_utf8_lossy(&check.stderr)
    );

    let blank_annex = dir.join("blank-annex.csv");
    fs::write(&blank_annex, journal().replace(",A1,R1,", ",,,")).unwrap();
    let blank_annex_check = cli(&[
        "journal-check",
        blank_annex.to_str().unwrap(),
        accounts.to_str().unwrap(),
        "-",
        "-",
        document_types.to_str().unwrap(),
    ]);
    assert!(
        blank_annex_check.status.success(),
        "{}",
        String::from_utf8_lossy(&blank_annex_check.stderr)
    );

    let missing_catalog = cli(&[
        "journal-check",
        voucher.to_str().unwrap(),
        accounts.to_str().unwrap(),
    ]);
    assert!(!missing_catalog.status.success());
    assert!(
        String::from_utf8_lossy(&missing_catalog.stderr).contains("annex requires an annex CSV")
    );

    let wrong_annex = dir.join("wrong-annex.csv");
    fs::write(&wrong_annex, journal().replace(",A1,R1,", ",UNKNOWN,R1,")).unwrap();
    let rejected_annex = cli(&[
        "journal-check",
        wrong_annex.to_str().unwrap(),
        accounts.to_str().unwrap(),
        "-",
        annexes.to_str().unwrap(),
        document_types.to_str().unwrap(),
    ]);
    assert!(!rejected_annex.status.success());
    assert!(String::from_utf8_lossy(&rejected_annex.stderr).contains("unknown annex C/UNKNOWN"));

    let wrong_document_type = dir.join("wrong-document-type.csv");
    fs::write(
        &wrong_document_type,
        journal().replace(",XA,INV-1,", ",BA,INV-1,"),
    )
    .unwrap();
    let rejected_type = cli(&[
        "journal-check",
        wrong_document_type.to_str().unwrap(),
        accounts.to_str().unwrap(),
        "-",
        annexes.to_str().unwrap(),
        document_types.to_str().unwrap(),
    ]);
    assert!(!rejected_type.status.success());
    assert!(String::from_utf8_lossy(&rejected_type.stderr).contains("unknown document type 15/BA"));

    let missing_due_date = dir.join("missing-due-date.csv");
    fs::write(
        &missing_due_date,
        journal().replace("2024-01-01,2024-02-01,XA", "2024-01-01,,XA"),
    )
    .unwrap();
    let rejected_due_date = cli(&[
        "journal-check",
        missing_due_date.to_str().unwrap(),
        accounts.to_str().unwrap(),
        "-",
        annexes.to_str().unwrap(),
        document_types.to_str().unwrap(),
    ]);
    assert!(!rejected_due_date.status.success());
    assert!(String::from_utf8_lossy(&rejected_due_date.stderr).contains("requires due_date"));

    let periods = dir.join("periods.csv");
    let subjournals = dir.join("subjournals.csv");
    fs::write(&periods, "month,status\n").unwrap();
    fs::write(&subjournals, "code,name\n00,Opening entry\n").unwrap();
    let added = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["comprobantes", "agregar"])
        .arg(&periods)
        .arg(&journal_path)
        .arg(&voucher)
        .arg(&accounts)
        .arg(&subjournals)
        .arg("-")
        .arg(&annexes)
        .arg(&document_types)
        .output()
        .unwrap();
    assert!(
        added.status.success(),
        "{}",
        String::from_utf8_lossy(&added.stderr)
    );
    let journal_with_voucher = dir.join("journal-with-voucher.csv");
    fs::write(&journal_with_voucher, added.stdout).unwrap();

    let states = dir.join("states.csv");
    fs::write(
        &states,
        "subjournal,voucher,status,date,finalized_hash\n00,000001,P,2024-01-02,\n",
    )
    .unwrap();
    let finalized = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["comprobantes", "finalizar"])
        .arg(&periods)
        .arg(&states)
        .arg(&journal_with_voucher)
        .arg(&accounts)
        .args(["00", "000001", "-"])
        .arg(&annexes)
        .arg(&document_types)
        .output()
        .unwrap();
    assert!(
        finalized.status.success(),
        "{}",
        String::from_utf8_lossy(&finalized.stderr)
    );
    assert!(String::from_utf8_lossy(&finalized.stdout).contains(",F,"));
    fs::write(&states, &finalized.stdout).unwrap();

    let rates = dir.join("rates.csv");
    fs::write(&rates, "date,currency,buy,sell\n2024-01-01,US,3.70,3.80\n").unwrap();
    let closed = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["consolidacion", "definitivo"])
        .arg(&periods)
        .arg(&states)
        .arg(&journal_with_voucher)
        .arg(&accounts)
        .arg(&rates)
        .arg("2024-01")
        .arg("-")
        .arg(&annexes)
        .arg(&document_types)
        .output()
        .unwrap();
    assert!(
        closed.status.success(),
        "{}",
        String::from_utf8_lossy(&closed.stderr)
    );
    let closed_periods = dir.join("periods-closed.csv");
    fs::write(&closed_periods, closed.stdout).unwrap();

    let balance = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["balance-comprobacion"])
        .arg(&closed_periods)
        .arg(&states)
        .arg(&journal_with_voucher)
        .arg(&accounts)
        .arg(&rates)
        .args(["2024-01", "--references"])
        .arg(&annexes)
        .arg(&document_types)
        .output()
        .unwrap();
    assert!(
        balance.status.success(),
        "{}",
        String::from_utf8_lossy(&balance.stderr)
    );
    assert!(String::from_utf8_lossy(&balance.stdout).contains("101,Receivable,A,MN,10.00"));
}

#[test]
fn rejects_table_15_document_types_without_a_debit_credit_side() {
    let dir = temp_dir();
    let ctg = dir.join("CTG.csv");
    fs::write(&ctg, "_deleted,TCOD,TCLAVE,TDESCRI\nfalse,15,CH,CHEQUE\n").unwrap();

    let imported = cli(&["tipos-documento", "importar", ctg.to_str().unwrap()]);
    assert!(!imported.status.success());
    assert!(String::from_utf8_lossy(&imported.stderr).contains("debit/credit side"));
    fs::remove_dir_all(dir).unwrap();
}
