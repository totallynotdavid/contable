use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    sync::atomic::{AtomicUsize, Ordering},
};

static NEXT_FIXTURE_ID: AtomicUsize = AtomicUsize::new(0);

struct Fixture {
    dir: PathBuf,
    periods: PathBuf,
    states: PathBuf,
    journal: PathBuf,
    accounts: PathBuf,
    formats: PathBuf,
    rates: PathBuf,
    centers: PathBuf,
}

fn fixture() -> Fixture {
    let dir = loop {
        let id = NEXT_FIXTURE_ID.fetch_add(1, Ordering::Relaxed);
        let path =
            std::env::temp_dir().join(format!("contable-ctcost08-{}-{id}", std::process::id()));
        match fs::create_dir(&path) {
            Ok(()) => break path,
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => panic!("create CTCOST08 fixture directory: {error}"),
        }
    };
    let fixture = Fixture {
        periods: dir.join("periods.csv"),
        states: dir.join("states.csv"),
        journal: dir.join("journal.csv"),
        accounts: dir.join("accounts.csv"),
        formats: dir.join("formats.csv"),
        rates: dir.join("rates.csv"),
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
            "60,Gastos,X,,false\n",
            "60101,Sueldos,G,1201,true\n",
            "60102,Beneficios,G,1201,true\n",
            "60201,Viajes,G,1202,true\n",
            "60301,Otros gastos,G,1202,true\n",
        ),
    )
    .unwrap();
    fs::write(
        &fixture.journal,
        concat!(
            "date,subjournal,voucher,currency,account,side,amount,cost_center\n",
            "2024-01-10,00,000001,MN,60101,D,75.00,010\n",
            "2024-01-10,00,000001,MN,60101,H,5.00,010\n",
            "2024-01-10,00,000001,MN,60102,D,25.00,010\n",
            "2024-01-10,00,000001,MN,60201,D,30.00,020\n",
            "2024-01-10,00,000001,MN,60301,D,40.00,005\n",
            "2024-01-10,00,000001,MN,101,H,165.00,\n",
            "2024-01-10,00,000001,US,60101,D,10.00,010\n",
            "2024-01-10,00,000001,US,60201,D,20.00,020\n",
            "2024-01-10,00,000001,US,101,H,30.00,\n",
            "2024-02-10,00,000002,MN,60101,D,99.00,010\n",
            "2024-02-10,00,000002,MN,101,H,99.00,\n",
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
            "12,1201,Personal\n",
            "12,1202,Movilidad\n",
            "13,1201,Otra tabla\n",
        ),
    )
    .unwrap();
    fs::write(
        &fixture.centers,
        concat!(
            "code,name\n",
            "005,Fuera de rango\n",
            "010,Administración\n",
            "020,Operaciones\n",
            "030,Fuera de rango\n",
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

fn emit(fixture: &Fixture, month: &str, currency: &str, subtotal_by: &str) -> Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["costos", "centro-rubro-cuenta"])
        .arg(&fixture.periods)
        .arg(&fixture.states)
        .arg(&fixture.journal)
        .arg(&fixture.accounts)
        .arg(&fixture.formats)
        .arg(&fixture.rates)
        .args([month, currency])
        .arg(&fixture.centers)
        .args(["010", "020", subtotal_by])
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
        .arg("center-end=020")
        .arg("--input")
        .arg("subtotal-by=rubro")
        .arg(format!(
            "{}/reports/ctcost08.typ",
            env!("CARGO_MANIFEST_DIR")
        ))
        .arg(pdf)
        .current_dir(&fixture.dir)
        .output()
        .unwrap()
}

#[test]
fn emits_the_selected_month_currency_and_center_range_with_debit_and_credit_separate() {
    let fixture = fixture();
    let output = emit(&fixture, "2024-01", "MN", "rubro");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let csv = String::from_utf8(output.stdout).unwrap();
    assert_eq!(
        csv,
        concat!(
            "row_type,month,currency,subtotal_by,cost_center,cost_center_name,cost_format,cost_format_name,title_account,title_name,account,account_name,debit,credit,scope\n",
            "rubro_subtotal,2024-01,MN,rubro,010,Administración,1201,Personal,,,,,100.00,5.00,partial\n",
            "title_subtotal,2024-01,MN,rubro,010,Administración,1201,Personal,60,Gastos,,,100.00,5.00,partial\n",
            "register_detail,2024-01,MN,rubro,010,Administración,1201,Personal,60,Gastos,60101,Sueldos,75.00,5.00,partial\n",
            "register_detail,2024-01,MN,rubro,010,Administración,1201,Personal,60,Gastos,60102,Beneficios,25.00,0.00,partial\n",
            "center_total,2024-01,MN,rubro,010,Administración,,,,,,,100.00,5.00,partial\n",
            "rubro_subtotal,2024-01,MN,rubro,020,Operaciones,1202,Movilidad,,,,,30.00,0.00,partial\n",
            "title_subtotal,2024-01,MN,rubro,020,Operaciones,1202,Movilidad,60,Gastos,,,30.00,0.00,partial\n",
            "register_detail,2024-01,MN,rubro,020,Operaciones,1202,Movilidad,60,Gastos,60201,Viajes,30.00,0.00,partial\n",
            "center_total,2024-01,MN,rubro,020,Operaciones,,,,,,,30.00,0.00,partial\n",
            "general_total,2024-01,MN,rubro,,,,,,,,,130.00,5.00,partial\n",
        )
    );

    let workpaper = fixture.dir.join("workpaper.csv");
    fs::write(&workpaper, csv).unwrap();
    let pdf = fixture.dir.join("ctcost08.pdf");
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
    } else {
        eprintln!("skipping Typst compile: typst is not installed");
    }
}

#[test]
fn supports_account_subtotals_and_rejects_invalid_selection() {
    let fixture = fixture();
    let account_mode = emit(&fixture, "2024-01", "MN", "cuenta");
    assert!(
        account_mode.status.success(),
        "{}",
        String::from_utf8_lossy(&account_mode.stderr)
    );
    let csv = String::from_utf8(account_mode.stdout).unwrap();
    assert!(csv.contains(
        "title_subtotal,2024-01,MN,cuenta,010,Administración,,,60,Gastos,,,100.00,5.00,partial\n"
    ));
    assert!(csv.contains("account_subtotal,2024-01,MN,cuenta,010,Administración,1201,Personal,60,Gastos,60101,Sueldos,75.00,5.00,partial\n"));
    assert!(!csv.contains("rubro_subtotal"));

    let reversed = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["costos", "centro-rubro-cuenta"])
        .arg(&fixture.periods)
        .arg(&fixture.states)
        .arg(&fixture.journal)
        .arg(&fixture.accounts)
        .arg(&fixture.formats)
        .arg(&fixture.rates)
        .args(["2024-01", "MN"])
        .arg(&fixture.centers)
        .args(["020", "010", "rubro"])
        .output()
        .unwrap();
    assert!(!reversed.status.success());
    assert!(
        String::from_utf8_lossy(&reversed.stderr)
            .contains("initial cost center is greater than final cost center")
    );
}
