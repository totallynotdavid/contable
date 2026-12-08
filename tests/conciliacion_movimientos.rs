use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

static NEXT_FIXTURE: AtomicU64 = AtomicU64::new(0);

fn temp_dir() -> PathBuf {
    let id = NEXT_FIXTURE.fetch_add(1, Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!(
        "contable-conciliacion-movimientos-{}-{}-{id}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&path).unwrap();
    path
}

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(args)
        .output()
        .unwrap()
}

const MOVEMENTS: &str = concat!(
    "bank,month,date,subjournal,voucher,sequence,account,currency,side,document_type,document_number,document_date,amount\n",
    "011,2025-01,2025-01-15,01,000002,0001,10401,MN,H,CH,001234,2025-01-14,150.00\n",
    "011,2025-01,2025-01-16,01,000003,0001,10401,MN,D,EN,DEP-2,2025-01-16,80.00\n",
);

const DOCUMENT_TYPES: &str = concat!(
    "table,code,name,side\n",
    "15,CH,Cheque,H\n",
    "15,ND,Nota de cargo,H\n",
    "15,EN,Entrega,D\n",
);

fn correction_args<'a>(movements: &'a str, document_types: &'a str) -> [&'a str; 14] {
    [
        "conciliacion",
        "movimientos",
        "corregir",
        movements,
        document_types,
        "011",
        "2025-01",
        "2025-01-15",
        "01",
        "000002",
        "0001",
        "ND",
        "AB-19",
        "2025-01-13",
    ]
}

#[test]
fn corrects_document_type_number_and_date_without_changing_the_input() {
    let dir = temp_dir();
    let movements = dir.join("accounting-bank-movements.csv");
    let document_types = dir.join("document-types.csv");
    fs::write(&movements, MOVEMENTS).unwrap();
    fs::write(&document_types, DOCUMENT_TYPES).unwrap();
    let original = fs::read(&movements).unwrap();
    let args = correction_args(
        movements.to_str().unwrap(),
        document_types.to_str().unwrap(),
    );

    let result = run(&args);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert_eq!(fs::read(&movements).unwrap(), original);
    assert_eq!(
        String::from_utf8(result.stdout).unwrap(),
        concat!(
            "bank,month,date,subjournal,voucher,sequence,account,currency,side,document_type,document_number,document_date,amount\n",
            "011,2025-01,2025-01-15,01,000002,0001,10401,MN,H,ND,AB-19,2025-01-13,150.00\n",
            "011,2025-01,2025-01-16,01,000003,0001,10401,MN,D,EN,DEP-2,2025-01-16,80.00\n",
        )
    );
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn clears_the_document_date_with_an_empty_argument() {
    let dir = temp_dir();
    let movements = dir.join("accounting-bank-movements.csv");
    let document_types = dir.join("document-types.csv");
    fs::write(&movements, MOVEMENTS).unwrap();
    fs::write(&document_types, DOCUMENT_TYPES).unwrap();
    let mut args = correction_args(
        movements.to_str().unwrap(),
        document_types.to_str().unwrap(),
    );
    args[11] = "-";
    args[12] = "-";
    args[13] = "";

    let result = run(&args);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert!(
        String::from_utf8(result.stdout)
            .unwrap()
            .contains("011,2025-01,2025-01-15,01,000002,0001,10401,MN,H,CH,001234,,150.00\n")
    );
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn removes_one_accumulated_month_and_preserves_the_input_and_other_months() {
    let dir = temp_dir();
    let movements = dir.join("accounting-bank-movements.csv");
    let both_months = format!(
        "{MOVEMENTS}011,2025-02,2025-02-03,01,000004,0001,10401,MN,H,CH,004321,2025-02-02,210.00\n"
    );
    fs::write(&movements, &both_months).unwrap();
    let original = fs::read(&movements).unwrap();

    let result = run(&[
        "conciliacion",
        "movimientos",
        "eliminar",
        movements.to_str().unwrap(),
        "2025-01",
    ]);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert_eq!(fs::read(&movements).unwrap(), original);
    assert_eq!(
        String::from_utf8(result.stdout).unwrap(),
        concat!(
            "bank,month,date,subjournal,voucher,sequence,account,currency,side,document_type,document_number,document_date,amount\n",
            "011,2025-02,2025-02-03,01,000004,0001,10401,MN,H,CH,004321,2025-02-02,210.00\n",
        )
    );
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn rejects_invalid_months_and_inconsistent_movement_dates_without_output() {
    let dir = temp_dir();
    let movements = dir.join("accounting-bank-movements.csv");
    let mismatch = format!(
        "{MOVEMENTS}011,2025-02,2025-01-16,01,000004,0001,10401,MN,H,CH,004321,2025-01-15,210.00\n"
    );

    for (input, month, expected) in [
        (MOVEMENTS, "2025-13", "month must be a valid YYYY-MM value"),
        (
            mismatch.as_str(),
            "2025-01",
            "voucher date does not match accounting month",
        ),
    ] {
        fs::write(&movements, input).unwrap();
        let original = fs::read(&movements).unwrap();
        let result = run(&[
            "conciliacion",
            "movimientos",
            "eliminar",
            movements.to_str().unwrap(),
            month,
        ]);
        assert!(
            !result.status.success() && String::from_utf8_lossy(&result.stderr).contains(expected),
            "expected {expected:?}, got status {} and {:?}",
            result.status,
            String::from_utf8_lossy(&result.stderr)
        );
        assert!(result.stdout.is_empty());
        assert_eq!(fs::read(&movements).unwrap(), original);
    }

    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn rejects_invalid_movement_corrections_without_writing_partial_csv() {
    let dir = temp_dir();
    let movements = dir.join("accounting-bank-movements.csv");
    let document_types = dir.join("document-types.csv");
    fs::write(&document_types, DOCUMENT_TYPES).unwrap();

    for (name, input, changes, expected) in [
        (
            "movement not found",
            MOVEMENTS,
            ["01", "999999", "0001", "-", "AB-9", "-"],
            "accounting bank movement was not found",
        ),
        (
            "unknown document type",
            MOVEMENTS,
            ["01", "000002", "0001", "XX", "-", "-"],
            "unsupported bank document type",
        ),
        (
            "document type with a different side",
            MOVEMENTS,
            ["01", "000002", "0001", "EN", "-", "-"],
            "differs from accounting side H",
        ),
        (
            "empty document number",
            MOVEMENTS,
            ["01", "000002", "0001", "-", "", "-"],
            "document number cannot be empty",
        ),
        (
            "invalid document date",
            MOVEMENTS,
            ["01", "000002", "0001", "-", "-", "2025-02-30"],
            "document date must be empty or a valid YYYY-MM-DD date",
        ),
        (
            "no requested change",
            MOVEMENTS,
            ["01", "000002", "0001", "-", "-", "-"],
            "at least one document field must change",
        ),
        (
            "same document values",
            MOVEMENTS,
            ["01", "000002", "0001", "CH", "001234", "2025-01-14"],
            "at least one document field must change",
        ),
        (
            "voucher date outside month",
            MOVEMENTS,
            ["01", "000002", "0001", "-", "-", "2025-01-13"],
            "voucher date must be a valid date in the selected month",
        ),
    ] {
        fs::write(&movements, input).unwrap();
        let original = fs::read(&movements).unwrap();
        let mut args = correction_args(
            movements.to_str().unwrap(),
            document_types.to_str().unwrap(),
        );
        args[8] = changes[0];
        args[9] = changes[1];
        args[10] = changes[2];
        args[11] = changes[3];
        args[12] = changes[4];
        args[13] = changes[5];
        if name == "voucher date outside month" {
            args[7] = "2025-02";
        }

        let result = run(&args);
        let stderr = String::from_utf8_lossy(&result.stderr);
        assert!(
            !result.status.success() && stderr.contains(expected),
            "case {name}: expected {expected:?}, got status {} and {stderr:?}",
            result.status
        );
        assert!(result.stdout.is_empty(), "case {name}: unexpected output");
        assert_eq!(fs::read(&movements).unwrap(), original, "case {name}");
    }

    let duplicate = format!(
        "{MOVEMENTS}011,2025-01,2025-01-15,01,000002,0001,10401,MN,H,CH,001234,2025-01-14,150.00\n"
    );
    fs::write(&movements, &duplicate).unwrap();
    let result = run(&correction_args(
        movements.to_str().unwrap(),
        document_types.to_str().unwrap(),
    ));
    assert!(!result.status.success());
    assert!(String::from_utf8_lossy(&result.stderr).contains("movement key is not unique"));
    assert_eq!(fs::read(&movements).unwrap(), duplicate.as_bytes());

    fs::remove_dir_all(dir).unwrap();
}
