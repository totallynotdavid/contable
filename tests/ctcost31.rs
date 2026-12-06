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
        "contable-ctcost31-{}-{}",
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
        concat!(
            "date,subjournal,voucher,status,finalized_hash\n",
            "2024-01-10,00,000001,P,\n",
            "2024-02-10,00,000002,P,\n",
        ),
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
            "2024-01-10,00,000001,MN,60101,H,3.00,010\n",
            "2024-01-10,00,000001,MN,101,D,3.00,\n",
            "2024-01-10,00,000001,MN,101,H,135.00,\n",
            "2024-01-10,00,000001,US,60101,D,10.00,010\n",
            "2024-01-10,00,000001,US,101,H,10.00,\n",
            "2024-02-10,00,000002,MN,60102,H,10.00,010\n",
            "2024-02-10,00,000002,MN,60201,D,40.00,011\n",
            "2024-02-10,00,000002,MN,101,D,10.00,\n",
            "2024-02-10,00,000002,MN,101,H,40.00,\n",
            "2024-02-10,00,000002,US,60201,D,5.00,011\n",
            "2024-02-10,00,000002,US,101,H,5.00,\n",
        ),
    )
    .unwrap();
    fs::write(
        &fixture.rates,
        concat!(
            "date,currency,buy,sell\n",
            "2024-01-01,US,3.70,3.80\n",
            "2024-01-31,US,3.70,3.80\n",
            "2024-02-01,US,3.70,3.80\n",
            "2024-02-29,US,3.70,3.80\n",
        ),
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

    for voucher in ["000001", "000002"] {
        let finalized = Command::new(env!("CARGO_BIN_EXE_contable"))
            .args(["comprobantes", "finalizar"])
            .arg(&fixture.periods)
            .arg(&fixture.states)
            .arg(&fixture.journal)
            .arg(&fixture.accounts)
            .args(["00", voucher])
            .arg(&fixture.centers)
            .output()
            .unwrap();
        assert!(
            finalized.status.success(),
            "{}",
            String::from_utf8_lossy(&finalized.stderr)
        );
        fs::write(&fixture.states, finalized.stdout).unwrap();
    }

    for month in ["2024-01", "2024-02"] {
        let consolidated = Command::new(env!("CARGO_BIN_EXE_contable"))
            .args(["consolidacion", "previo"])
            .arg(&fixture.periods)
            .arg(&fixture.states)
            .arg(&fixture.journal)
            .arg(&fixture.accounts)
            .arg(&fixture.rates)
            .arg(month)
            .arg(&fixture.centers)
            .output()
            .unwrap();
        assert!(
            consolidated.status.success(),
            "{}",
            String::from_utf8_lossy(&consolidated.stderr)
        );
        fs::write(&fixture.periods, consolidated.stdout).unwrap();
    }
    fixture
}

fn emit(fixture: &Fixture, currency: &str, start: &str, end: &str, paginate: &str) -> Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ctcost31"])
        .arg(&fixture.periods)
        .arg(&fixture.states)
        .arg(&fixture.journal)
        .arg(&fixture.accounts)
        .arg(&fixture.rates)
        .arg(&fixture.formats)
        .arg(&fixture.centers)
        .args(["2024-02", currency, start, end, paginate])
        .output()
        .unwrap()
}

fn compile_report(fixture: &Fixture, data: &Path, pdf: &Path, currency: &str) -> Output {
    Command::new("typst")
        .args(["compile", "--root", "/", "--input"])
        .arg(format!("data={}", data.display()))
        .arg("--input")
        .arg("month=2024-02")
        .arg("--input")
        .arg(format!("currency={currency}"))
        .arg("--input")
        .arg("center-start=010")
        .arg("--input")
        .arg("center-end=011")
        .arg("--input")
        .arg("paginate=S")
        .arg(format!(
            "{}/reports/ctcost31.typ",
            env!("CARGO_MANIFEST_DIR")
        ))
        .arg(pdf)
        .current_dir(&fixture.dir)
        .output()
        .unwrap()
}

#[test]
fn compares_monthly_currency_totals_by_center_and_table_12_rubric() {
    let fixture = fixture();
    let output = emit(&fixture, "MN", "010", "011", "S");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let csv = String::from_utf8(output.stdout).unwrap();
    assert_eq!(
        csv,
        concat!(
            "year,currency,scope,cost_center,cost_center_name,rubric,rubric_name,2024-01_debit,2024-01_credit,2024-02_debit,2024-02_credit\n",
            "2024,MN,partial,010,Administración,5100,Materiales de oficina,50.00,3.00,0.00,10.00\n",
            "2024,MN,partial,011,Operaciones,5200,Servicios,60.00,0.00,40.00,0.00\n",
        )
    );

    let workpaper = fixture.dir.join("workpaper.csv");
    fs::write(&workpaper, csv).unwrap();
    if Command::new("typst")
        .arg("--version")
        .output()
        .is_ok_and(|result| result.status.success())
    {
        let pdf = fixture.dir.join("ctcost31.pdf");
        let report = compile_report(&fixture, &workpaper, &pdf, "MN");
        assert!(
            report.status.success(),
            "{}",
            String::from_utf8_lossy(&report.stderr)
        );
        assert!(fs::metadata(pdf).unwrap().len() > 0);
    }
}

#[test]
fn selects_us_values_and_rejects_reversed_centers_or_unknown_pagination() {
    let fixture = fixture();
    let output = emit(&fixture, "US", "010", "011", "N");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        concat!(
            "year,currency,scope,cost_center,cost_center_name,rubric,rubric_name,2024-01_debit,2024-01_credit,2024-02_debit,2024-02_credit\n",
            "2024,US,partial,010,Administración,5100,Materiales de oficina,10.00,0.00,0.00,0.00\n",
            "2024,US,partial,011,Operaciones,5200,Servicios,0.00,0.00,5.00,0.00\n",
        )
    );

    let reversed = emit(&fixture, "MN", "011", "010", "N");
    assert!(!reversed.status.success());
    assert_eq!(
        String::from_utf8_lossy(&reversed.stderr).trim(),
        "contable: cost center start must not be greater than end"
    );
    let invalid_pagination = emit(&fixture, "MN", "010", "011", "yes");
    assert!(!invalid_pagination.status.success());
    assert_eq!(
        String::from_utf8_lossy(&invalid_pagination.stderr).trim(),
        "contable: paginate-by-center must be S or N"
    );
}
