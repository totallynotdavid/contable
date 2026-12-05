use std::{
    fs,
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

#[test]
fn adds_and_finalizes_a_voucher_with_independently_balanced_currencies() {
    let dir = std::env::temp_dir().join(format!(
        "contable-multicurrency-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&dir).unwrap();
    let periods = dir.join("periods.csv");
    let journal = dir.join("journal.csv");
    let voucher = dir.join("voucher.csv");
    let accounts = dir.join("accounts.csv");
    let states = dir.join("states.csv");
    let subjournals = dir.join("subjournals.csv");
    fs::write(&periods, "month,status\n").unwrap();
    fs::write(
        &journal,
        "date,subjournal,voucher,currency,account,side,amount\n",
    )
    .unwrap();
    fs::write(
        &accounts,
        "code,name,type\n101,Cash,A\n201,Payable,P\n301,Sales,G\n",
    )
    .unwrap();
    fs::write(&subjournals, "code,name\n00,Opening entry\n").unwrap();
    fs::write(
        &voucher,
        concat!(
            "date,subjournal,voucher,currency,account,side,amount\n",
            "2024-01-02,00,000001,MN,101,D,100.00\n",
            "2024-01-02,00,000001,MN,201,H,100.00\n",
            "2024-01-02,00,000001,US,101,D,25.00\n",
            "2024-01-02,00,000001,US,301,H,25.00\n",
        ),
    )
    .unwrap();

    let added = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["comprobantes", "agregar"])
        .arg(&periods)
        .arg(&journal)
        .arg(&voucher)
        .arg(&accounts)
        .arg(&subjournals)
        .output()
        .unwrap();
    assert!(
        added.status.success(),
        "{}",
        String::from_utf8_lossy(&added.stderr)
    );
    let journal_new = dir.join("journal-new.csv");
    fs::write(&journal_new, &added.stdout).unwrap();
    fs::write(
        &states,
        "date,subjournal,voucher,status,finalized_hash\n2024-01-02,00,000001,P,\n",
    )
    .unwrap();

    let finalized = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["comprobantes", "finalizar"])
        .arg(&periods)
        .arg(&states)
        .arg(&journal_new)
        .arg(&accounts)
        .args(["00", "000001"])
        .output()
        .unwrap();
    assert!(
        finalized.status.success(),
        "{}",
        String::from_utf8_lossy(&finalized.stderr)
    );
    let mut status_reader = csv::Reader::from_reader(finalized.stdout.as_slice());
    let headers = status_reader.headers().unwrap().clone();
    let status = headers.iter().position(|field| field == "status").unwrap();
    let hash = headers
        .iter()
        .position(|field| field == "finalized_hash")
        .unwrap();
    let row = status_reader.records().next().unwrap().unwrap();
    assert_eq!(&row[status], "F");
    assert_eq!(row[hash].len(), 64);

    let checked = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["journal-check"])
        .arg(&journal_new)
        .arg(&accounts)
        .output()
        .unwrap();
    assert!(
        checked.status.success(),
        "{}",
        String::from_utf8_lossy(&checked.stderr)
    );
    assert_eq!(
        String::from_utf8(checked.stdout).unwrap(),
        concat!(
            "subdiario,comprobante,moneda,debe,haber,diferencia\n",
            "00,000001,MN,100.00,100.00,0.00\n",
            "00,000001,US,25.00,25.00,0.00\n",
        )
    );

    let unbalanced = dir.join("unbalanced.csv");
    fs::write(
        &unbalanced,
        concat!(
            "date,subjournal,voucher,currency,account,side,amount\n",
            "2024-01-02,00,000002,MN,101,D,100.00\n",
            "2024-01-02,00,000002,MN,201,H,100.00\n",
            "2024-01-02,00,000002,US,101,D,25.00\n",
            "2024-01-02,00,000002,US,301,H,24.00\n",
        ),
    )
    .unwrap();
    let rejected = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["comprobantes", "agregar"])
        .arg(&periods)
        .arg(&journal_new)
        .arg(&unbalanced)
        .arg(&accounts)
        .arg(&subjournals)
        .output()
        .unwrap();
    assert!(!rejected.status.success());
    assert!(String::from_utf8_lossy(&rejected.stderr).contains("unbalanced voucher"));
    fs::remove_dir_all(dir).unwrap();
}
