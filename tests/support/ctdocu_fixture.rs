use std::{
    fs,
    path::PathBuf,
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

const ACCOUNTS: &str = concat!(
    "code,name,type,balance_level,annex_type,reference_annex_type,",
    "requires_document_reference,requires_due_date,requires_document_reference_2,",
    "reference_currency,bank_reconciliation\n",
    "120101,Receivables,A,3,C,C,S,S,N,,N\n",
    "421101,Payables,P,3,P,,S,S,N,,N\n",
    "201,Offset,P,,,,N,N,N,,N\n",
);

const JOURNAL: &str = concat!(
    "date,subjournal,voucher,currency,account,side,amount,annex,reference_annex,",
    "document_type,document_number,document_date,due_date\n",
    "2024-01-10,00,000001,MN,120101,D,100.00,A1,A2,FA,INV-1,2024-01-10,2024-02-10\n",
    "2024-01-10,00,000001,MN,201,H,100.00,,,,,,\n",
    "2024-01-10,00,000002,MN,120101,D,50.00,A1,A2,FA,INV-2,2024-01-10,2024-02-10\n",
    "2024-01-10,00,000002,MN,201,H,50.00,,,,,,\n",
    "2024-01-10,00,000003,MN,120101,D,30.00,A1,A2,FA,INV-3,2024-01-10,2024-02-10\n",
    "2024-01-10,00,000003,MN,201,H,30.00,,,,,,\n",
    "2024-01-10,00,000004,US,120101,D,10.00,A1,A2,FA,INV-4,2024-01-10,2024-02-10\n",
    "2024-01-10,00,000004,US,201,H,10.00,,,,,,\n",
    "2024-01-20,00,000005,MN,120101,H,100.00,A1,A2,FA,INV-1,2024-01-10,2024-02-10\n",
    "2024-01-20,00,000005,MN,201,D,100.00,,,,,,\n",
    "2024-01-10,00,000006,MN,120101,H,50.00,A1,A2,FA,INV-2,2024-01-10,2024-02-10\n",
    "2024-01-10,00,000006,MN,201,D,50.00,,,,,,\n",
    "2024-01-11,00,000007,MN,421101,H,40.00,P1,,FA,BILL-1,2024-01-11,2024-02-10\n",
    "2024-01-11,00,000007,MN,201,D,40.00,,,,,,\n",
    "2024-01-21,00,000008,US,120101,D,25.00,A1,A2,FA,INV-1,2024-01-10,2024-02-10\n",
    "2024-01-21,00,000008,US,201,H,25.00,,,,,,\n",
);

const ANNEXES: &str = concat!(
    "type,code,name,reference,ruc,currency,status\n",
    "C,A1,Customer One,,20100000001,MN,V\n",
    "C,A2,Reference Customer,,20100000002,MN,V\n",
    "P,P1,Vendor One,,20100000003,MN,V\n",
);

pub struct Fixture {
    pub directory: PathBuf,
    pub states: PathBuf,
    pub journal: PathBuf,
    pub accounts: PathBuf,
    pub annexes: PathBuf,
    pub document_types: PathBuf,
}

pub fn fixture() -> Fixture {
    let directory = std::env::temp_dir().join(format!(
        "contable-ctdocu-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&directory).unwrap();
    let fixture = Fixture {
        states: directory.join("states.csv"),
        journal: directory.join("journal.csv"),
        accounts: directory.join("accounts.csv"),
        annexes: directory.join("annexes.csv"),
        document_types: directory.join("document-types.csv"),
        directory,
    };
    fs::write(fixture.directory.join("periods.csv"), "month,status\n").unwrap();
    fs::write(
        &fixture.states,
        concat!(
            "date,subjournal,voucher,status,finalized_hash\n",
            "2024-01-10,00,000001,P,\n",
            "2024-01-10,00,000002,P,\n",
            "2024-01-10,00,000003,P,\n",
            "2024-01-10,00,000004,P,\n",
            "2024-01-20,00,000005,P,\n",
            "2024-01-10,00,000006,P,\n",
            "2024-01-11,00,000007,P,\n",
            "2024-01-21,00,000008,P,\n",
        ),
    )
    .unwrap();
    fs::write(&fixture.journal, JOURNAL).unwrap();
    fs::write(&fixture.accounts, ACCOUNTS).unwrap();
    fs::write(&fixture.annexes, ANNEXES).unwrap();
    fs::write(
        &fixture.document_types,
        "table,code,name,side\n06,FA,Invoice,\n",
    )
    .unwrap();
    for voucher in [
        "000001", "000002", "000003", "000004", "000005", "000006", "000007", "000008",
    ] {
        let output = Command::new(env!("CARGO_BIN_EXE_contable"))
            .args(["comprobantes", "finalizar"])
            .arg(fixture.directory.join("periods.csv"))
            .arg(&fixture.states)
            .arg(&fixture.journal)
            .arg(&fixture.accounts)
            .args(["00", voucher, "-"])
            .arg(&fixture.annexes)
            .arg(&fixture.document_types)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        fs::write(&fixture.states, output.stdout).unwrap();
    }
    fixture
}
