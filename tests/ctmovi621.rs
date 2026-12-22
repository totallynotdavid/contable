use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
    sync::atomic::{AtomicUsize, Ordering},
};

static NEXT_FIXTURE_ID: AtomicUsize = AtomicUsize::new(0);

struct Fixture(PathBuf);

impl Fixture {
    fn new() -> Self {
        let directory = loop {
            let id = NEXT_FIXTURE_ID.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir()
                .join(format!("contable-ctmovi621-{}-{id}", std::process::id()));
            match fs::create_dir(&path) {
                Ok(()) => break path,
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(error) => panic!("create CTMOVI621 fixture directory: {error}"),
            }
        };
        Self(directory)
    }

    fn table(&self) -> PathBuf {
        self.0.join("CTTABL.csv")
    }

    fn accounts(&self) -> PathBuf {
        self.0.join("PCTA.csv")
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn cli(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(args)
        .output()
        .expect("run Contable CLI")
}

fn successful(output: Output) -> String {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).expect("CLI output is UTF-8")
}

fn write_accounts(path: &PathBuf) {
    fs::write(
        path,
        "code,name,type\n101,Cash,A\n201,Receivables,A\n401,Sales revenue,I\n",
    )
    .unwrap();
}

#[test]
fn ctmovi621_lists_and_configures_the_three_recovered_table_56_accounts() {
    let fixture = Fixture::new();
    let table = fixture.table();
    let accounts = fixture.accounts();
    write_accounts(&accounts);
    let original = concat!(
        "_deleted,TCOD,TCLAVE,TDESCRI,TDATE,THORA,EXTRA\n",
        "false,56,VEN01,\"         101           Cuentas por Cobrar Soles\",2025-01-01,00:00:00,keep-mn\n",
        "true,56,VEN02,\"         201           Cuentas por Cobrar Dolares\",2025-01-01,00:00:00,deleted-us\n",
        "false,56,OTRA,Unrelated,2025-01-01,00:00:00,keep-other\n",
        "false,00,56,General table 56,2025-01-01,00:00:00,keep-header\n",
    );
    fs::write(&table, original).unwrap();

    assert_eq!(
        successful(cli(&[
            "ctmovi621",
            "listar",
            table.to_str().unwrap(),
            accounts.to_str().unwrap(),
        ])),
        concat!(
            "key,role,account,account_name,parity\n",
            "VEN01,receivable_mn,101,Cash,partial\n",
            "VEN02,receivable_us,,,partial\n",
            "VEN03,sales_income,,,partial\n",
        )
    );

    let updated = successful(cli(&[
        "ctmovi621",
        "configurar",
        table.to_str().unwrap(),
        accounts.to_str().unwrap(),
        "22/12/2026",
        "01:45:",
        "101",
        "201",
        "401",
    ]));
    assert_eq!(fs::read_to_string(&table).unwrap(), original);

    let mut reader = csv::Reader::from_reader(updated.as_bytes());
    let headers = reader.headers().unwrap().clone();
    let deleted = headers.iter().position(|name| name == "_deleted").unwrap();
    let code = headers.iter().position(|name| name == "TCOD").unwrap();
    let key = headers.iter().position(|name| name == "TCLAVE").unwrap();
    let description = headers.iter().position(|name| name == "TDESCRI").unwrap();
    let date = headers.iter().position(|name| name == "TDATE").unwrap();
    let time = headers.iter().position(|name| name == "THORA").unwrap();
    let extra = headers.iter().position(|name| name == "EXTRA").unwrap();
    let rows = reader.records().collect::<Result<Vec<_>, _>>().unwrap();
    let active_settings: Vec<_> = rows
        .iter()
        .filter(|row| row.get(code) == Some("56") && row.get(deleted) == Some("false"))
        .collect();
    assert_eq!(active_settings.len(), 4);
    for (setting_key, account, label) in [
        ("VEN01", "101", "Cuentas por Cobrar Soles"),
        ("VEN02", "201", "Cuentas por Cobrar Dolares"),
        ("VEN03", "401", "Cuenta de Ingresos Ventas"),
    ] {
        let row = active_settings
            .iter()
            .find(|row| row.get(key) == Some(setting_key))
            .unwrap();
        assert_eq!(
            row.get(description).unwrap(),
            format!("         {account:<14}{label}")
        );
        assert_eq!(row.get(date).unwrap(), "22/12/2026");
        assert_eq!(row.get(time).unwrap(), "01:45:");
    }
    assert_eq!(
        active_settings
            .iter()
            .find(|row| row.get(key) == Some("VEN01"))
            .unwrap()
            .get(extra)
            .unwrap(),
        "keep-mn"
    );
    assert_eq!(
        rows.iter()
            .find(|row| row.get(key) == Some("VEN02") && row.get(deleted) == Some("true"))
            .unwrap()
            .get(extra)
            .unwrap(),
        "deleted-us"
    );
    assert!(
        rows.iter()
            .any(|row| row.get(key) == Some("OTRA") && row.get(extra) == Some("keep-other"))
    );
    assert!(
        rows.iter()
            .any(|row| row.get(code) == Some("00") && row.get(extra) == Some("keep-header"))
    );
}

#[test]
fn ctmovi621_defaults_audit_values_to_the_local_save_time() {
    let fixture = Fixture::new();
    let table = fixture.table();
    let accounts = fixture.accounts();
    write_accounts(&accounts);
    let original = concat!(
        "_deleted,TCOD,TCLAVE,TDESCRI,TDATE,THORA\n",
        "false,56,VEN01,Old MN,2025-01-01,00:00:00\n",
    );
    fs::write(&table, original).unwrap();
    let before = time::OffsetDateTime::now_local().unwrap();

    let updated = successful(cli(&[
        "ctmovi621",
        "configurar",
        table.to_str().unwrap(),
        accounts.to_str().unwrap(),
        "101",
        "201",
        "401",
    ]));
    let after = time::OffsetDateTime::now_local().unwrap();
    assert_eq!(fs::read_to_string(&table).unwrap(), original);

    let date_format =
        time::format_description::parse_borrowed::<3>("[day]/[month]/[year]").unwrap();
    let audit_values = |stamp: time::OffsetDateTime| {
        let date = stamp.date().format(&date_format).unwrap();
        let clock = stamp.time();
        let hour = match clock.hour() % 12 {
            0 => 12,
            hour => hour,
        };
        (date, format!("{hour:02}:{:02}:", clock.minute()))
    };
    let before_values = audit_values(before);
    let after_values = audit_values(after);
    let mut reader = csv::Reader::from_reader(updated.as_bytes());
    let headers = reader.headers().unwrap().clone();
    let code = headers.iter().position(|name| name == "TCOD").unwrap();
    let key = headers.iter().position(|name| name == "TCLAVE").unwrap();
    let date = headers.iter().position(|name| name == "TDATE").unwrap();
    let time = headers.iter().position(|name| name == "THORA").unwrap();
    let rows = reader.records().collect::<Result<Vec<_>, _>>().unwrap();
    let mut saved_at: Option<(String, String)> = None;
    for setting in ["VEN01", "VEN02", "VEN03"] {
        let row = rows
            .iter()
            .find(|row| row.get(code) == Some("56") && row.get(key) == Some(setting))
            .unwrap();
        let saved_date = row.get(date).unwrap().to_owned();
        time::Date::parse(&saved_date, &date_format).unwrap();
        let saved_clock = row.get(time).unwrap();
        let clock_fields = saved_clock.split(':').collect::<Vec<_>>();
        assert_eq!(clock_fields.len(), 3);
        let hour = clock_fields[0].parse::<u8>().unwrap();
        let minute = clock_fields[1].parse::<u8>().unwrap();
        assert_eq!(clock_fields[2], "");
        assert!((1..=12).contains(&hour));
        assert!(minute <= 59);
        let saved_values = (saved_date, saved_clock.to_owned());
        if let Some(values) = saved_at.as_ref() {
            assert_eq!(&saved_values, values);
        } else {
            saved_at = Some(saved_values);
        }
    }
    let saved_at = saved_at.unwrap();
    assert!(saved_at == before_values || saved_at == after_values);
}

#[test]
fn ctmovi621_rejects_invalid_inputs_and_duplicate_settings_without_output() {
    let fixture = Fixture::new();
    let table = fixture.table();
    let accounts = fixture.accounts();
    write_accounts(&accounts);
    let original = concat!(
        "_deleted,TCOD,TCLAVE,TDESCRI,TDATE,THORA\n",
        "false,56,VEN01,\"         101           Cuentas por Cobrar Soles\",2025-01-01,00:00:00\n",
        "false,56,VEN01,Duplicate,2025-01-01,00:00:00\n",
    );
    fs::write(&table, original).unwrap();

    let invalid_audit = cli(&[
        "ctmovi621",
        "configurar",
        table.to_str().unwrap(),
        accounts.to_str().unwrap(),
        "31/02/2026",
        "01:61:",
        "101",
        "201",
        "401",
    ]);
    assert!(!invalid_audit.status.success());
    assert!(
        String::from_utf8_lossy(&invalid_audit.stderr)
            .contains("CTMOVI621 audit date must be a valid calendar date")
    );
    assert!(invalid_audit.stdout.is_empty());
    assert_eq!(fs::read_to_string(&table).unwrap(), original);

    let invalid_time = cli(&[
        "ctmovi621",
        "configurar",
        table.to_str().unwrap(),
        accounts.to_str().unwrap(),
        "22/12/2026",
        "13:45:",
        "101",
        "201",
        "401",
    ]);
    assert!(!invalid_time.status.success());
    assert!(
        String::from_utf8_lossy(&invalid_time.stderr)
            .contains("CTMOVI621 audit time must use a valid 12-hour clock value")
    );
    assert!(invalid_time.stdout.is_empty());
    assert_eq!(fs::read_to_string(&table).unwrap(), original);

    let duplicate = cli(&[
        "ctmovi621",
        "configurar",
        table.to_str().unwrap(),
        accounts.to_str().unwrap(),
        "22/12/2026",
        "01:45:",
        "101",
        "201",
        "401",
    ]);
    assert!(!duplicate.status.success());
    assert!(
        String::from_utf8_lossy(&duplicate.stderr)
            .contains("duplicate active Table 56 setting VEN01")
    );
    assert!(duplicate.stdout.is_empty());
    assert_eq!(fs::read_to_string(&table).unwrap(), original);

    let unique = concat!(
        "_deleted,TCOD,TCLAVE,TDESCRI,TDATE,THORA\n",
        "false,56,VEN01,\"         101           Cuentas por Cobrar Soles\",2025-01-01,00:00:00\n",
    );
    fs::write(&table, unique).unwrap();
    let missing = cli(&[
        "ctmovi621",
        "configurar",
        table.to_str().unwrap(),
        accounts.to_str().unwrap(),
        "22/12/2026",
        "01:45:",
        "101",
        "201",
        "999",
    ]);
    assert!(!missing.status.success());
    assert!(
        String::from_utf8_lossy(&missing.stderr)
            .contains("CTMOVI621 account 999 is not in the chart")
    );
    assert!(missing.stdout.is_empty());
    assert_eq!(fs::read_to_string(&table).unwrap(), unique);
}
