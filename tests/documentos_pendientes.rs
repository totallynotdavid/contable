use std::{
    fs,
    path::Path,
    process::{Command, Output},
    time::{SystemTime, UNIX_EPOCH},
};

fn temp_dir() -> std::path::PathBuf {
    let path = std::env::temp_dir().join(format!(
        "contable-document-reports-{}-{}",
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

fn finalize(
    dir: &Path,
    states: &Path,
    journal: &Path,
    accounts: &Path,
    annexes: &Path,
    document_types: &Path,
    voucher: &str,
) {
    let output = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["comprobantes", "finalizar"])
        .arg(dir.join("periods.csv"))
        .arg(states)
        .arg(journal)
        .arg(accounts)
        .args(["00", voucher, "-"])
        .arg(annexes)
        .arg(document_types)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    fs::write(states, output.stdout).unwrap();
}

fn report_args<'a>(
    command: &'a str,
    states: &'a Path,
    journal: &'a Path,
    accounts: &'a Path,
    cutoff: &'a str,
    annexes: &'a Path,
    document_types: &'a Path,
) -> Vec<String> {
    [
        "documentos".to_owned(),
        command.to_owned(),
        states.display().to_string(),
        journal.display().to_string(),
        accounts.display().to_string(),
        cutoff.to_owned(),
        "-".to_owned(),
        "-".to_owned(),
        "-".to_owned(),
        annexes.display().to_string(),
        document_types.display().to_string(),
    ]
    .into()
}

#[test]
fn derives_pending_documents_and_annex_balances_from_finalized_vouchers() {
    let dir = temp_dir();
    let periods = dir.join("periods.csv");
    let states = dir.join("states.csv");
    let journal = dir.join("journal.csv");
    let accounts = dir.join("accounts.csv");
    let annexes = dir.join("annexes.csv");
    let document_types = dir.join("document-types.csv");
    fs::write(&periods, "month,status\n").unwrap();
    fs::write(
        &states,
        concat!(
            "date,subjournal,voucher,status,finalized_hash\n",
            "2024-01-10,00,000001,P,\n",
            "2024-01-15,00,000002,P,\n",
            "2024-01-20,00,000003,P,\n",
            "2024-01-25,00,000004,P,\n",
            "2024-01-26,00,000005,P,\n",
            "2024-01-27,00,000006,P,\n",
        ),
    )
    .unwrap();
    fs::write(
        &accounts,
        concat!(
            "code,name,type,balance_level,annex_type,reference_annex_type,",
            "requires_document_reference,requires_due_date,",
            "requires_document_reference_2,reference_currency,bank_reconciliation\n",
            "120101,Receivables,A,3,C,,S,S,N,,N\n",
            "120201,Annex Receivables,A,2,C,,,,,,\n",
            "201,Offset,P,,,,N,N,N,,N\n",
        ),
    )
    .unwrap();
    fs::write(
        &annexes,
        concat!(
            "type,code,name,reference,ruc,currency,status\n",
            "C,A1,Customer One,,20100000001,MN,V\n",
            "C,A2,Customer Two,,20100000002,US,V\n",
        ),
    )
    .unwrap();
    fs::write(&document_types, "table,code,name,side\n06,FA,Invoice,\n").unwrap();
    fs::write(
        &journal,
        concat!(
            "date,subjournal,voucher,currency,account,side,amount,annex,document_type,",
            "document_number,document_date,due_date\n",
            "2024-01-10,00,000001,MN,120101,D,100.00,A1,FA,INV-1,2024-01-10,2024-02-10\n",
            "2024-01-10,00,000001,MN,201,H,100.00,,,,,\n",
            "2024-01-15,00,000002,MN,120101,H,100.00,A1,FA,INV-1,2024-01-10,2024-02-10\n",
            "2024-01-15,00,000002,MN,201,D,100.00,,,,,\n",
            "2024-01-20,00,000003,US,120101,D,10.50,A2,FA,INV-2,2024-01-20,2024-03-20\n",
            "2024-01-20,00,000003,US,201,H,10.50,,,,,\n",
            "2024-01-25,00,000004,MN,120201,D,30.00,A1,,,,\n",
            "2024-01-25,00,000004,MN,201,H,30.00,,,,,\n",
            "2024-01-26,00,000005,US,120101,D,7.00,A1,FA,INV-1,2024-01-10,2024-02-10\n",
            "2024-01-26,00,000005,US,201,H,7.00,,,,,\n",
            "2024-01-27,00,000006,US,120101,H,10.50,A2,FA,INV-2,2024-01-20,2024-03-20\n",
            "2024-01-27,00,000006,US,201,D,10.50,,,,,\n",
        ),
    )
    .unwrap();

    finalize(
        &dir,
        &states,
        &journal,
        &accounts,
        &annexes,
        &document_types,
        "000001",
    );
    let before_second_voucher = report_args(
        "pendientes",
        &states,
        &journal,
        &accounts,
        "2024-01-12",
        &annexes,
        &document_types,
    );
    let output = cli(&before_second_voucher
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>());
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(String::from_utf8(output.stdout).unwrap().contains("INV-1"));

    for voucher in ["000002", "000003", "000004", "000005", "000006"] {
        finalize(
            &dir,
            &states,
            &journal,
            &accounts,
            &annexes,
            &document_types,
            voucher,
        );
    }

    let pending = report_args(
        "pendientes",
        &states,
        &journal,
        &accounts,
        "2024-01-31",
        &annexes,
        &document_types,
    );
    let output = cli(&pending.iter().map(String::as_str).collect::<Vec<_>>());
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        concat!(
            "account,name,annex_type,annex,reference_annex,document_type,document_number,",
            "document_date,due_date,document_reference_2_type,document_reference_2_number,",
            "document_reference_2_date,mn_debit,mn_credit,mn_balance,us_debit,us_credit,",
            "us_balance,status\n",
            "120101,Receivables,C,A1,,FA,INV-1,2024-01-10,2024-02-10,,,,100.00,100.00,",
            "0.00,7.00,0.00,7.00,pending\n",
        )
    );

    let mut with_cancelled = pending.clone();
    with_cancelled.push("--cancelados".to_owned());
    let output = cli(&with_cancelled
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>());
    assert!(output.status.success());
    let all_documents = String::from_utf8(output.stdout).unwrap();
    assert!(all_documents.contains("INV-1"));
    assert!(all_documents.contains("cancelled"));
    assert!(all_documents.contains("INV-2"));

    let annex_report = report_args(
        "saldo-anexo",
        &states,
        &journal,
        &accounts,
        "2024-01-31",
        &annexes,
        &document_types,
    );
    let output = cli(&annex_report.iter().map(String::as_str).collect::<Vec<_>>());
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        concat!(
            "account,name,annex_type,annex,currency,debit,credit,balance\n",
            "120101,Receivables,C,A1,MN,100.00,100.00,0.00\n",
            "120101,Receivables,C,A1,US,7.00,0.00,7.00\n",
            "120101,Receivables,C,A2,US,10.50,10.50,0.00\n",
            "120201,Annex Receivables,C,A1,MN,30.00,0.00,30.00\n",
        )
    );

    let invalid_date = report_args(
        "pendientes",
        &states,
        &journal,
        &accounts,
        "2024-02-30",
        &annexes,
        &document_types,
    );
    let output = cli(&invalid_date.iter().map(String::as_str).collect::<Vec<_>>());
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("cutoff must be"));
}
