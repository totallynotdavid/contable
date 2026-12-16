use std::{
    fs,
    process::{Command, Output},
    time::{SystemTime, UNIX_EPOCH},
};

fn cli(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(args)
        .output()
        .unwrap()
}

struct Fixture {
    dir: std::path::PathBuf,
    chart: std::path::PathBuf,
    balances: std::path::PathBuf,
    headers: std::path::PathBuf,
    details: std::path::PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let dir = std::env::temp_dir().join(format!(
            "contable-ctbalh11-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&dir).unwrap();
        let fixture = Self {
            chart: dir.join("CTPLAN.csv"),
            balances: dir.join("CTBALH.csv"),
            headers: dir.join("CTCOMC.csv"),
            details: dir.join("CTCOMD.csv"),
            dir,
        };
        fs::write(
            &fixture.chart,
            concat!(
                "PCUENTA,PDESCRI,PVTIPCTA\n",
                "1000,Title,X\n",
                "1001,Cash,1\n",
                "1002,Payables,1\n",
            ),
        )
        .unwrap();
        fs::write(
            &fixture.balances,
            concat!(
                "BCUENTA,BFECPRO2,BMNSALI,BMNDEBE,BMNHABER,BUSSALI,BUSDEBE,BUSHABER\n",
                "1001,202301,50.00,0,0,10.00,0,0\n",
                "1001,202311,0,5.00,2.00,0,4.00,1.00\n",
                "1001,202312,0,100.00,40.00,0,80.00,20.00\n",
                "1001,202401,80.00,0,0,20.00,0,0\n",
                "1001,202402,0,10.00,0,0,8.00,0\n",
                "1002,202301,-20.00,0,0,-5.00,0,0\n",
                "1002,202311,0,0,10.00,0,0,3.00\n",
                "1002,202312,0,0,5.00,0,0,7.00\n",
                "1002,202401,30.00,0,0,6.00,0,0\n",
                "1002,202402,0,0,4.00,0,0,2.00\n",
            ),
        )
        .unwrap();
        fs::write(
            &fixture.headers,
            "CSUBDIA,CCOMPRO,CSITUA\n99,120001,F\n01,120001,F\n",
        )
        .unwrap();
        fs::write(
            &fixture.details,
            concat!(
                "DSUBDIA,DCOMPRO,DCUENTA,DDH,DMNIMPOR,DUSIMPOR\n",
                "01,120001,1001,D,33.00,99.00\n",
                "01,120001,1002,H,12.00,44.00\n",
                "99,120001,1001,D,500.00,500.00\n",
            ),
        )
        .unwrap();
        fixture
    }

    fn run(&self, currency: &str, closing: bool, account_from: &str, account_to: &str) -> Output {
        let mut args = vec![
            "ctbalh11",
            self.chart.to_str().unwrap(),
            "2023-11",
            "2024-02",
            currency,
            account_from,
            account_to,
            "--saldo-inicial",
            self.balances.to_str().unwrap(),
        ];
        let year = "2023";
        let headers = self.headers.to_str().unwrap();
        let details = self.details.to_str().unwrap();
        if closing {
            args.extend(["--cierre", year, headers, details]);
        }
        cli(&args)
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

fn value<'a>(row: &'a csv::StringRecord, headers: &csv::StringRecord, name: &str) -> &'a str {
    row.get(headers.iter().position(|header| header == name).unwrap())
        .unwrap()
}

fn find_row<'a>(
    rows: &'a [csv::StringRecord],
    headers: &csv::StringRecord,
    record_type: &str,
    period: &str,
    account: &str,
) -> &'a csv::StringRecord {
    rows.iter()
        .find(|row| {
            value(row, headers, "record_type") == record_type
                && value(row, headers, "period") == period
                && value(row, headers, "account") == account
        })
        .unwrap()
}

#[test]
fn emits_monthly_comparison_with_year_openings_and_closing_voucher_net() {
    let fixture = Fixture::new();
    let output = fixture.run("MN", true, "1001", "1002");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let mut reader = csv::Reader::from_reader(output.stdout.as_slice());
    let headers = reader.headers().unwrap().clone();
    let rows = reader.records().map(Result::unwrap).collect::<Vec<_>>();
    let metadata = &rows[0];
    assert_eq!(value(metadata, &headers, "record_type"), "meta");
    assert_eq!(value(metadata, &headers, "parity"), "partial");
    assert_eq!(value(metadata, &headers, "closing_input_years"), "2023");

    let november = find_row(&rows, &headers, "detail", "2023-11", "1001");
    assert_eq!(value(november, &headers, "opening_balance"), "50.00");
    assert_eq!(value(november, &headers, "debit"), "5.00");
    assert_eq!(value(november, &headers, "credit"), "2.00");
    assert_eq!(value(november, &headers, "net"), "3.00");

    let december_cash = find_row(&rows, &headers, "detail", "2023-12", "1001");
    let december_payables = find_row(&rows, &headers, "detail", "2023-12", "1002");
    assert_eq!(value(december_cash, &headers, "net"), "33.00");
    assert_eq!(value(december_payables, &headers, "net"), "-12.00");
    let december_total = find_row(&rows, &headers, "total", "2023-12", "");
    assert_eq!(value(december_total, &headers, "debit"), "100.00");
    assert_eq!(value(december_total, &headers, "credit"), "45.00");
    assert_eq!(value(december_total, &headers, "net"), "21.00");

    let january_cash = find_row(&rows, &headers, "detail", "2024-01", "1001");
    assert_eq!(value(january_cash, &headers, "opening_balance"), "80.00");
    let february_cash = find_row(&rows, &headers, "detail", "2024-02", "1001");
    assert_eq!(value(february_cash, &headers, "opening_balance"), "");

    let usd_output = fixture.run("US", true, "1001", "1002");
    assert!(
        usd_output.status.success(),
        "{}",
        String::from_utf8_lossy(&usd_output.stderr)
    );
    let mut usd_reader = csv::Reader::from_reader(usd_output.stdout.as_slice());
    let usd_headers = usd_reader.headers().unwrap().clone();
    let usd_rows = usd_reader.records().map(Result::unwrap).collect::<Vec<_>>();
    let usd_december_cash = find_row(&usd_rows, &usd_headers, "detail", "2023-12", "1001");
    assert_eq!(value(usd_december_cash, &usd_headers, "net"), "33.00");
}

#[test]
fn defaults_account_range_and_uses_monthly_net_without_closing_exports() {
    let fixture = Fixture::new();
    let output = fixture.run("US", false, "-", "-");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let mut reader = csv::Reader::from_reader(output.stdout.as_slice());
    let headers = reader.headers().unwrap().clone();
    let rows = reader.records().map(Result::unwrap).collect::<Vec<_>>();
    let metadata = &rows[0];
    assert_eq!(value(metadata, &headers, "account_from"), "1001");
    assert_eq!(value(metadata, &headers, "account_to"), "1002");
    assert_eq!(value(metadata, &headers, "closing_input_years"), "");

    let december_cash = find_row(&rows, &headers, "detail", "2023-12", "1001");
    assert_eq!(value(december_cash, &headers, "debit"), "80.00");
    assert_eq!(value(december_cash, &headers, "credit"), "20.00");
    assert_eq!(value(december_cash, &headers, "net"), "60.00");

    let too_long = cli(&[
        "ctbalh11",
        fixture.chart.to_str().unwrap(),
        "2023-01",
        "2026-01",
        "MN",
        "1001",
        "1002",
        fixture.balances.to_str().unwrap(),
    ]);
    assert!(!too_long.status.success());
    assert!(String::from_utf8_lossy(&too_long.stderr).contains("maximum range of three"));
}
