use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    sync::atomic::{AtomicUsize, Ordering},
};

static NEXT_FIXTURE_ID: AtomicUsize = AtomicUsize::new(0);

struct Fixture(PathBuf);

impl Fixture {
    fn new() -> Self {
        let directory = loop {
            let id = NEXT_FIXTURE_ID.fetch_add(1, Ordering::Relaxed);
            let path =
                std::env::temp_dir().join(format!("contable-ctind01-{}-{id}", std::process::id()));
            match fs::create_dir(&path) {
                Ok(()) => break path,
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(error) => panic!("create CTIND01 fixture: {error}"),
            }
        };
        Self(directory)
    }

    fn path(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }

    fn run(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_contable"))
            .args(["ctind01"])
            .args(args)
            .output()
            .unwrap()
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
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

fn legacy_csv() -> &'static str {
    concat!(
        "ICUENTA,IMNSALACT,IMNDEBE,IMNHABER,IMNSALANT,IMNNETO,IFACTAJ,IMES,",
        "IMNAJCONT,IMNAJCONTJ,IUSER,IFECREG,IMNVALACAJ,ITIPCTA,_deleted\n",
        "201,108.00,10.00,2.00,100.00,8.00,1.2345678,202401,25.33,25.00,",
        "SIST,20240229,133.33,N,false\n",
        "101,90.00,0.00,10.00,100.00,-10.00,0.9876543,202401,-9.88,-9.00,",
        "OPER,20240131,98.77,B,false\n",
        "301,0,0,0,0,0,0,202401,0,0,,20240131,0,F,true\n",
    )
}

fn write_output(path: &Path, output: &Output) {
    assert_success(output);
    fs::write(path, &output.stdout).unwrap();
}

#[test]
fn ctind01_imports_queries_modifies_and_deletes_adjusted_account_months() {
    let fixture = Fixture::new();
    let legacy = fixture.path("legacy.csv");
    let native = fixture.path("adjusted-accounts.csv");
    fs::write(&legacy, legacy_csv()).unwrap();
    let legacy_before = fs::read(&legacy).unwrap();

    let created = fixture.run(&["crear"]);
    assert_success(&created);
    assert_eq!(
        String::from_utf8(created.stdout).unwrap(),
        concat!(
            "account_type,account,month,prior_balance,debit,credit,current_balance,net,",
            "adjustment_factor,adjusted_value,calculated_variation,approved_variation,",
            "last_user,last_date\n"
        )
    );

    let imported = fixture.run(&["importar", legacy.to_str().unwrap()]);
    write_output(&native, &imported);
    let listed = fixture.run(&["listar", native.to_str().unwrap()]);
    assert_success(&listed);
    assert_eq!(
        String::from_utf8(listed.stdout).unwrap(),
        concat!(
            "account_type,account,month,prior_balance,debit,credit,current_balance,net,",
            "adjustment_factor,adjusted_value,calculated_variation,approved_variation,",
            "last_user,last_date\n",
            "B,101,202401,100.00,0.00,10.00,90.00,-10.00,0.9876543,98.77,-9.88,-9.00,",
            "OPER,2024-01-31\n",
            "N,201,202401,100.00,10.00,2.00,108.00,8.00,1.2345678,133.33,25.33,25.00,",
            "SIST,2024-02-29\n"
        )
    );

    let selected = fixture.run(&["consultar", native.to_str().unwrap(), "N", "201", "202401"]);
    assert_success(&selected);
    assert!(
        String::from_utf8(selected.stdout)
            .unwrap()
            .contains("N,201,202401,100.00,10.00,2.00,108.00")
    );

    let modified = fixture.run(&[
        "modificar",
        native.to_str().unwrap(),
        "N",
        "201",
        "202401",
        "26.50",
        "USER1",
    ]);
    write_output(&native, &modified);
    let modified_csv = fs::read_to_string(&native).unwrap();
    assert!(modified_csv.contains(",25.33,26.50,USER1,"));
    let modified_date = modified_csv
        .lines()
        .nth(2)
        .unwrap()
        .rsplit(',')
        .next()
        .unwrap();
    assert_eq!(modified_date.len(), 10);
    assert_eq!(modified_date.as_bytes()[4], b'-');
    assert_eq!(modified_date.as_bytes()[7], b'-');

    let deleted = fixture.run(&["eliminar", native.to_str().unwrap(), "B", "101", "202401"]);
    write_output(&native, &deleted);
    let remaining = fixture.run(&["listar", native.to_str().unwrap()]);
    assert_success(&remaining);
    assert_eq!(
        String::from_utf8(remaining.stdout).unwrap().lines().count(),
        2
    );
    assert_eq!(fs::read(&legacy).unwrap(), legacy_before);
}

#[test]
fn ctind01_rejects_invalid_months_duplicate_keys_and_overwidth_amounts() {
    let fixture = Fixture::new();
    let native = fixture.path("adjusted-accounts.csv");
    fs::write(
        &native,
        concat!(
            "account_type,account,month,prior_balance,debit,credit,current_balance,net,",
            "adjustment_factor,adjusted_value,calculated_variation,approved_variation,",
            "last_user,last_date\n",
            "B,101,202413,0.00,0.00,0.00,0.00,0.00,0.0000000,0.00,0.00,0.00,,\n"
        ),
    )
    .unwrap();
    let invalid_month = fixture.run(&["listar", native.to_str().unwrap()]);
    assert_failure(&invalid_month, "month must use YYYYMM");

    fs::write(
        &native,
        concat!(
            "account_type,account,month,prior_balance,debit,credit,current_balance,net,",
            "adjustment_factor,adjusted_value,calculated_variation,approved_variation,",
            "last_user,last_date\n",
            "B,101,202401,1000000000000.00,0,0,0,0,0,0,0,0,,\n"
        ),
    )
    .unwrap();
    let overwidth = fixture.run(&["listar", native.to_str().unwrap()]);
    assert_failure(&overwidth, "numeric field exceeds its legacy width");

    fs::write(
        &native,
        concat!(
            "account_type,account,month,prior_balance,debit,credit,current_balance,net,",
            "adjustment_factor,adjusted_value,calculated_variation,approved_variation,",
            "last_user,last_date\n",
            "B,101,202401,0.00,0.00,0.00,0.00,0.00,0.0000000,0.00,0.00,0.00,,\n"
        ),
    )
    .unwrap();
    let empty_user = fixture.run(&[
        "modificar",
        native.to_str().unwrap(),
        "B",
        "101",
        "202401",
        "0.00",
        "",
    ]);
    assert_failure(&empty_user, "audit user must not be empty");

    let legacy = fixture.path("duplicate.csv");
    let mut duplicate = legacy_csv().to_owned();
    let first = duplicate.lines().nth(1).unwrap().to_owned();
    duplicate.push_str(&first);
    duplicate.push('\n');
    fs::write(&legacy, duplicate).unwrap();
    let duplicate = fixture.run(&["importar", legacy.to_str().unwrap()]);
    assert_failure(&duplicate, "duplicate adjusted-account month");
}
