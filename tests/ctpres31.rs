use std::{
    fs,
    process::{Command, Output},
    time::{SystemTime, UNIX_EPOCH},
};

fn temp_dir() -> std::path::PathBuf {
    let path = std::env::temp_dir().join(format!(
        "contable-ctpres31-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&path).unwrap();
    path
}

fn cli(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(args)
        .output()
        .unwrap()
}

fn run_import(
    budget: &std::path::Path,
    input: &std::path::Path,
    accounts: &std::path::Path,
    centers: &std::path::Path,
    policy: &str,
) -> Output {
    cli(&[
        "ctpres31",
        "importar",
        budget.to_str().unwrap(),
        input.to_str().unwrap(),
        accounts.to_str().unwrap(),
        centers.to_str().unwrap(),
        policy,
    ])
}

#[test]
fn sql_budget_menu_name_uses_csv_overwrite_and_new_only_imports() {
    let dir = temp_dir();
    let budget = dir.join("budget.csv");
    let input = dir.join("input.csv");
    let accounts = dir.join("accounts.csv");
    let centers = dir.join("centers.csv");
    let initialized = cli(&["ctpres31", "inicializar"]);
    assert!(initialized.status.success());
    fs::write(&budget, initialized.stdout).unwrap();
    fs::write(
        &accounts,
        concat!(
            "code,type,requires_cost_center,income_function_format,income_nature_format,",
            "alternate_income_function_format,alternate_income_nature_format\n",
            "6001,,false,,13,,\n"
        ),
    )
    .unwrap();
    fs::write(&centers, "code,name\n").unwrap();
    fs::write(
        &input,
        concat!(
            "period,currency,basis,cost_center,statement,account,amount\n",
            "2025-01,MN,income,,13,6001,100.00\n"
        ),
    )
    .unwrap();

    let first = run_import(&budget, &input, &accounts, &centers, "new-only");
    assert!(
        first.status.success(),
        "{}",
        String::from_utf8_lossy(&first.stderr)
    );
    fs::write(&budget, first.stdout).unwrap();

    fs::write(
        &input,
        concat!(
            "period,currency,basis,cost_center,statement,account,amount\n",
            "2025-01,MN,income,,13,6001,200.00\n"
        ),
    )
    .unwrap();
    let unchanged = run_import(&budget, &input, &accounts, &centers, "new-only");
    assert!(
        unchanged.status.success(),
        "{}",
        String::from_utf8_lossy(&unchanged.stderr)
    );
    assert_eq!(
        String::from_utf8(unchanged.stdout.clone()).unwrap(),
        "period,currency,basis,cost_center,statement,account,amount\n2025-01,MN,income,,13,6001,100.00\n"
    );

    let replaced = run_import(&budget, &input, &accounts, &centers, "overwrite");
    assert!(
        replaced.status.success(),
        "{}",
        String::from_utf8_lossy(&replaced.stderr)
    );
    assert_eq!(
        String::from_utf8(replaced.stdout).unwrap(),
        "period,currency,basis,cost_center,statement,account,amount\n2025-01,MN,income,,13,6001,200.00\n"
    );

    let invalid_command = cli(&["ctpres31", "invalid"]);
    assert!(!invalid_command.status.success());
    assert!(String::from_utf8_lossy(&invalid_command.stderr).contains("contable ctpres31"));
    fs::remove_dir_all(dir).unwrap();
}
