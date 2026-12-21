use std::{
    fs,
    path::PathBuf,
    process::Command,
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

static NEXT_FIXTURE: AtomicU64 = AtomicU64::new(0);

fn fixture() -> (PathBuf, PathBuf, Vec<PathBuf>) {
    let sequence = NEXT_FIXTURE.fetch_add(1, Ordering::Relaxed);
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let directory = std::env::temp_dir().join(format!(
        "contable-ctpdt02-{}-{nonce}-{sequence}",
        std::process::id()
    ));
    fs::create_dir(&directory).unwrap();

    let template = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ctregv12", "crear"])
        .output()
        .unwrap();
    assert!(
        template.status.success(),
        "{}",
        String::from_utf8_lossy(&template.stderr)
    );
    let mut template_reader = csv::Reader::from_reader(template.stdout.as_slice());
    let headers = template_reader.headers().unwrap().clone();
    let annexes = directory.join("annexes.csv");
    fs::write(&annexes, "type,code,name,reference,ruc,currency,status\n").unwrap();

    let archives = (1..=12)
        .map(|month| directory.join(format!("sales-2025-{month:02}.csv")))
        .collect::<Vec<_>>();
    for (index, path) in archives.iter().enumerate() {
        let mut writer = csv::Writer::from_path(path).unwrap();
        writer.write_record(&headers).unwrap();
        if index == 0 {
            let mut row = vec![String::new(); headers.len()];
            for (name, value) in [
                ("VT_SUBDIA", "08"),
                ("VT_COMPRO", "000001"),
                ("VT_FECCOM", "2025-01-15"),
                ("VT_FECDOC", "2025-01-10"),
                ("VT_TIPDOC", "01"),
                ("VT_SERDOC", "F001"),
                ("VT_NUMDOC", "0001"),
                ("VT_CODMON", "MN"),
                ("VT_NOMBRE", "Cliente Uno"),
                ("VT_RUC", "20123456789"),
                ("VT_CODANE", "C001"),
                ("VT_VANEXO", "C"),
                ("VT_MNAFEC", "100.00"),
                ("VT_MNINAF", "20.00"),
                ("VT_MNIGV", "18.00"),
                ("VT_MNTOTAL", "138.00"),
            ] {
                let column = headers.iter().position(|header| header == name).unwrap();
                row[column] = value.to_owned();
            }
            writer.write_record(row).unwrap();
        }
        writer.flush().unwrap();
    }
    (directory, annexes, archives)
}

#[test]
fn public_ctpdt02_route_checks_customer_identity_and_preserves_inputs() {
    let (directory, annexes, archives) = fixture();
    let annexes_before = fs::read(&annexes).unwrap();
    let archives_before = archives
        .iter()
        .map(|path| fs::read(path).unwrap())
        .collect::<Vec<_>>();

    let output = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ctpdt02", "consistencia", "2025"])
        .arg(&annexes)
        .args(&archives)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );

    let mut reader = csv::Reader::from_reader(output.stdout.as_slice());
    let headers = reader.headers().unwrap().clone();
    let index = |name: &str| headers.iter().position(|header| header == name).unwrap();
    let rows = reader.records().map(Result::unwrap).collect::<Vec<_>>();
    assert_eq!(rows.len(), 2);
    assert_eq!(&rows[0][index("record_type")], "criteria");
    assert_eq!(&rows[0][index("archive_months")], "12");
    assert_eq!(&rows[0][index("parity")], "partial");
    assert_eq!(&rows[1][index("record_type")], "customer");
    assert_eq!(&rows[1][index("customer_code")], "C001");
    assert_eq!(&rows[1][index("identity_status")], "missing-person-data");
    assert_eq!(&rows[1][index("document_count")], "1");
    assert_eq!(fs::read(&annexes).unwrap(), annexes_before);
    for (path, original) in archives.iter().zip(archives_before) {
        assert_eq!(fs::read(path).unwrap(), original);
    }

    fs::remove_dir_all(directory).unwrap();
}
