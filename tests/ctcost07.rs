use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    time::{SystemTime, UNIX_EPOCH},
};

struct Fixture {
    dir: PathBuf,
    periods: PathBuf,
    states: PathBuf,
    journal: PathBuf,
    accounts: PathBuf,
    rates: PathBuf,
    formats: PathBuf,
    centers: PathBuf,
}

fn fixture() -> Fixture {
    let dir = std::env::temp_dir().join(format!(
        "contable-ctcost07-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&dir).unwrap();
    let fixture = Fixture {
        periods: dir.join("periods.csv"),
        states: dir.join("states.csv"),
        journal: dir.join("journal.csv"),
        accounts: dir.join("accounts.csv"),
        rates: dir.join("rates.csv"),
        formats: dir.join("formats.csv"),
        centers: dir.join("centers.csv"),
        dir,
    };
    fs::write(&fixture.periods, "month,status\n").unwrap();
    fs::write(
        &fixture.states,
        "date,subjournal,voucher,status,finalized_hash\n2024-01-10,00,000001,P,\n",
    )
    .unwrap();
    fs::write(
        &fixture.accounts,
        concat!(
            "code,name,type,cost_format,requires_cost_center\n",
            "101,Caja,A,,false\n",
            "60101,Papelería,G,5100,true\n",
            "60102,Materiales,G,5100,true\n",
            "60201,Servicios,G,5200,true\n",
            "60301,Viajes,G,5300,true\n",
        ),
    )
    .unwrap();
    fs::write(
        &fixture.journal,
        concat!(
            "date,subjournal,voucher,currency,account,side,amount,cost_center\n",
            "2024-01-10,00,000001,MN,60101,D,30.00,010\n",
            "2024-01-10,00,000001,MN,60102,D,20.00,010\n",
            "2024-01-10,00,000001,MN,60201,D,60.00,011\n",
            "2024-01-10,00,000001,MN,60301,D,25.00,020\n",
            "2024-01-10,00,000001,MN,101,H,135.00,\n",
            "2024-01-10,00,000001,US,60101,D,10.00,010\n",
            "2024-01-10,00,000001,US,60201,D,20.00,011\n",
            "2024-01-10,00,000001,US,101,H,30.00,\n",
        ),
    )
    .unwrap();
    fs::write(
        &fixture.rates,
        "date,currency,buy,sell\n2024-01-01,US,3.70,3.80\n2024-01-31,US,3.70,3.80\n",
    )
    .unwrap();
    fs::write(
        &fixture.formats,
        concat!(
            "table,code,name\n",
            "12,5100,Materiales de oficina\n",
            "12,5200,Servicios\n",
            "12,5300,Viajes\n",
            "13,5100,Other table\n",
        ),
    )
    .unwrap();
    fs::write(
        &fixture.centers,
        concat!(
            "code,name\n",
            "010,Administración\n",
            "011,Operaciones\n",
            "020,Fuera de rango\n",
        ),
    )
    .unwrap();

    let finalized = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["comprobantes", "finalizar"])
        .arg(&fixture.periods)
        .arg(&fixture.states)
        .arg(&fixture.journal)
        .arg(&fixture.accounts)
        .args(["00", "000001"])
        .arg(&fixture.centers)
        .output()
        .unwrap();
    assert!(
        finalized.status.success(),
        "{}",
        String::from_utf8_lossy(&finalized.stderr)
    );
    fs::write(&fixture.states, finalized.stdout).unwrap();

    let consolidated = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["consolidacion", "previo"])
        .arg(&fixture.periods)
        .arg(&fixture.states)
        .arg(&fixture.journal)
        .arg(&fixture.accounts)
        .arg(&fixture.rates)
        .arg("2024-01")
        .arg(&fixture.centers)
        .output()
        .unwrap();
    assert!(
        consolidated.status.success(),
        "{}",
        String::from_utf8_lossy(&consolidated.stderr)
    );
    fs::write(&fixture.periods, consolidated.stdout).unwrap();
    fixture
}

fn emit(fixture: &Fixture, currency: &str, start: &str, end: &str) -> Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ctcost07"])
        .arg(&fixture.periods)
        .arg(&fixture.states)
        .arg(&fixture.journal)
        .arg(&fixture.accounts)
        .arg(&fixture.rates)
        .arg(&fixture.formats)
        .arg(&fixture.centers)
        .args(["2024-01", currency, start, end])
        .output()
        .unwrap()
}

fn compile_report(fixture: &Fixture, data: &Path, pdf: &Path) -> Output {
    Command::new("typst")
        .args(["compile", "--root", "/", "--input"])
        .arg(format!("data={}", data.display()))
        .arg("--input")
        .arg("month=2024-01")
        .arg("--input")
        .arg("currency=MN")
        .arg("--input")
        .arg("center-start=010")
        .arg("--input")
        .arg("center-end=011")
        .arg(format!(
            "{}/reports/ctcost07.typ",
            env!("CARGO_MANIFEST_DIR")
        ))
        .arg(pdf)
        .current_dir(&fixture.dir)
        .output()
        .unwrap()
}

#[test]
fn groups_selected_month_and_currency_by_cost_center_and_table_12_rubric() {
    let fixture = fixture();
    let output = emit(&fixture, "MN", "010", "011");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let csv = String::from_utf8(output.stdout).unwrap();
    assert_eq!(
        csv,
        concat!(
            "month,currency,cost_center,cost_center_name,rubric,rubric_name,debit,credit\n",
            "2024-01,MN,010,Administración,5100,Materiales de oficina,50.00,0.00\n",
            "2024-01,MN,011,Operaciones,5200,Servicios,60.00,0.00\n",
        )
    );

    let workpaper = fixture.dir.join("workpaper.csv");
    fs::write(&workpaper, csv).unwrap();
    let pdf = fixture.dir.join("ctcost07.pdf");
    if Command::new("typst")
        .arg("--version")
        .output()
        .is_ok_and(|result| result.status.success())
    {
        let report = compile_report(&fixture, &workpaper, &pdf);
        assert!(
            report.status.success(),
            "{}",
            String::from_utf8_lossy(&report.stderr)
        );
        assert!(fs::metadata(pdf).unwrap().len() > 0);
    }
}

#[test]
fn selects_us_activity_and_rejects_a_reversed_center_range() {
    let fixture = fixture();
    let output = emit(&fixture, "US", "010", "011");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        concat!(
            "month,currency,cost_center,cost_center_name,rubric,rubric_name,debit,credit\n",
            "2024-01,US,010,Administración,5100,Materiales de oficina,10.00,0.00\n",
            "2024-01,US,011,Operaciones,5200,Servicios,20.00,0.00\n",
        )
    );
    let reversed = emit(&fixture, "MN", "011", "010");
    assert!(!reversed.status.success());
    assert_eq!(
        String::from_utf8_lossy(&reversed.stderr).trim(),
        "contable: cost center start must not be greater than end"
    );

    let trailing = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args([
            "ctcost07",
            "periods.csv",
            "states.csv",
            "journal.csv",
            "accounts.csv",
            "rates.csv",
            "formats.csv",
            "centers.csv",
            "2024-01",
            "MN",
            "010",
            "011",
            "extra",
            "-",
            "-",
        ])
        .output()
        .unwrap();
    assert!(!trailing.status.success());
    assert_eq!(
        String::from_utf8_lossy(&trailing.stderr).trim(),
        "contable: extra reference arguments require --references"
    );
}
