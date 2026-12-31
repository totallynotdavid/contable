use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
    sync::atomic::{AtomicUsize, Ordering},
};

static NEXT_FIXTURE_ID: AtomicUsize = AtomicUsize::new(0);
const ADJUSTMENT_HEADER: &str = "month,account_type,account_to_adjust,signed_amount";
const SUMMARY_HEADER: &str =
    "month,account_type,account_to_adjust,adjustment_account,signed_amount,parity_status";

struct Fixture {
    directory: PathBuf,
    mappings: PathBuf,
    adjustments: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let directory = loop {
            let id = NEXT_FIXTURE_ID.fetch_add(1, Ordering::Relaxed);
            let path =
                std::env::temp_dir().join(format!("contable-ctaju04-{}-{id}", std::process::id()));
            match fs::create_dir(&path) {
                Ok(()) => break path,
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(error) => panic!("create CTAJU04 fixture: {error}"),
            }
        };
        let mappings = directory.join("mappings.csv");
        let adjustments = directory.join("adjustments.csv");
        Self {
            directory,
            mappings,
            adjustments,
        }
    }

    fn run(&self, month: &str, account_type: &str) -> Output {
        Command::new(env!("CARGO_BIN_EXE_contable"))
            .args(["ctaju04", "resumir"])
            .arg(&self.mappings)
            .arg(&self.adjustments)
            .args([month, account_type])
            .output()
            .unwrap()
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.directory).unwrap();
    }
}

fn assert_success(output: &Output) {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

fn assert_failure(output: &Output, message: &str) {
    assert!(!output.status.success());
    assert!(
        String::from_utf8_lossy(&output.stderr).contains(message),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(output.stdout.is_empty());
}

fn mappings() -> &'static str {
    concat!(
        "account_type,account_to_adjust,adjustment_account,created_on,created_by\n",
        "B,101,900,2025-01-01,TEST\n",
        "B,201,901,2025-01-01,TEST\n",
        "N,101,902,2025-01-01,TEST\n",
        "F,701,903,2025-01-01,TEST\n",
    )
}

#[test]
fn exact_ctaju04_route_sums_selected_rows_by_category_and_month() {
    let fixture = Fixture::new();
    fs::write(&fixture.mappings, mappings()).unwrap();
    let adjustments = concat!(
        "month,account_type,account_to_adjust,signed_amount\n",
        "2025-01,B,101,10.25\n",
        "2025-01,B,101,-2.25\n",
        "2025-01,B,201,-3.00\n",
        "2025-02,B,101,100.00\n",
        "2025-01,N,101,99.00\n",
        "2025-01,F,701,-14.50\n",
    );
    fs::write(&fixture.adjustments, adjustments).unwrap();
    let source_before = fs::read(&fixture.adjustments).unwrap();

    for (account_type, expected_rows) in [
        (
            "B",
            "2025-01,B,101,900,8.00,partial\n2025-01,B,201,901,-3.00,partial\n",
        ),
        ("N", "2025-01,N,101,902,99.00,partial\n"),
        ("F", "2025-01,F,701,903,-14.50,partial\n"),
    ] {
        let output = fixture.run("2025-01", account_type);
        assert_success(&output);
        assert_eq!(
            String::from_utf8(output.stdout).unwrap(),
            format!("{SUMMARY_HEADER}\n{expected_rows}")
        );
    }
    assert_eq!(fs::read(&fixture.adjustments).unwrap(), source_before);
}

#[test]
fn exact_ctaju04_route_rejects_unmapped_selected_rows_without_stdout() {
    let fixture = Fixture::new();
    fs::write(&fixture.mappings, mappings()).unwrap();
    fs::write(
        &fixture.adjustments,
        concat!(
            "month,account_type,account_to_adjust,signed_amount\n",
            "2025-01,B,999,1.00\n",
        ),
    )
    .unwrap();

    let output = fixture.run("2025-01", "B");
    assert_failure(&output, "no CAJ mapping for B/999");
}

#[test]
fn exact_ctaju04_route_rejects_invalid_adjustment_rows() {
    let fixture = Fixture::new();
    fs::write(&fixture.mappings, mappings()).unwrap();

    for (row, message) in [
        ("2025-01,B,101", "found record with 3 fields"),
        ("2025-01,B,101,1.00,extra", "found record with 5 fields"),
        ("2025-13,B,101,1.00", "row 2: month must use YYYY-MM"),
        (
            "2025-01,X,101,1.00",
            "row 2: account type must be B, N, or F",
        ),
    ] {
        fs::write(
            &fixture.adjustments,
            format!("{ADJUSTMENT_HEADER}\n{row}\n"),
        )
        .unwrap();
        let output = fixture.run("2025-01", "B");
        assert_failure(&output, message);
    }
}

#[test]
fn exact_ctaju04_route_rejects_duplicate_mappings_malformed_rows_and_sum_overflow() {
    let fixture = Fixture::new();
    fs::write(
        &fixture.mappings,
        concat!(
            "account_type,account_to_adjust,adjustment_account,created_on,created_by\n",
            "B,101,900,2025-01-01,TEST\n",
            "B,101,901,2025-01-01,TEST\n",
        ),
    )
    .unwrap();
    fs::write(
        &fixture.adjustments,
        "month,account_type,account_to_adjust,signed_amount\n2025-01,B,101,1.00\n",
    )
    .unwrap();
    let duplicate = fixture.run("2025-01", "B");
    assert_failure(&duplicate, "duplicate adjustment account key");

    fs::write(&fixture.mappings, mappings()).unwrap();
    fs::write(
        &fixture.adjustments,
        "month,account_type,account_to_adjust,signed_amount\n2025-01,B,101,broken\n",
    )
    .unwrap();
    let malformed = fixture.run("2025-01", "B");
    assert_failure(&malformed, "signed_amount: invalid amount");

    fs::write(
        &fixture.adjustments,
        concat!(
            "month,account_type,account_to_adjust,signed_amount\n",
            "2025-02,B,101,broken\n",
        ),
    )
    .unwrap();
    let malformed_unselected = fixture.run("2025-01", "B");
    assert_failure(&malformed_unselected, "signed_amount: invalid amount");

    fs::write(
        &fixture.adjustments,
        concat!(
            "month,account_type,account_to_adjust,signed_amount\n",
            "2025-01,B,101,1000000000000000000000000000000000000.00\n",
            "2025-01,B,101,1000000000000000000000000000000000000.00\n",
        ),
    )
    .unwrap();
    let overflow = fixture.run("2025-01", "B");
    assert_failure(&overflow, "signed amount overflow");
}
