use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
    time::{SystemTime, UNIX_EPOCH},
};

fn temp_dir() -> PathBuf {
    let path = std::env::temp_dir().join(format!(
        "contable-fasb52-fixed-destinations-{}-{}",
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
fn ctfasb04_generates_and_registers_fasb52_fixed_destinations() {
    let dir = temp_dir();
    let periods = dir.join("periods.csv");
    let states = dir.join("states.csv");
    let journal = dir.join("journal.csv");
    let accounts = dir.join("accounts.csv");
    let rates = dir.join("rates.csv");
    let parameters = dir.join("parameters.csv");
    let subjournals = dir.join("subjournals.csv");

    fs::write(&periods, "month,status\n").unwrap();
    fs::write(
        &states,
        "date,subjournal,voucher,status,finalized_hash\n2024-03-15,00,000001,P,\n",
    )
    .unwrap();
    fs::write(
        &journal,
        concat!(
            "date,subjournal,voucher,currency,account,side,amount,memo,sequence\n",
            "2024-03-15,00,000001,MN,120101,D,100.00,Source,1\n",
            "2024-03-15,00,000001,MN,201001,H,100.00,Offset,2\n",
            "2024-03-15,00,000001,US,120101,D,20.00,Source,3\n",
            "2024-03-15,00,000001,US,201001,H,20.00,Offset,4\n",
        ),
    )
    .unwrap();
    fs::write(
        &accounts,
        concat!(
            "code,name,type,balance_level,reference_currency,debit_destination,credit_destination\n",
            "120101,Monetary account,A,1,MN,120201,120202\n",
            "120201,Source debit destination,A,1,MN,,\n",
            "120202,Source credit destination,A,1,MN,,\n",
            "201001,Offset account,P,1,MN,,\n",
            "676101,Exchange loss,G,1,MN,,\n",
            "776101,Exchange gain,G,1,MN,776201,776202\n",
            "776201,Gain debit destination,G,1,MN,,\n",
            "776202,Gain credit destination,G,1,MN,,\n",
        ),
    )
    .unwrap();
    fs::write(
        &rates,
        "date,currency,buy,sell\n2024-03-01,US,3.70,3.80\n2024-03-31,UZ,4.00,3.80\n",
    )
    .unwrap();
    fs::write(
        &parameters,
        concat!(
            "key,value,rate_type,description\n",
            "CTA01,120101,M,Monetary account\n",
            "SUB,56,,FASB52 adjustments\n",
            "XGA,776101,M,Exchange gain\n",
            "XGP,676101,V,Exchange loss\n",
            "XMON,UZ,,\n",
        ),
    )
    .unwrap();
    fs::write(
        &subjournals,
        "code,name\n00,General\n56,FASB52 adjustments\n",
    )
    .unwrap();

    let finalized = cli(&[
        "comprobantes",
        "finalizar",
        periods.to_str().unwrap(),
        states.to_str().unwrap(),
        journal.to_str().unwrap(),
        accounts.to_str().unwrap(),
        "00",
        "000001",
    ]);
    assert!(
        finalized.status.success(),
        "{}",
        String::from_utf8_lossy(&finalized.stderr)
    );
    fs::write(&states, finalized.stdout).unwrap();

    let preview = cli(&[
        "consolidacion",
        "previo",
        periods.to_str().unwrap(),
        states.to_str().unwrap(),
        journal.to_str().unwrap(),
        accounts.to_str().unwrap(),
        rates.to_str().unwrap(),
        "2024-03",
    ]);
    assert!(
        preview.status.success(),
        "{}",
        String::from_utf8_lossy(&preview.stderr)
    );
    fs::write(&periods, preview.stdout).unwrap();

    let output_dir = dir.join("fasb52-vouchers");
    let generated = cli(&[
        "asientos-fasb52",
        "generar-asiento",
        periods.to_str().unwrap(),
        states.to_str().unwrap(),
        journal.to_str().unwrap(),
        accounts.to_str().unwrap(),
        rates.to_str().unwrap(),
        parameters.to_str().unwrap(),
        subjournals.to_str().unwrap(),
        "2024-03",
        output_dir.to_str().unwrap(),
    ]);
    assert!(
        generated.status.success(),
        "{}",
        String::from_utf8_lossy(&generated.stderr)
    );
    assert!(String::from_utf8_lossy(&generated.stdout).contains("US,030001"));

    let sql_output_dir = dir.join("ctfasb04-vouchers");
    let sql_generated = cli(&[
        "ctfasb04",
        "generar-asiento",
        periods.to_str().unwrap(),
        states.to_str().unwrap(),
        journal.to_str().unwrap(),
        accounts.to_str().unwrap(),
        rates.to_str().unwrap(),
        parameters.to_str().unwrap(),
        subjournals.to_str().unwrap(),
        "2024-03",
        sql_output_dir.to_str().unwrap(),
    ]);
    assert!(
        sql_generated.status.success(),
        "{}",
        String::from_utf8_lossy(&sql_generated.stderr)
    );
    assert!(String::from_utf8_lossy(&sql_generated.stdout).contains("US,030001"));
    assert_eq!(
        fs::read(output_dir.join("fasb52-2024-03-US.csv")).unwrap(),
        fs::read(sql_output_dir.join("fasb52-2024-03-US.csv")).unwrap()
    );

    let combined_journal = dir.join("ctfasb04-journal.csv");
    let combined_states = dir.join("ctfasb04-states.csv");
    let source_journal = fs::read(&journal).unwrap();
    let source_states = fs::read(&states).unwrap();
    let combined = cli(&[
        "ctfasb04",
        "generar-registrar",
        periods.to_str().unwrap(),
        states.to_str().unwrap(),
        journal.to_str().unwrap(),
        accounts.to_str().unwrap(),
        rates.to_str().unwrap(),
        parameters.to_str().unwrap(),
        subjournals.to_str().unwrap(),
        "2024-03",
        combined_journal.to_str().unwrap(),
        combined_states.to_str().unwrap(),
    ]);
    assert!(
        combined.status.success(),
        "{}",
        String::from_utf8_lossy(&combined.stderr)
    );
    assert_eq!(fs::read(&journal).unwrap(), source_journal);
    assert_eq!(fs::read(&states).unwrap(), source_states);
    let mut combined_rows = csv::Reader::from_path(&combined_journal).unwrap();
    let combined_headers = combined_rows.headers().unwrap().clone();
    let subjournal = combined_headers
        .iter()
        .position(|header| header == "subjournal")
        .unwrap();
    let voucher = combined_headers
        .iter()
        .position(|header| header == "voucher")
        .unwrap();
    let currency = combined_headers
        .iter()
        .position(|header| header == "currency")
        .unwrap();
    let combined_rows = combined_rows
        .records()
        .map(Result::unwrap)
        .collect::<Vec<_>>();
    assert!(combined_rows.iter().any(|row| {
        &row[subjournal] == "56" && &row[voucher] == "030001" && &row[currency] == "US"
    }));

    let registered_journal = dir.join("registered-journal.csv");
    let registered_states = dir.join("registered-states.csv");
    let template = output_dir.join("fasb52-2024-03-US.csv");
    let registered = cli(&[
        "comprobantes",
        "registrar",
        periods.to_str().unwrap(),
        states.to_str().unwrap(),
        journal.to_str().unwrap(),
        template.to_str().unwrap(),
        accounts.to_str().unwrap(),
        registered_journal.to_str().unwrap(),
        registered_states.to_str().unwrap(),
        subjournals.to_str().unwrap(),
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
        "56",
        "030001",
    ]);
    assert!(
        finalized.status.success(),
        "{}",
        String::from_utf8_lossy(&finalized.stderr)
    );
    let finalized_states = dir.join("finalized-states.csv");
    fs::write(&finalized_states, finalized.stdout).unwrap();

    let consolidated_dir = dir.join("consolidated");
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
        consolidated_dir.to_str().unwrap(),
    ]);
    assert!(
        consolidated.status.success(),
        "{}",
        String::from_utf8_lossy(&consolidated.stderr)
    );

    let mut reader = csv::Reader::from_path(consolidated_dir.join("journal.csv")).unwrap();
    let headers = reader.headers().unwrap().clone();
    let field = |name: &str| headers.iter().position(|header| header == name).unwrap();
    let rows = reader.records().map(Result::unwrap).collect::<Vec<_>>();
    let fixed_rows = rows
        .iter()
        .filter(|row| {
            row.get(field("subjournal")) == Some("56")
                && row.get(field("voucher")) == Some("030001")
                && row.get(field("automatic_origin")) == Some("fixed_destination")
        })
        .collect::<Vec<_>>();
    assert_eq!(fixed_rows.len(), 4);
    for (account, side) in [
        ("120201", "D"),
        ("120202", "H"),
        ("776201", "H"),
        ("776202", "D"),
    ] {
        assert!(fixed_rows.iter().any(|row| {
            row.get(field("account")) == Some(account)
                && row.get(field("side")) == Some(side)
                && row.get(field("currency")) == Some("US")
                && row.get(field("amount")) == Some("5.00")
        }));
    }

    fs::remove_dir_all(dir).unwrap();
}
