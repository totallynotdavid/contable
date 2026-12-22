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
            "contable-ctregu04-fixed-destinations-{}-{}",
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
fn regularization_voucher_keeps_fixed_destinations_for_monthly_consolidation() {
    let dir = temp_dir();
    let candidates = dir.join("candidates.csv");
    let journal = dir.join("journal.csv");
    let accounts = dir.join("accounts.csv");
    let parameters = dir.join("table-55.csv");
    let periods = dir.join("periods.csv");
    let states = dir.join("states.csv");
    let subjournals = dir.join("subjournals.csv");
    let rates = dir.join("rates.csv");

    fs::write(
        &candidates,
        concat!(
            "subjournal,account,account_name,balance_level,annex_type,annex,reference_annex,",
            "document_type,document_number,document_date,due_date,document_reference_2_type,",
            "document_reference_2_number,document_reference_2_date,original_currency,",
            "original_balance,other_currency,other_balance\n",
            "55,120101,Receivable,1,,,,,,,,,,,MN,0.00,US,10.00\n",
        ),
    )
    .unwrap();
    fs::write(
        &journal,
        "date,subjournal,voucher,currency,account,side,amount,memo,sequence\n",
    )
    .unwrap();
    fs::write(
        &accounts,
        concat!(
            "code,name,type,balance_level,reference_currency,debit_destination,credit_destination\n",
            "120101,Receivable,A,1,MN,120201,120202\n",
            "120201,Debit destination,A,1,MN,,\n",
            "120202,Credit destination,A,1,MN,,\n",
            "676101,Exchange loss,G,1,MN,676201,676202\n",
            "676201,Loss debit destination,G,1,MN,,\n",
            "676202,Loss credit destination,G,1,MN,,\n",
            "776101,Exchange gain,G,1,MN,,\n",
        ),
    )
    .unwrap();
    fs::write(
        &parameters,
        concat!(
            "key,value,description\n",
            "CTA01,120101,Receivable\n",
            "SUB,55,Exchange difference\n",
            "XGA,776101,Exchange gain\n",
            "XGP,676101,Exchange loss\n",
        ),
    )
    .unwrap();
    fs::write(&periods, "month,status\n").unwrap();
    fs::write(&states, "date,subjournal,voucher,status,finalized_hash\n").unwrap();
    fs::write(&subjournals, "code,name\n55,Exchange difference\n").unwrap();
    fs::write(&rates, "date,currency,buy,sell\n2024-03-01,US,3.70,3.80\n").unwrap();

    let inputs_before =
        [&candidates, &journal, &accounts, &parameters].map(|path| fs::read(path).unwrap());
    let single = cli(&[
        "ctregu04",
        "generar-asiento",
        candidates.to_str().unwrap(),
        journal.to_str().unwrap(),
        accounts.to_str().unwrap(),
        parameters.to_str().unwrap(),
        "2024-03-31",
        "US",
    ]);
    assert!(
        single.status.success(),
        "{}",
        String::from_utf8_lossy(&single.stderr)
    );
    let mut single_reader = csv::Reader::from_reader(single.stdout.as_slice());
    let headers = single_reader.headers().unwrap().clone();
    let rows = single_reader
        .records()
        .map(Result::unwrap)
        .collect::<Vec<_>>();
    let field = |name: &str| headers.iter().position(|header| header == name).unwrap();
    assert_eq!(rows.len(), 2);
    assert!(rows.iter().any(|row| {
        row.get(field("date")) == Some("2024-03-31")
            && row.get(field("subjournal")) == Some("55")
            && row.get(field("voucher")) == Some("030001")
            && row.get(field("account")) == Some("120101")
            && row.get(field("side")) == Some("H")
            && row.get(field("us_amount")) == Some("10.00")
    }));
    assert!(rows.iter().any(|row| {
        row.get(field("account")) == Some("676101")
            && row.get(field("side")) == Some("D")
            && row.get(field("us_amount")) == Some("10.00")
    }));
    for (path, before) in [&candidates, &journal, &accounts, &parameters]
        .into_iter()
        .zip(inputs_before)
    {
        assert_eq!(
            fs::read(path).unwrap(),
            before,
            "changed {}",
            path.display()
        );
    }

    let generated_dir = dir.join("generated-vouchers");
    let generated = cli(&[
        "ctregu04",
        "generar-asientos",
        candidates.to_str().unwrap(),
        journal.to_str().unwrap(),
        accounts.to_str().unwrap(),
        parameters.to_str().unwrap(),
        "2024-03-31",
        generated_dir.to_str().unwrap(),
    ]);
    assert!(
        generated.status.success(),
        "{}",
        String::from_utf8_lossy(&generated.stderr)
    );
    let template = generated_dir.join("030001-us.csv");
    assert!(template.exists());

    let registered_journal = dir.join("registered-journal.csv");
    let registered_states = dir.join("registered-states.csv");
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
        "55",
        "030001",
    ]);
    assert!(
        finalized.status.success(),
        "{}",
        String::from_utf8_lossy(&finalized.stderr)
    );
    let finalized_states = dir.join("finalized-states.csv");
    fs::write(&finalized_states, finalized.stdout).unwrap();

    let output_dir = dir.join("march-consolidation");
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
    ]);
    assert!(
        consolidated.status.success(),
        "{}",
        String::from_utf8_lossy(&consolidated.stderr)
    );

    let consolidated_journal = output_dir.join("journal.csv");
    let mut reader = csv::Reader::from_path(&consolidated_journal).unwrap();
    let headers = reader.headers().unwrap().clone();
    let field = |name: &str| headers.iter().position(|header| header == name).unwrap();
    let rows = reader.records().map(Result::unwrap).collect::<Vec<_>>();
    let generated_rows = rows
        .iter()
        .filter(|row| row.get(field("automatic_origin")) == Some("fixed_destination"))
        .collect::<Vec<_>>();
    assert_eq!(generated_rows.len(), 4);
    assert!(generated_rows.iter().any(|row| {
        row.get(field("sequence")) == Some("8000")
            && row.get(field("account")) == Some("120201")
            && row.get(field("side")) == Some("H")
            && row.get(field("currency")) == Some("US")
            && row.get(field("amount")) == Some("10.00")
    }));
    assert!(generated_rows.iter().any(|row| {
        row.get(field("sequence")) == Some("8001")
            && row.get(field("account")) == Some("120202")
            && row.get(field("side")) == Some("D")
            && row.get(field("currency")) == Some("US")
            && row.get(field("amount")) == Some("10.00")
    }));
    assert!(generated_rows.iter().any(|row| {
        row.get(field("sequence")) == Some("8002")
            && row.get(field("account")) == Some("676201")
            && row.get(field("side")) == Some("D")
            && row.get(field("currency")) == Some("US")
            && row.get(field("amount")) == Some("10.00")
    }));
    assert!(generated_rows.iter().any(|row| {
        row.get(field("sequence")) == Some("8003")
            && row.get(field("account")) == Some("676202")
            && row.get(field("side")) == Some("H")
            && row.get(field("currency")) == Some("US")
            && row.get(field("amount")) == Some("10.00")
    }));

    let _ = fs::remove_dir_all(dir);
}
