use std::{
    fs,
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

#[test]
fn suppresses_concept_for_single_character_e_and_a_states() {
    let directory = std::env::temp_dir().join(format!(
        "contable-ctcheq02-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&directory).unwrap();
    let cheques = directory.join("PCH01.csv");
    let banks = directory.join("bank-accounts.csv");
    fs::write(
        &cheques,
        concat!(
            "_deleted,CH_CNUMCTA,CH_CNUMCHE,CH_CNOMCHE,CH_CSUBDIA,CH_CNUMCOM,CH_NIMPOCH,CH_CCODMON,CH_CESTADO,CH_CCONCEP,CH_DFECCHE\n",
            "false,011,0001,Ana,01,000001,10.00,MN,E,Estado E,20250101\n",
            "false,011,0002,Beto,01,000002,20.00,MN,A,Estado A,20250102\n",
            "false,011,0003,Cora,01,000003,30.00,MN,P,Visible,20250103\n",
        ),
    )
    .unwrap();
    fs::write(
        &banks,
        concat!(
            "code,description,bank_name,account_number,currency,financial_entity,report_account_type,report_order,ledger_account\n",
            "011,Current account,Bank One,001,MN,002,1,,10401\n",
        ),
    )
    .unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ctcheq02"])
        .arg(&cheques)
        .arg(&banks)
        .args(["2025-01-01", "2025-01-31", "011", "011", "S"])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let mut reader = csv::Reader::from_reader(output.stdout.as_slice());
    let headers = reader.headers().unwrap().clone();
    let state = headers.iter().position(|header| header == "state").unwrap();
    let concept = headers
        .iter()
        .position(|header| header == "concept")
        .unwrap();
    let rows: Vec<_> = reader.records().collect::<Result<_, _>>().unwrap();
    for row in rows.iter().filter(|row| row.get(0) == Some("cheque")) {
        match row.get(state).unwrap() {
            "E" | "A" => assert_eq!(row.get(concept), Some("")),
            "P" => assert_eq!(row.get(concept), Some("Visible")),
            other => panic!("unexpected cheque state {other}"),
        }
    }
    fs::remove_dir_all(directory).unwrap();
}
