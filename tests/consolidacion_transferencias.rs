use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
    time::{SystemTime, UNIX_EPOCH},
};

fn temp_dir() -> PathBuf {
    let path = std::env::temp_dir().join(format!(
        "contable-cost-center-transfers-{}-{}",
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
        .expect("run Contable CLI")
}

fn finalize(
    periods: &PathBuf,
    states: &PathBuf,
    journal: &PathBuf,
    accounts: &PathBuf,
    centers: &PathBuf,
    subjournal: &str,
    voucher: &str,
    output: &PathBuf,
) {
    let result = cli(&[
        "comprobantes",
        "finalizar",
        periods.to_str().unwrap(),
        states.to_str().unwrap(),
        journal.to_str().unwrap(),
        accounts.to_str().unwrap(),
        subjournal,
        voucher,
        centers.to_str().unwrap(),
    ]);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    fs::write(output, result.stdout).unwrap();
}

#[test]
fn consolidation_generates_cost_center_transfers_only_for_eligible_details() {
    let dir = temp_dir();
    let periods = dir.join("periods.csv");
    let states = dir.join("states.csv");
    let journal = dir.join("journal.csv");
    let accounts = dir.join("accounts.csv");
    let rates = dir.join("rates.csv");
    let centers = dir.join("centers.csv");
    let transfers = dir.join("transfers.csv");

    fs::write(&periods, "month,status\n").unwrap();
    fs::write(
        &states,
        concat!(
            "date,subjournal,voucher,status,finalized_hash\n",
            "2024-03-15,00,000001,P,\n",
            "2024-03-15,91,910001,P,\n",
        ),
    )
    .unwrap();
    fs::write(
        &journal,
        concat!(
            "date,subjournal,voucher,currency,account,side,amount,memo,sequence,cost_center\n",
            "2024-03-15,00,000001,MN,601001,D,100.00,Cost with center,1,010\n",
            "2024-03-15,00,000001,MN,101001,H,100.00,Offset,2,\n",
            "2024-03-15,00,000001,MN,701001,H,10.00,Other account class,3,010\n",
            "2024-03-15,00,000001,MN,101001,D,10.00,Offset,4,\n",
            "2024-03-15,00,000001,MN,601002,D,20.00,Cost without center,5,\n",
            "2024-03-15,00,000001,MN,101001,H,20.00,Offset,6,\n",
            "2024-03-15,91,910001,MN,601001,D,40.00,Series 9 cost,1,010\n",
            "2024-03-15,91,910001,MN,101001,H,40.00,Offset,2,\n",
        ),
    )
    .unwrap();
    fs::write(
        &accounts,
        concat!(
            "code,name,type,balance_level,requires_cost_center\n",
            "601001,Cost with center,V,1,true\n",
            "601002,Cost without center,V,1,false\n",
            "701001,Other account class,G,1,true\n",
            "101001,Cash,A,1,false\n",
            "901001,Cost destination,V,1,true\n",
            "791001,Distribution account,G,1,true\n",
        ),
    )
    .unwrap();
    fs::write(&rates, "date,currency,buy,sell\n2024-03-01,US,3.70,3.80\n").unwrap();
    fs::write(&centers, "code,name\n010,Administration\n").unwrap();
    fs::write(
        &transfers,
        "cost_center,debit_account,credit_account,factor\n010,901001,791001,50\n",
    )
    .unwrap();

    let first_finalized = dir.join("states-00.csv");
    finalize(
        &periods,
        &states,
        &journal,
        &accounts,
        &centers,
        "00",
        "000001",
        &first_finalized,
    );
    let finalized_states = dir.join("states-final.csv");
    finalize(
        &periods,
        &first_finalized,
        &journal,
        &accounts,
        &centers,
        "91",
        "910001",
        &finalized_states,
    );

    let preview = cli(&[
        "consolidacion",
        "previo",
        periods.to_str().unwrap(),
        finalized_states.to_str().unwrap(),
        journal.to_str().unwrap(),
        accounts.to_str().unwrap(),
        rates.to_str().unwrap(),
        "2024-03",
        centers.to_str().unwrap(),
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
        journal.to_str().unwrap(),
        accounts.to_str().unwrap(),
        rates.to_str().unwrap(),
        "2024-03",
        output_dir.to_str().unwrap(),
        centers.to_str().unwrap(),
        "-",
        "-",
        "--transfers",
        transfers.to_str().unwrap(),
    ]);
    assert!(
        consolidated.status.success(),
        "{}",
        String::from_utf8_lossy(&consolidated.stderr)
    );
    for name in ["journal.csv", "states.csv", "periods.csv", "balances.csv"] {
        assert!(
            output_dir.join(name).is_file(),
            "consolidation bundle is missing {name}"
        );
    }
    assert!(
        String::from_utf8(consolidated.stdout)
            .unwrap()
            .starts_with(concat!(
                "month,type,parity_status,fixed_destination_details,",
                "cost_center_transfer_details,journal_file,states_file,periods_file,",
                "balances_file\n2024-03,previo,partial,0,2,"
            ))
    );

    let mut reader = csv::Reader::from_path(output_dir.join("journal.csv")).unwrap();
    let headers = reader.headers().unwrap().clone();
    let field = |name: &str| headers.iter().position(|header| header == name).unwrap();
    let rows = reader.records().map(Result::unwrap).collect::<Vec<_>>();
    let generated = rows
        .iter()
        .filter(|row| row.get(field("automatic_origin")) == Some("cost_center_transfer"))
        .collect::<Vec<_>>();

    assert_eq!(generated.len(), 2);
    assert!(generated.iter().any(|row| {
        row.get(field("subjournal")) == Some("00")
            && row.get(field("voucher")) == Some("000001")
            && row.get(field("sequence")) == Some("8000")
            && row.get(field("account")) == Some("901001")
            && row.get(field("side")) == Some("D")
            && row.get(field("amount")) == Some("50.00")
    }));
    assert!(generated.iter().any(|row| {
        row.get(field("subjournal")) == Some("00")
            && row.get(field("voucher")) == Some("000001")
            && row.get(field("sequence")) == Some("8001")
            && row.get(field("account")) == Some("791001")
            && row.get(field("side")) == Some("H")
            && row.get(field("amount")) == Some("50.00")
    }));
    assert!(
        generated
            .iter()
            .all(|row| row.get(field("subjournal")) == Some("00"))
    );

    fs::remove_dir_all(dir).unwrap();
}
