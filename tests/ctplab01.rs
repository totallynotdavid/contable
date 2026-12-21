use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

static NEXT_FIXTURE: AtomicU64 = AtomicU64::new(0);

fn fixture_dir() -> PathBuf {
    let sequence = NEXT_FIXTURE.fetch_add(1, Ordering::Relaxed);
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let directory = std::env::temp_dir().join(format!(
        "contable-ctplab01-{}-{nonce}-{sequence}",
        std::process::id()
    ));
    fs::create_dir(&directory).unwrap();
    directory
}

fn cli(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(args)
        .output()
        .unwrap()
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn assert_success(output: &Output) {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn public_ctplab01_route_initializes_imports_and_queries_the_sunat_chart() {
    let directory = fixture_dir();
    let source = directory.join("source.csv");
    let chart = directory.join("chart.csv");
    let source_data = concat!(
        "code,name,indicator\n",
        "20,Liabilities,2\n",
        "10,Assets,2\n"
    );
    fs::write(&source, source_data).unwrap();

    let initialized = cli(&["ctplab01", "inicializar"]);
    assert_success(&initialized);
    assert_eq!(stdout(&initialized), "code,name,indicator\n");

    let source_path = source.to_str().unwrap();
    let imported = cli(&["ctplab01", "importar", source_path]);
    assert_success(&imported);
    assert_eq!(stdout(&imported), source_data);
    assert_eq!(fs::read_to_string(&source).unwrap(), source_data);
    fs::write(&chart, stdout(&imported)).unwrap();

    let chart_path = chart.to_str().unwrap();
    let sorted = cli(&["ctplab01", "ordenar", chart_path]);
    assert_success(&sorted);
    assert_eq!(
        stdout(&sorted),
        "code,name,indicator\n10,Assets,2\n20,Liabilities,2\n"
    );

    let found = cli(&["ctplab01", "consultar", chart_path, "20"]);
    assert_success(&found);
    assert_eq!(stdout(&found), "code,name,indicator\n20,Liabilities,2\n");
    assert_eq!(fs::read_to_string(&source).unwrap(), source_data);

    fs::remove_dir_all(directory).unwrap();
}
