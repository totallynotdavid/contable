use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
    time::{SystemTime, UNIX_EPOCH},
};

fn temp_dir() -> PathBuf {
    let path = std::env::temp_dir().join(format!(
        "contable-cierre-manual-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&path).unwrap();
    path
}

fn cli(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(args)
        .output()
        .unwrap()
}

fn path(path: &std::path::Path) -> &str {
    path.to_str().unwrap()
}

#[test]
fn manual_closing_sequences_require_the_post_012_preview_and_order() {
    let dir = temp_dir();
    let periods = dir.join("periods.csv");
    let states = dir.join("states.csv");
    let journal = dir.join("journal.csv");
    let accounts = dir.join("accounts.csv");
    let changed_accounts = dir.join("accounts-changed.csv");
    let rates = dir.join("rates.csv");
    let rules = dir.join("closing.csv");
    let subjournals = dir.join("subjournals.csv");

    fs::write(&periods, "month,status\n2024-11,D\n").unwrap();
    fs::write(&states, "date,subjournal,voucher,status,finalized_hash\n").unwrap();
    fs::write(
        &journal,
        "date,subjournal,voucher,currency,account,side,amount\n",
    )
    .unwrap();
    fs::write(&accounts, "code,name,type\n1000,Cash,A\n2000,Payables,P\n").unwrap();
    fs::write(
        &changed_accounts,
        "code,name,type\n1000,Cash,A\n2000,Payables,P\n3000,Unused,G\n",
    )
    .unwrap();
    fs::write(&rates, "date,currency,buy,sell\n2024-12-01,US,3.70,3.80\n").unwrap();
    fs::write(
        &rules,
        concat!(
            "sequence,rule,description,voucher,operation,account,target_account\n",
            "012,00,Finalizar automático,012,,,\n",
            "013,00,Provisión renta,013,,,\n",
            "014,00,Distribución renta,014,,,\n",
        ),
    )
    .unwrap();
    fs::write(&subjournals, "code,name\n99,Cierre\n").unwrap();

    let voucher_012 = dir.join("voucher-012.csv");
    fs::write(
        &voucher_012,
        concat!(
            "date,subjournal,voucher,currency,account,side,amount\n",
            "2024-12-31,99,012,MN,1000,D,100.00\n",
            "2024-12-31,99,012,MN,2000,H,100.00\n",
            "2024-12-31,99,012,US,1000,D,10.00\n",
            "2024-12-31,99,012,US,2000,H,10.00\n",
        ),
    )
    .unwrap();
    let journal_012 = dir.join("journal-012.csv");
    let states_012 = dir.join("states-012.csv");
    let registered = cli(&[
        "comprobantes",
        "registrar",
        path(&periods),
        path(&states),
        path(&journal),
        path(&voucher_012),
        path(&accounts),
        path(&journal_012),
        path(&states_012),
        path(&subjournals),
    ]);
    assert!(
        registered.status.success(),
        "{}",
        String::from_utf8_lossy(&registered.stderr)
    );

    let finalized = cli(&[
        "comprobantes",
        "finalizar",
        path(&periods),
        path(&states_012),
        path(&journal_012),
        path(&accounts),
        "99",
        "012",
    ]);
    assert!(
        finalized.status.success(),
        "{}",
        String::from_utf8_lossy(&finalized.stderr)
    );
    let states_final = dir.join("states-final.csv");
    fs::write(&states_final, finalized.stdout).unwrap();

    let preview = cli(&[
        "consolidacion",
        "previo",
        path(&periods),
        path(&states_final),
        path(&journal_012),
        path(&accounts),
        path(&rates),
        "2024-12",
    ]);
    assert!(
        preview.status.success(),
        "{}",
        String::from_utf8_lossy(&preview.stderr)
    );
    fs::write(&periods, preview.stdout).unwrap();

    let voucher_013 = dir.join("voucher-013.csv");
    fs::write(
        &voucher_013,
        concat!(
            "date,subjournal,voucher,currency,account,side,amount\n",
            "2024-12-31,99,013,MN,1000,D,5.00\n",
            "2024-12-31,99,013,MN,2000,H,5.00\n",
        ),
    )
    .unwrap();
    let stale_attempt = cli(&[
        "asientos-cierre",
        "registrar-manual",
        path(&periods),
        path(&states_final),
        path(&journal_012),
        path(&voucher_013),
        path(&changed_accounts),
        path(&rates),
        path(&rules),
        "013",
        path(&dir.join("journal-stale.csv")),
        path(&dir.join("states-stale.csv")),
        path(&subjournals),
    ]);
    assert!(!stale_attempt.status.success());
    assert!(
        String::from_utf8_lossy(&stale_attempt.stderr)
            .contains("preview consolidation is missing or stale")
    );

    let journal_013 = dir.join("journal-013.csv");
    let states_013 = dir.join("states-013.csv");
    let registered_013 = cli(&[
        "asientos-cierre",
        "registrar-manual",
        path(&periods),
        path(&states_final),
        path(&journal_012),
        path(&voucher_013),
        path(&accounts),
        path(&rates),
        path(&rules),
        "013",
        path(&journal_013),
        path(&states_013),
        path(&subjournals),
    ]);
    assert!(
        registered_013.status.success(),
        "{}",
        String::from_utf8_lossy(&registered_013.stderr)
    );

    let voucher_014 = dir.join("voucher-014.csv");
    fs::write(
        &voucher_014,
        concat!(
            "date,subjournal,voucher,currency,account,side,amount\n",
            "2024-12-31,99,014,MN,1000,D,3.00\n",
            "2024-12-31,99,014,MN,2000,H,3.00\n",
        ),
    )
    .unwrap();
    let registered_014 = cli(&[
        "asientos-cierre",
        "registrar-manual",
        path(&periods),
        path(&states_013),
        path(&journal_013),
        path(&voucher_014),
        path(&accounts),
        path(&rates),
        path(&rules),
        "014",
        path(&dir.join("journal-014.csv")),
        path(&dir.join("states-014.csv")),
        path(&subjournals),
    ]);
    assert!(
        registered_014.status.success(),
        "{}",
        String::from_utf8_lossy(&registered_014.stderr)
    );
}
