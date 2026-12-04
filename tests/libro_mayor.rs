use std::{
    fs,
    path::PathBuf,
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

fn available(tool: &str, args: &[&str]) -> bool {
    Command::new(tool)
        .args(args)
        .output()
        .is_ok_and(|result| result.status.success())
}

fn workdir() -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "contable-libro-mayor-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&dir).unwrap();
    dir
}

fn compile(data: &PathBuf, pdf: &PathBuf) -> std::process::Output {
    Command::new("typst")
        .args(["compile", "--root", "/", "--input"])
        .arg(format!("data={}", data.display()))
        .arg(format!(
            "{}/reports/libro-mayor.typ",
            env!("CARGO_MANIFEST_DIR")
        ))
        .arg(pdf)
        .output()
        .unwrap()
}

#[test]
fn renders_grouped_movements_with_totals() {
    if !available("typst", &["--version"]) {
        eprintln!("skipping: typst is not installed");
        return;
    }
    if !available("pdftotext", &["-v"]) {
        eprintln!("skipping: pdftotext is not installed");
        return;
    }
    let dir = workdir();
    let data = dir.join("ledger.csv");
    let pdf = dir.join("ledger.pdf");
    fs::write(
        &data,
        "account,name,currency,date,subjournal,voucher,debit,credit,running_movement\n\
         101,Caja,PEN,2024-03-01,01,1,10.00,0.00,10.00\n\
         101,Caja,PEN,2024-03-02,01,2,0.00,3.50,6.50\n\
         101,Caja,USD,2024-03-01,02,7,0.05,0.00,0.05\n\
         101,Caja,USD,2024-03-02,02,8,0.00,1.00,-0.95\n\
         201,Pasivo,PEN,2024-03-01,01,1,0.00,10.00,-10.00\n\
         201,Pasivo,PEN,2024-03-02,01,2,3.50,0.00,-6.50\n\
         301,Big,PEN,2024-03-01,03,1,92233720368547758.07,0.00,92233720368547758.07\n\
         301,Big,PEN,2024-03-02,03,2,1.00,0.00,92233720368547759.07\n\
         401,Huge,PEN,2024-03-01,04,1,999999999999999999999999999999999999.98,0.00,999999999999999999999999999999999999.98\n\
         401,Huge,PEN,2024-03-02,04,2,0.01,0.00,999999999999999999999999999999999999.99\n\
         501,Ajuste,PEN,2024-03-01,05,1,10.00,0.00,10.00\n\
         501,Ajuste,PEN,2024-03-02,05,2,-10.05,0.00,-0.05\n\
         501,Ajuste,PEN,2024-03-03,05,3,0.00,-1000.00,999.95\n",
    )
    .unwrap();
    let result = compile(&data, &pdf);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let text = Command::new("pdftotext")
        .arg("-layout")
        .arg(&pdf)
        .arg("-")
        .output()
        .unwrap();
    assert!(text.status.success());
    let text = String::from_utf8(text.stdout).unwrap();
    let lines: Vec<String> = text
        .lines()
        .map(|line| line.split_whitespace().collect::<Vec<_>>().join(" "))
        .collect();
    for expected in [
        "Libro mayor",
        "101 Caja (PEN)",
        "2024-03-02 01 2 0.00 3.50 6.50",
        "Total 10.00 3.50 6.50",
        "101 Caja (USD)",
        "Total 0.05 1.00 -0.95",
        "201 Pasivo (PEN)",
        "Total 3.50 10.00 -6.50",
        "301 Big (PEN)",
        "Total 92233720368547759.07 0.00 92233720368547759.07",
        "401 Huge (PEN)",
        "Total 999999999999999999999999999999999999.99 0.00 999999999999999999999999999999999999.99",
        "501 Ajuste (PEN)",
        "Total -0.05 -1000.00 999.95",
    ] {
        assert!(
            lines.iter().any(|line| line == expected),
            "missing line {expected:?} in {text}"
        );
    }
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn rejects_malformed_input() {
    if !available("typst", &["--version"]) {
        eprintln!("skipping: typst is not installed");
        return;
    }
    let dir = workdir();
    let data = dir.join("ledger.csv");
    let pdf = dir.join("ledger.pdf");
    for (name, csv, expected) in [
        (
            "missing column",
            "account,currency,date,subjournal,voucher,debit,credit,running_movement\n\
             101,PEN,2024-03-01,01,1,10.00,0.00,10.00\n",
            "Expected one CSV column named name",
        ),
        (
            "non-numeric amount",
            "account,name,currency,date,subjournal,voucher,debit,credit,running_movement\n\
             101,Caja,PEN,2024-03-01,01,1,abc,0.00,10.00\n",
            "Invalid amount abc",
        ),
        (
            "one-decimal amount",
            "account,name,currency,date,subjournal,voucher,debit,credit,running_movement\n\
             101,Caja,PEN,2024-03-01,01,1,10.0,0.00,10.00\n",
            "Invalid amount 10.0",
        ),
        (
            "conflicting account names",
            "account,name,currency,date,subjournal,voucher,debit,credit,running_movement\n\
             101,Caja,PEN,2024-03-01,01,1,10.00,0.00,10.00\n\
             101,Caja Mayor,PEN,2024-03-02,01,2,0.00,3.50,6.50\n",
            "Conflicting names for account 101",
        ),
        (
            "empty date",
            "account,name,currency,date,subjournal,voucher,debit,credit,running_movement\n\
             101,Caja,PEN,,01,1,10.00,0.00,10.00\n",
            "empty account, name, currency or date",
        ),
    ] {
        fs::write(&data, csv).unwrap();
        let result = compile(&data, &pdf);
        let stderr = String::from_utf8_lossy(&result.stderr);
        assert!(
            !result.status.success() && stderr.contains(expected),
            "case {name}: expected {expected:?} in stderr {stderr}"
        );
    }
    fs::remove_dir_all(dir).unwrap();
}
