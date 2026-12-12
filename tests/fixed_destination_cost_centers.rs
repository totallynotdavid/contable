use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
    time::{SystemTime, UNIX_EPOCH},
};

fn temp_dir() -> PathBuf {
    let path = std::env::temp_dir().join(format!(
        "contable-fixed-destination-centers-{}-{}",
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

#[test]
fn fixed_destination_rows_follow_destination_cost_center_settings() {
    let dir = temp_dir();
    let periods = dir.join("periods.csv");
    let states = dir.join("states.csv");
    let journal = dir.join("journal.csv");
    let voucher = dir.join("voucher.csv");
    let accounts = dir.join("accounts.csv");
    let rates = dir.join("rates.csv");
    let subjournals = dir.join("subjournals.csv");
    let cost_centers = dir.join("cost-centers.csv");

    fs::write(&periods, "month,status\n").unwrap();
    fs::write(&states, "date,subjournal,voucher,status,finalized_hash\n").unwrap();
    fs::write(
        &journal,
        "date,subjournal,voucher,currency,account,side,amount,sequence,cost_center\n",
    )
    .unwrap();
    fs::write(
        &voucher,
        concat!(
            "date,subjournal,voucher,currency,account,side,amount,sequence,cost_center\n",
            "2024-03-15,01,000001,MN,610101,D,10.00,1,CC01\n",
            "2024-03-15,01,000001,MN,201001,H,10.00,2,\n",
        ),
    )
    .unwrap();
    fs::write(
        &accounts,
        concat!(
            "code,name,type,requires_cost_center,registration_mode,",
            "debit_destination,credit_destination,balance_level,reference_currency\n",
            "610101,Source expense,G,true,M,610201,791101,1,MN\n",
            "610201,Destination requiring center,G,true,M,,,1,MN\n",
            "791101,Destination without center,G,false,M,,,1,MN\n",
            "201001,Offset account,P,false,M,,,1,MN\n",
        ),
    )
    .unwrap();
    fs::write(&rates, "date,currency,buy,sell\n2024-03-01,US,3.70,3.80\n").unwrap();
    fs::write(&subjournals, "code,name\n01,General\n").unwrap();
    fs::write(&cost_centers, "code,name\nCC01,Operations\n").unwrap();

    let registered_journal = dir.join("registered-journal.csv");
    let registered_states = dir.join("registered-states.csv");
    let registered = cli(&[
        "comprobantes",
        "registrar",
        periods.to_str().unwrap(),
        states.to_str().unwrap(),
        journal.to_str().unwrap(),
        voucher.to_str().unwrap(),
        accounts.to_str().unwrap(),
        registered_journal.to_str().unwrap(),
        registered_states.to_str().unwrap(),
        subjournals.to_str().unwrap(),
        cost_centers.to_str().unwrap(),
    ]);
    assert!(
        registered.status.success(),
        "{}",
        String::from_utf8_lossy(&registered.stderr)
    );

    let finalized = cli(&[
        "comprobantes",
        "finalizar",
        periods.to_str().unwrap(),
        registered_states.to_str().unwrap(),
        registered_journal.to_str().unwrap(),
        accounts.to_str().unwrap(),
        "01",
        "000001",
        cost_centers.to_str().unwrap(),
    ]);
    assert!(
        finalized.status.success(),
        "{}",
        String::from_utf8_lossy(&finalized.stderr)
    );
    let finalized_states = dir.join("finalized-states.csv");
    fs::write(&finalized_states, finalized.stdout).unwrap();

    let preview = cli(&[
        "consolidacion",
        "previo",
        periods.to_str().unwrap(),
        finalized_states.to_str().unwrap(),
        registered_journal.to_str().unwrap(),
        accounts.to_str().unwrap(),
        rates.to_str().unwrap(),
        "2024-03",
        cost_centers.to_str().unwrap(),
    ]);
    assert!(
        preview.status.success(),
        "{}",
        String::from_utf8_lossy(&preview.stderr)
    );
    fs::write(&periods, preview.stdout).unwrap();

    let output_dir = dir.join("consolidated");
    let consolidated = cli(&[
        "consolidacion",
        "ejecutar",
        "previo",
        periods.to_str().unwrap(),
        finalized_states.to_str().unwrap(),
        registered_journal.to_str().unwrap(),
        accounts.to_str().unwrap(),
        rates.to_str().unwrap(),
        "2024-03",
        output_dir.to_str().unwrap(),
        cost_centers.to_str().unwrap(),
    ]);
    assert!(
        consolidated.status.success(),
        "{}",
        String::from_utf8_lossy(&consolidated.stderr)
    );

    let mut reader = csv::Reader::from_path(output_dir.join("journal.csv")).unwrap();
    let headers = reader.headers().unwrap().clone();
    let field = |name: &str| headers.iter().position(|header| header == name).unwrap();
    let rows = reader.records().map(Result::unwrap).collect::<Vec<_>>();
    assert!(rows.iter().any(|row| {
        row.get(field("automatic_origin")) == Some("fixed_destination")
            && row.get(field("account")) == Some("610201")
            && row.get(field("side")) == Some("D")
            && row.get(field("amount")) == Some("10.00")
            && row.get(field("cost_center")) == Some("CC01")
    }));
    assert!(rows.iter().any(|row| {
        row.get(field("automatic_origin")) == Some("fixed_destination")
            && row.get(field("account")) == Some("791101")
            && row.get(field("side")) == Some("H")
            && row.get(field("amount")) == Some("10.00")
            && row.get(field("cost_center")) == Some("")
    }));

    fs::remove_dir_all(dir).unwrap();
}
