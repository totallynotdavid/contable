use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
    sync::atomic::{AtomicUsize, Ordering},
};

static NEXT_FIXTURE_ID: AtomicUsize = AtomicUsize::new(0);

fn temp_dir() -> PathBuf {
    loop {
        let id = NEXT_FIXTURE_ID.fetch_add(1, Ordering::Relaxed);
        let path =
            std::env::temp_dir().join(format!("contable-ctpbis01-{}-{id}", std::process::id()));
        match fs::create_dir(&path) {
            Ok(()) => return path,
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => panic!("create CTPBIS01 fixture directory: {error}"),
        }
    }
}

fn assert_success(result: &Output) {
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

fn rows(bytes: &[u8]) -> (csv::StringRecord, Vec<csv::StringRecord>) {
    let mut reader = csv::Reader::from_reader(bytes);
    let headers = reader.headers().unwrap().clone();
    let records = reader.records().map(Result::unwrap).collect();
    (headers, records)
}

fn column(headers: &csv::StringRecord, name: &str) -> usize {
    headers.iter().position(|header| header == name).unwrap()
}

fn account<'a>(
    headers: &csv::StringRecord,
    records: &'a [csv::StringRecord],
    code: &str,
) -> &'a csv::StringRecord {
    records
        .iter()
        .find(|row| &row[column(headers, "code")] == code)
        .unwrap()
}

#[test]
fn ctpbis01_lists_assigns_and_bulk_assigns_by_legacy_route() {
    let dir = temp_dir();
    let accounts = dir.join("accounts.csv");
    let original = concat!(
        "code,name,type,legacy_PVGLODET,_deleted,legacy_note\n",
        "60,Compras,X,,false,title\n",
        "601,Servicios,A,,false,blank-value\n",
        "602,Bienes,A,2,false,configured-value\n",
        "603,Eliminada,A,,true,deleted-value\n",
        "700,Exterior,A,,false,outside-prefix\n",
    );
    fs::write(&accounts, original).unwrap();

    let listed = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ctpbis01", "listar"])
        .arg(&accounts)
        .args(["60", "TODOS"])
        .output()
        .unwrap();
    assert_success(&listed);
    let (headers, listed_rows) = rows(&listed.stdout);
    assert_eq!(
        headers,
        csv::StringRecord::from(vec!["code", "name", "goods_services_type"])
    );
    assert_eq!(listed_rows.len(), 3);
    assert_eq!(listed_rows[0].get(0), Some("60"));
    assert_eq!(listed_rows[1].get(0), Some("601"));
    assert_eq!(listed_rows[1].get(2), Some(""));
    assert_eq!(listed_rows[2].get(0), Some("602"));
    assert_eq!(listed_rows[2].get(2), Some("2"));

    let assigned = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ctpbis01", "asignar"])
        .arg(&accounts)
        .args(["601", "1"])
        .output()
        .unwrap();
    assert_success(&assigned);
    let (headers, assigned_rows) = rows(&assigned.stdout);
    let assigned_account = account(&headers, &assigned_rows, "601");
    assert_eq!(
        assigned_account.get(column(&headers, "goods_services_type")),
        Some("1")
    );
    assert_eq!(
        assigned_account.get(column(&headers, "legacy_note")),
        Some("blank-value")
    );
    assert!(!headers.iter().any(|header| header == "legacy_PVGLODET"));

    let bulk = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ctpbis01", "masivo"])
        .arg(&accounts)
        .args(["60", "NINGUNO", "3"])
        .output()
        .unwrap();
    assert_success(&bulk);
    let (headers, bulk_rows) = rows(&bulk.stdout);
    assert_eq!(
        account(&headers, &bulk_rows, "601").get(column(&headers, "goods_services_type")),
        Some("3")
    );
    assert_eq!(
        account(&headers, &bulk_rows, "602").get(column(&headers, "goods_services_type")),
        Some("2")
    );
    assert_eq!(
        account(&headers, &bulk_rows, "603").get(column(&headers, "goods_services_type")),
        Some("")
    );
    assert_eq!(
        account(&headers, &bulk_rows, "700").get(column(&headers, "goods_services_type")),
        Some("")
    );

    let title_assignment = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ctpbis01", "asignar"])
        .arg(&accounts)
        .args(["60", "1"])
        .output()
        .unwrap();
    assert!(!title_assignment.status.success());
    assert!(title_assignment.stdout.is_empty());
    assert!(String::from_utf8_lossy(&title_assignment.stderr).contains("title accounts"));

    assert_eq!(fs::read_to_string(&accounts).unwrap(), original);
    fs::remove_dir_all(dir).unwrap();
}
