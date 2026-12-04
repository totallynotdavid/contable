use std::{
    fs,
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

#[test]
fn exports_records_and_memos_through_cli() {
    let dir = std::env::temp_dir().join(format!(
        "contable-test-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&dir).unwrap();
    let mut dbf = vec![0; 97 + 16];
    dbf[0] = 0x83;
    dbf[4..8].copy_from_slice(&1u32.to_le_bytes());
    dbf[8..10].copy_from_slice(&97u16.to_le_bytes());
    dbf[10..12].copy_from_slice(&16u16.to_le_bytes());
    dbf[32..36].copy_from_slice(b"NAME");
    dbf[43] = b'C';
    dbf[48] = 5;
    dbf[64..68].copy_from_slice(b"NOTE");
    dbf[75] = b'M';
    dbf[80] = 10;
    dbf[96] = 13;
    dbf[97] = b'*';
    dbf[98..103].copy_from_slice(b"a,\xe9  ");
    dbf[103..113].copy_from_slice(b"         1");
    let table = dir.join("sample.DBF");
    fs::write(&table, dbf).unwrap();
    let mut memo = vec![0; 512];
    memo.extend_from_slice(b"hello, memo\x1a\x1a");
    fs::write(dir.join("sample.DBT"), memo).unwrap();
    let result = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["export", "cp1252"])
        .arg(&table)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let mut reader = csv::Reader::from_reader(result.stdout.as_slice());
    assert_eq!(
        reader.headers().unwrap(),
        &csv::StringRecord::from(vec!["_deleted", "NAME", "NOTE"])
    );
    assert_eq!(
        reader.records().next().unwrap().unwrap(),
        csv::StringRecord::from(vec!["true", "a,é", "hello, memo"])
    );
    let archive = Command::new(env!("CARGO_BIN_EXE_contable"))
        .arg("export-raw")
        .arg(&table)
        .output()
        .unwrap();
    assert!(
        archive.status.success(),
        "{}",
        String::from_utf8_lossy(&archive.stderr)
    );
    let mut reader = csv::Reader::from_reader(archive.stdout.as_slice());
    let mut reconstructed = Vec::new();
    let mut reconstructed_memo = Vec::new();
    for row in reader.records() {
        let row = row.unwrap();
        let hex = &row[2];
        let decoded: Vec<u8> = hex
            .as_bytes()
            .chunks_exact(2)
            .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap())
            .collect();
        if &row[0] == "memo" {
            reconstructed_memo = decoded;
        } else {
            reconstructed.extend(decoded);
        }
    }
    assert_eq!(reconstructed, fs::read(&table).unwrap());
    assert_eq!(
        reconstructed_memo,
        fs::read(dir.join("sample.DBT")).unwrap()
    );
    fs::remove_dir_all(dir).unwrap();
}
