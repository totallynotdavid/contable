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
            "contable-consolidation-query-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&dir).unwrap();
        let periods = dir.join("periods.csv");
        fs::write(&periods, "month,status\n2024-02,D\n2024-03,P\n").unwrap();
        Self { dir, periods }
    }

    fn query(&self, month: &str) -> Output {
        Command::new(env!("CARGO_BIN_EXE_contable"))
            .args(["consolidacion", "consultar"])
            .arg(&self.periods)
            .arg(month)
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
fn reports_preview_closed_and_unprocessed_months() {
    let fixture = Fixture::new();
    for (month, expected) in [
        (
            "2024-01",
            "month,status,date,time,user,type\n2024-01,D,,,,DEFINITIVO\n",
        ),
        (
            "2024-03",
            "month,status,date,time,user,type\n2024-03,P,,,,PREVIO\n",
        ),
        (
            "2024-04",
            "month,status,date,time,user,type\n2024-04,,,,,\n",
        ),
    ] {
        let result = fixture.query(month);
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        assert_eq!(String::from_utf8(result.stdout).unwrap(), expected);
    }

    let invalid = fixture.query("2024-13");
    assert!(!invalid.status.success());
    assert!(String::from_utf8_lossy(&invalid.stderr).contains("month must be YYYY-MM"));
}
