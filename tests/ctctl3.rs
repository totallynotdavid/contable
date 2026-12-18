use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
    time::{SystemTime, UNIX_EPOCH},
};

struct Fixture {
    dir: PathBuf,
    periods: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let dir = std::env::temp_dir().join(format!(
            "contable-ctctl3-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&dir).unwrap();
        let periods = dir.join("periods.csv");
        Self { dir, periods }
    }

    fn run(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_contable"))
            .args(args)
            .current_dir(&self.dir)
            .output()
            .unwrap()
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

#[test]
fn lists_period_audit_rows_in_month_order_without_snapshot_hashes() {
    let fixture = Fixture::new();
    fs::write(
        &fixture.periods,
        concat!(
            "month,status,date,time,user,type,snapshot_sha256\n",
            "2024-03,P,2024-03-04,10:11:12,alice,PREVIO,\n",
            "2024-02,D,2024-03-03,09:08:07,bob,DEFINITIVO,",
            "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\n",
        ),
    )
    .unwrap();

    let output = fixture.run(&["ctctl3", "listar", "periods.csv"]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        concat!(
            "month,status,date,time,user,type\n",
            "2024-02,D,2024-03-03,09:08:07,bob,DEFINITIVO\n",
            "2024-03,P,2024-03-04,10:11:12,alice,PREVIO\n",
        )
    );
}

#[test]
fn consults_selected_month_with_legacy_period_projection() {
    let fixture = Fixture::new();
    fs::write(&fixture.periods, "month,status\n2024-02,D\n2024-03,P\n").unwrap();

    let output = fixture.run(&["ctctl3", "consultar", "periods.csv", "2024-03"]);
    assert!(output.status.success());
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "month,status,date,time,user,type\n2024-03,P,,,,PREVIO\n"
    );
}
