use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
    sync::atomic::{AtomicU64, Ordering},
};

static NEXT_TEMP_DIR: AtomicU64 = AtomicU64::new(0);

fn temp_dir() -> PathBuf {
    loop {
        let path = std::env::temp_dir().join(format!(
            "contable-cierre-generar-{}-{}",
            std::process::id(),
            NEXT_TEMP_DIR.fetch_add(1, Ordering::Relaxed)
        ));
        match fs::create_dir(&path) {
            Ok(()) => return path,
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => panic!("create {}: {error}", path.display()),
        }
    }
}

fn cli(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(args)
        .output()
        .unwrap()
}

#[test]
fn ctmovi99_generates_balanced_closing_templates_and_registers_them() {
    let dir = temp_dir();
    let periods = dir.join("periods.csv");
    let states = dir.join("states.csv");
    let journal = dir.join("journal.csv");
    let accounts = dir.join("accounts.csv");
    let rates = dir.join("rates.csv");
    let rules = dir.join("closing.csv");
    let template = dir.join("closing-voucher.csv");
    let subjournals = dir.join("subjournals.csv");

    fs::write(&periods, "month,status\n2024-11,D\n2024-12,P\n").unwrap();
    fs::write(&subjournals, "code,name\n99,Closing entry\n").unwrap();
    fs::write(
        &states,
        concat!(
            "date,subjournal,voucher,status,finalized_hash\n",
            "2024-12-15,01,000001,P,\n",
        ),
    )
    .unwrap();
    fs::write(
        &journal,
        concat!(
            "date,subjournal,voucher,currency,account,side,amount\n",
            "2024-12-15,01,000001,MN,701,H,100.00\n",
            "2024-12-15,01,000001,MN,702,D,100.00\n",
            "2024-12-15,01,000001,US,701,D,10.00\n",
            "2024-12-15,01,000001,US,702,H,10.00\n",
            "2024-12-15,01,000001,MN,7031,D,50.00\n",
            "2024-12-15,01,000001,MN,7032,H,50.00\n",
        ),
    )
    .unwrap();
    fs::write(
        &accounts,
        concat!(
            "code,name,type\n",
            "701,Revenue,G\n",
            "702,Expense,G\n",
            "801,Transfer,G\n",
            "7031,Other debit,G\n",
            "7032,Other credit,G\n",
        ),
    )
    .unwrap();
    let mut rates_csv = String::from("date,currency,buy,sell\n");
    for month in 1..=12 {
        rates_csv.push_str(&format!("2024-{month:02}-01,US,3.70,3.80\n"));
    }
    fs::write(&rates, rates_csv).unwrap();
    fs::write(
        &rules,
        concat!(
            "sequence,rule,description,voucher,operation,account,target_account\n",
            "001,01,Clear adjustments,001,S,7031,\n",
            "001,02,Clear adjustments,001,S,7032,\n",
            "002,01,Transfer income,002,T,70X,801\n",
            "003,01,Omit accounts,003,X,999X,\n",
            "004,01,Unbalanced clear,004,S,701,\n",
        ),
    )
    .unwrap();

    let finalized = cli(&[
        "comprobantes",
        "finalizar",
        periods.to_str().unwrap(),
        states.to_str().unwrap(),
        journal.to_str().unwrap(),
        accounts.to_str().unwrap(),
        "01",
        "000001",
    ]);
    assert!(
        finalized.status.success(),
        "{}",
        String::from_utf8_lossy(&finalized.stderr)
    );
    fs::write(&states, finalized.stdout).unwrap();

    let initial_preview = cli(&[
        "consolidacion",
        "previo",
        periods.to_str().unwrap(),
        states.to_str().unwrap(),
        journal.to_str().unwrap(),
        accounts.to_str().unwrap(),
        rates.to_str().unwrap(),
        "2024-12",
    ]);
    assert!(
        initial_preview.status.success(),
        "{}",
        String::from_utf8_lossy(&initial_preview.stderr)
    );
    fs::write(&periods, initial_preview.stdout).unwrap();

    let generated = cli(&[
        "ctmovi99",
        "generar",
        periods.to_str().unwrap(),
        states.to_str().unwrap(),
        journal.to_str().unwrap(),
        accounts.to_str().unwrap(),
        rates.to_str().unwrap(),
        rules.to_str().unwrap(),
        "2024-12",
        "001",
    ]);
    assert!(
        generated.status.success(),
        "{}",
        String::from_utf8_lossy(&generated.stderr)
    );
    fs::write(&template, &generated.stdout).unwrap();
    let template_text = String::from_utf8(generated.stdout).unwrap();
    assert!(
        template_text.starts_with("date,subjournal,voucher,account,side,mn_amount,us_amount\n")
    );
    assert!(template_text.contains("2024-12-31,99,001,7031,H,50.00,\n"));
    assert!(template_text.contains("2024-12-31,99,001,7032,D,50.00,\n"));

    let journal_out = dir.join("journal-new.csv");
    let states_out = dir.join("states-new.csv");
    let registered = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["asientos-cierre", "registrar-generado"])
        .arg(&periods)
        .arg(&states)
        .arg(&journal)
        .arg(&template)
        .arg(&accounts)
        .arg(&rates)
        .arg(&rules)
        .arg("2024-12")
        .arg("001")
        .arg(&journal_out)
        .arg(&states_out)
        .arg(&subjournals)
        .output()
        .unwrap();
    assert!(
        registered.status.success(),
        "{}",
        String::from_utf8_lossy(&registered.stderr)
    );

    let finalized_closing = cli(&[
        "comprobantes",
        "finalizar",
        periods.to_str().unwrap(),
        states_out.to_str().unwrap(),
        journal_out.to_str().unwrap(),
        accounts.to_str().unwrap(),
        "99",
        "001",
    ]);
    assert!(
        finalized_closing.status.success(),
        "{}",
        String::from_utf8_lossy(&finalized_closing.stderr)
    );
    let finalized_states = dir.join("states-finalized.csv");
    fs::write(&finalized_states, finalized_closing.stdout).unwrap();

    let stale_snapshot = cli(&[
        "asientos-cierre",
        "generar",
        periods.to_str().unwrap(),
        finalized_states.to_str().unwrap(),
        journal_out.to_str().unwrap(),
        accounts.to_str().unwrap(),
        rates.to_str().unwrap(),
        rules.to_str().unwrap(),
        "2024-12",
        "002",
    ]);
    assert!(!stale_snapshot.status.success());
    assert!(
        String::from_utf8_lossy(&stale_snapshot.stderr)
            .contains("preview consolidation is missing or stale")
    );

    let consolidated = cli(&[
        "consolidacion",
        "previo",
        periods.to_str().unwrap(),
        finalized_states.to_str().unwrap(),
        journal_out.to_str().unwrap(),
        accounts.to_str().unwrap(),
        rates.to_str().unwrap(),
        "2024-12",
    ]);
    assert!(
        consolidated.status.success(),
        "{}",
        String::from_utf8_lossy(&consolidated.stderr)
    );
    let consolidated_periods = dir.join("periods-after-001.csv");
    fs::write(&consolidated_periods, consolidated.stdout).unwrap();

    let transferred = cli(&[
        "asientos-cierre",
        "generar",
        consolidated_periods.to_str().unwrap(),
        finalized_states.to_str().unwrap(),
        journal_out.to_str().unwrap(),
        accounts.to_str().unwrap(),
        rates.to_str().unwrap(),
        rules.to_str().unwrap(),
        "2024-12",
        "002",
    ]);
    assert!(
        transferred.status.success(),
        "{}",
        String::from_utf8_lossy(&transferred.stderr)
    );
    let transferred_text = String::from_utf8(transferred.stdout).unwrap();
    assert!(
        transferred_text.contains("2024-12-31,99,002,801,D,100.00,10.00\n"),
        "{transferred_text}"
    );
    assert!(
        transferred_text.contains("2024-12-31,99,002,801,H,100.00,10.00\n"),
        "{transferred_text}"
    );

    let journal_text = fs::read_to_string(&journal_out).unwrap();
    assert!(journal_text.contains("2024-12-31,99,001,MN,7031,H,50.00"));

    let omitted = cli(&[
        "asientos-cierre",
        "generar",
        consolidated_periods.to_str().unwrap(),
        finalized_states.to_str().unwrap(),
        journal_out.to_str().unwrap(),
        accounts.to_str().unwrap(),
        rates.to_str().unwrap(),
        rules.to_str().unwrap(),
        "2024-12",
        "003",
    ]);
    assert!(
        omitted.status.success(),
        "{}",
        String::from_utf8_lossy(&omitted.stderr)
    );
    assert!(omitted.stdout.is_empty(), "X omission emitted a voucher");

    let unbalanced_rules = dir.join("unbalanced-closing.csv");
    fs::write(
        &unbalanced_rules,
        concat!(
            "sequence,rule,description,voucher,operation,account,target_account\n",
            "001,01,Unbalanced clear,004,S,701,\n",
        ),
    )
    .unwrap();
    let unbalanced = cli(&[
        "asientos-cierre",
        "generar",
        periods.to_str().unwrap(),
        states.to_str().unwrap(),
        journal.to_str().unwrap(),
        accounts.to_str().unwrap(),
        rates.to_str().unwrap(),
        unbalanced_rules.to_str().unwrap(),
        "2024-12",
        "001",
    ]);
    assert!(!unbalanced.status.success());
    assert!(String::from_utf8_lossy(&unbalanced.stderr).contains("does not balance in MN"));

    fs::remove_dir_all(dir).unwrap();
}
