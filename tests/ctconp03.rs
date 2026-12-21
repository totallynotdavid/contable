use std::{
    fs,
    path::PathBuf,
    process::Command,
    sync::atomic::{AtomicU64, Ordering},
};

static NEXT_DIR: AtomicU64 = AtomicU64::new(0);

fn workdir() -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "contable-ctconp03-{}-{}",
        std::process::id(),
        NEXT_DIR.fetch_add(1, Ordering::Relaxed)
    ));
    fs::create_dir(&dir).unwrap();
    dir
}

#[test]
fn public_sql_module_name_corrects_the_selected_movement() {
    let directory = workdir();
    let movements = directory.join("accounting-bank-movements.csv");
    let document_types = directory.join("document-types.csv");
    fs::write(
        &movements,
        concat!(
            "bank,month,date,subjournal,voucher,sequence,account,currency,side,document_type,document_number,document_date,amount\n",
            "011,2025-01,2025-01-15,01,000002,0001,10401,MN,H,CH,001234,2025-01-14,150.00\n",
            "011,2025-01,2025-01-16,01,000003,0001,10401,MN,D,EN,DEP-2,2025-01-16,80.00\n",
        ),
    )
    .unwrap();
    fs::write(
        &document_types,
        concat!(
            "table,code,name,side\n",
            "15,CH,Cheque,H\n",
            "15,ND,Nota de cargo,H\n",
            "15,EN,Entrega,D\n",
        ),
    )
    .unwrap();
    let original = fs::read(&movements).unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ctconp03", "corregir"])
        .arg(&movements)
        .arg(&document_types)
        .args([
            "011",
            "2025-01",
            "2025-01-15",
            "01",
            "000002",
            "0001",
            "ND",
            "AB-19",
            "2025-01-13",
        ])
        .output()
        .unwrap();

    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(fs::read(&movements).unwrap(), original);
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        concat!(
            "bank,month,date,subjournal,voucher,sequence,account,currency,side,document_type,document_number,document_date,amount\n",
            "011,2025-01,2025-01-15,01,000002,0001,10401,MN,H,ND,AB-19,2025-01-13,150.00\n",
            "011,2025-01,2025-01-16,01,000003,0001,10401,MN,D,EN,DEP-2,2025-01-16,80.00\n",
        )
    );

    fs::remove_dir_all(directory).unwrap();
}
