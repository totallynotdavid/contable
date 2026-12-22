use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
    sync::atomic::{AtomicUsize, Ordering},
};

static NEXT_TEMP_DIR: AtomicUsize = AtomicUsize::new(0);

struct Fixture {
    dir: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let dir = (0..100)
            .find_map(|_| {
                let counter = NEXT_TEMP_DIR.fetch_add(1, Ordering::Relaxed);
                let candidate = std::env::temp_dir().join(format!(
                    "contable-ctelim01-{}-{counter}",
                    std::process::id()
                ));
                match fs::create_dir(&candidate) {
                    Ok(()) => Some(candidate),
                    Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => None,
                    Err(error) => panic!("could not create test directory: {error}"),
                }
            })
            .expect("could not allocate a unique test directory");
        let fixture = Self { dir };
        fixture.write("periods.csv", "month,status\n");
        fixture.write(
            "states.csv",
            concat!(
                "date,subjournal,voucher,status,finalized_hash,description,conversion\n",
                "2025-01-10,01,000001,P,,Compra,N\n",
                "2025-01-11,01,000002,P,,Venta,N\n",
            ),
        );
        fixture.write(
            "journal.csv",
            concat!(
                "date,subjournal,voucher,currency,account,side,amount,cost_center,annex,document_type,document_number,document_date,memo\n",
                "2025-01-10,01,000001,MN,601,D,10.00,,,,,,Compra\n",
                "2025-01-10,01,000001,MN,101,H,10.00,,,,,,Pago\n",
                "2025-01-11,01,000002,MN,101,D,20.00,,,,,,Cobro\n",
                "2025-01-11,01,000002,MN,701,H,20.00,,,,,,Venta\n",
            ),
        );
        fixture
    }

    fn path(&self, name: &str) -> PathBuf {
        self.dir.join(name)
    }

    fn write(&self, name: &str, contents: &str) {
        fs::write(self.path(name), contents).unwrap();
    }

    fn run(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_contable"))
            .args(args)
            .current_dir(&self.dir)
            .output()
            .unwrap()
    }

    fn preview(&self) -> String {
        let output = self.run(&[
            "ctelim01",
            "previsualizar",
            "states.csv",
            "journal.csv",
            "2025",
            "01",
            "todos",
            "-",
            "-",
        ]);
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8(output.stdout).unwrap()
    }
}

#[test]
fn previews_and_deletes_selected_vouchers_with_audit_rows() {
    let fixture = Fixture::new();
    let original_states = fs::read(fixture.path("states.csv")).unwrap();
    let original_journal = fs::read(fixture.path("journal.csv")).unwrap();
    let selection = fixture.preview();
    let mut reader = csv::Reader::from_reader(selection.as_bytes());
    assert_eq!(
        reader.headers().unwrap().iter().collect::<Vec<_>>(),
        ["date", "subjournal", "voucher", "status", "journal_hash"]
    );
    let selected_rows = reader
        .records()
        .map(|row| row.unwrap().iter().map(str::to_owned).collect::<Vec<_>>())
        .collect::<Vec<_>>();
    assert_eq!(
        selected_rows
            .iter()
            .map(|row| row[..4].to_vec())
            .collect::<Vec<_>>(),
        vec![
            vec!["2025-01-10", "01", "000001", "P"],
            vec!["2025-01-11", "01", "000002", "P"],
        ]
    );
    assert!(
        selected_rows.iter().all(|row| {
            row[4].len() == 64 && row[4].bytes().all(|byte| byte.is_ascii_hexdigit())
        })
    );
    fixture.write("selection.csv", &selection);
    fixture.write(
        "deletion-log.csv",
        concat!(
            "deleted_on,deleted_by,date,subjournal,voucher,status,detail_count\n",
            "2024-12-31,OLD,2024-12-30,00,000009,P,0\n",
        ),
    );

    let output = fixture.run(&[
        "ctelim01",
        "eliminar",
        "periods.csv",
        "states.csv",
        "journal.csv",
        "selection.csv",
        "deletion-log.csv",
        "CAPTURE",
        "2025-01-31",
        "journal-out.csv",
        "states-out.csv",
        "deletion-log-out.csv",
    ]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        fs::read_to_string(fixture.path("journal-out.csv")).unwrap(),
        "date,subjournal,voucher,currency,account,side,amount,cost_center,annex,document_type,document_number,document_date,memo\n"
    );
    assert_eq!(
        fs::read_to_string(fixture.path("states-out.csv")).unwrap(),
        "date,subjournal,voucher,status,finalized_hash,description,conversion\n"
    );
    assert_eq!(
        fs::read_to_string(fixture.path("deletion-log-out.csv")).unwrap(),
        concat!(
            "deleted_on,deleted_by,date,subjournal,voucher,status,detail_count\n",
            "2024-12-31,OLD,2024-12-30,00,000009,P,0\n",
            "2025-01-31,CAPTURE,2025-01-10,01,000001,P,2\n",
            "2025-01-31,CAPTURE,2025-01-11,01,000002,P,2\n",
        )
    );
    let log_view = fixture.run(&[
        "ctlogc01",
        "auditoria",
        "deletion-log-out.csv",
        "01",
        "01",
        "-",
    ]);
    assert!(
        log_view.status.success(),
        "{}",
        String::from_utf8_lossy(&log_view.stderr)
    );
    let log_rows = csv::Reader::from_reader(log_view.stdout.as_slice())
        .records()
        .map(Result::unwrap)
        .collect::<Vec<_>>();
    assert_eq!(log_rows.len(), 2);
    assert_eq!(log_rows[0].get(1), Some("CAPTURE"));
    assert_eq!(log_rows[0].get(2), Some("2025-01-10"));
    assert_eq!(
        fs::read(fixture.path("states.csv")).unwrap(),
        original_states
    );
    assert_eq!(
        fs::read(fixture.path("journal.csv")).unwrap(),
        original_journal
    );
}

#[test]
fn refuses_to_delete_vouchers_from_a_closed_month() {
    let fixture = Fixture::new();
    let original_states = fs::read(fixture.path("states.csv")).unwrap();
    let original_journal = fs::read(fixture.path("journal.csv")).unwrap();
    fixture.write("selection.csv", &fixture.preview());
    fixture.write("periods.csv", "month,status\n2025-01,D\n");

    let output = fixture.run(&[
        "ctelim01",
        "eliminar",
        "periods.csv",
        "states.csv",
        "journal.csv",
        "selection.csv",
        "-",
        "CAPTURE",
        "2025-01-31",
        "journal-out.csv",
        "states-out.csv",
        "deletion-log-out.csv",
    ]);
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("accounting month 2025-01 is closed"));
    assert!(!fixture.path("journal-out.csv").exists());
    assert!(!fixture.path("states-out.csv").exists());
    assert!(!fixture.path("deletion-log-out.csv").exists());
    assert_eq!(
        fs::read(fixture.path("states.csv")).unwrap(),
        original_states
    );
    assert_eq!(
        fs::read(fixture.path("journal.csv")).unwrap(),
        original_journal
    );
}

#[test]
fn rejects_a_preview_when_the_voucher_changed_before_deletion() {
    let fixture = Fixture::new();
    let journal = fs::read_to_string(fixture.path("journal.csv"))
        .unwrap()
        .replace("000001,MN,601,D,10.00", "000001,MN,601,D,11.00");
    fixture.write("selection.csv", &fixture.preview());
    fixture.write("journal.csv", &journal);

    let output = fixture.run(&[
        "ctelim01",
        "eliminar",
        "periods.csv",
        "states.csv",
        "journal.csv",
        "selection.csv",
        "-",
        "CAPTURE",
        "2025-01-31",
        "journal-out.csv",
        "states-out.csv",
        "deletion-log-out.csv",
    ]);
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("selection is stale"));
    for output_file in ["journal-out.csv", "states-out.csv", "deletion-log-out.csv"] {
        assert!(!fixture.path(output_file).exists());
    }
}

#[test]
fn refuses_to_delete_a_finalized_voucher_changed_after_finalization() {
    let fixture = Fixture::new();
    fixture.write(
        "accounts.csv",
        "code,name,type\n101,Cash,A\n601,Expense,G\n",
    );
    let finalized = fixture.run(&[
        "comprobantes",
        "finalizar",
        "periods.csv",
        "states.csv",
        "journal.csv",
        "accounts.csv",
        "01",
        "000001",
    ]);
    assert!(
        finalized.status.success(),
        "{}",
        String::from_utf8_lossy(&finalized.stderr)
    );
    fs::write(fixture.path("states.csv"), finalized.stdout).unwrap();
    let preview = fixture.run(&[
        "ctelim01",
        "previsualizar",
        "states.csv",
        "journal.csv",
        "2025",
        "01",
        "finalizado",
        "01",
        "000001",
    ]);
    assert!(preview.status.success());
    fs::write(fixture.path("selection.csv"), preview.stdout).unwrap();
    let journal = fs::read_to_string(fixture.path("journal.csv"))
        .unwrap()
        .replace("000001,MN,601,D,10.00", "000001,MN,601,D,11.00");
    fs::write(fixture.path("journal.csv"), journal).unwrap();

    let output = fixture.run(&[
        "ctelim01",
        "eliminar",
        "periods.csv",
        "states.csv",
        "journal.csv",
        "selection.csv",
        "-",
        "CAPTURE",
        "2025-01-31",
        "journal-out.csv",
        "states-out.csv",
        "deletion-log-out.csv",
    ]);
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("changed since finalization"));
    assert!(!fixture.path("journal-out.csv").exists());
    assert!(!fixture.path("states-out.csv").exists());
    assert!(!fixture.path("deletion-log-out.csv").exists());
}

#[test]
fn refuses_outputs_that_overwrite_an_input() {
    let fixture = Fixture::new();
    fixture.write("selection.csv", &fixture.preview());
    let output = fixture.run(&[
        "ctelim01",
        "eliminar",
        "periods.csv",
        "states.csv",
        "journal.csv",
        "selection.csv",
        "-",
        "CAPTURE",
        "2025-01-31",
        "journal.csv",
        "states-out.csv",
        "deletion-log-out.csv",
    ]);
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("output"));
    assert!(!fixture.path("states-out.csv").exists());
    assert!(!fixture.path("deletion-log-out.csv").exists());
}
