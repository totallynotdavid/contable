use std::{
    fs,
    path::Path,
    process::{Command, Output},
    time::{SystemTime, UNIX_EPOCH},
};

struct Fixture {
    dir: std::path::PathBuf,
    details: std::path::PathBuf,
    accounts: std::path::PathBuf,
    tables: std::path::PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let dir = std::env::temp_dir().join(format!(
            "contable-ctcost90-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&dir).unwrap();
        let details = dir.join("CTCOMD.csv");
        fs::write(
            &details,
            concat!(
                "DCENCOS,DCUENTA,DSUBDIA,DCOMPRO,DFECCOM2,DTIPDOC,DNUMDOC,DDH,DUSIMPOR,DMNIMPOR,DXGLOSA,_deleted\n",
                "10,601,01,000001,2025-01-01,01,F001-10,D,10.00,100.00,first,false\n",
                "10,602,01,000002,20250131,01,F001-20,H,2.00,20.00,second,false\n",
                "20,601,02,000003,2025-01-15,03,B001-30,D,5.00,5.00,third,false\n",
                "10,603,01,000004,2025-01-20,01,F001-40,D,1.00,1.00,excluded account type,false\n",
                "30,601,01,000005,2025-01-20,01,F001-50,D,1.00,1.00,outside center range,false\n",
                "10,601,01,000006,2025-02-01,01,F001-60,D,1.00,1.00,outside date range,false\n",
                "10,601,01,000007,2025-01-20,01,F001-70,D,1.00,1.00,deleted,true\n",
            ),
        )
        .unwrap();
        let accounts = dir.join("CTPLAN.csv");
        fs::write(
            &accounts,
            concat!(
                "PCUENTA,PDESCRI,PVTIPCTA,PFORGNA,PFOR05,_deleted\n",
                "601,Expense A,R,04,08,false\n",
                "602,Expense B,R,09,09,false\n",
                "603,Non posting group,X,04,08,false\n",
            ),
        )
        .unwrap();
        let tables = dir.join("CTTABL.csv");
        fs::write(
            &tables,
            concat!(
                "TCOD,TCLAVE,TDESCRI,_deleted\n",
                "05,10,Centro Norte,false\n",
                "05,20,Centro Sur,false\n",
                "05,30,Centro Este,false\n",
                "13,04,Naturaleza gastos,false\n",
                "13,09,Naturaleza compras,false\n",
                "23,08,Alterno gastos,false\n",
                "23,09,Alterno compras,false\n",
            ),
        )
        .unwrap();
        Self {
            dir,
            details,
            accounts,
            tables,
        }
    }

    fn run(
        &self,
        start: &str,
        end: &str,
        from: &str,
        to: &str,
        currency: &str,
        table: &str,
        grouping: &str,
    ) -> Output {
        Command::new(env!("CARGO_BIN_EXE_contable"))
            .args([
                "ctcost90",
                "comparar",
                self.details.to_str().unwrap(),
                self.accounts.to_str().unwrap(),
                self.tables.to_str().unwrap(),
                start,
                end,
                from,
                to,
                currency,
                table,
                grouping,
            ])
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

fn compile_report(data: &Path, pdf: &Path) -> Output {
    Command::new("typst")
        .args(["compile", "--root", "/", "--input"])
        .arg(format!("data={}", data.display()))
        .arg(format!(
            "{}/reports/ctcost90.typ",
            env!("CARGO_MANIFEST_DIR")
        ))
        .arg(pdf)
        .output()
        .unwrap()
}

#[test]
fn emits_sql_join_hierarchy_and_signed_totals_then_renders_typst() {
    let fixture = Fixture::new();
    let output = fixture.run("2025-01-01", "2025-01-31", "10", "20", "MN", "13", "centro");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );

    let csv_text = String::from_utf8(output.stdout).unwrap();
    let mut reader = csv::Reader::from_reader(csv_text.as_bytes());
    let headers = reader.headers().unwrap().clone();
    let rows = reader.records().collect::<Result<Vec<_>, _>>().unwrap();
    let column = |name: &str| headers.iter().position(|header| header == name).unwrap();
    assert_eq!(&rows[0][column("record_type")], "meta");
    assert_eq!(&rows[0][column("parity")], "partial");
    let primary_codes = rows
        .iter()
        .filter(|row| &row[column("record_type")] == "primary")
        .map(|row| row[column("primary_code")].to_owned())
        .collect::<Vec<_>>();
    assert_eq!(primary_codes, ["10", "20"]);

    let details = rows
        .iter()
        .filter(|row| &row[column("record_type")] == "detail")
        .collect::<Vec<_>>();
    assert_eq!(details.len(), 3);
    assert_eq!(&details[0][column("account")], "601");
    assert_eq!(&details[0][column("amount")], "100.00");
    assert_eq!(&details[1][column("account")], "602");
    assert_eq!(&details[1][column("amount")], "-20.00");
    assert_eq!(&details[2][column("document_date")], "2025-01-15");

    let account_totals = rows
        .iter()
        .filter(|row| &row[column("record_type")] == "account_total")
        .map(|row| row[column("amount")].to_owned())
        .collect::<Vec<_>>();
    assert_eq!(account_totals, ["100.00", "-20.00", "5.00"]);
    let general_total = rows
        .iter()
        .find(|row| &row[column("record_type")] == "grand_total")
        .unwrap();
    assert_eq!(&general_total[column("amount")], "85.00");

    let csv_path = fixture.dir.join("ctcost90.csv");
    fs::write(&csv_path, csv_text).unwrap();
    let pdf_path = fixture.dir.join("ctcost90.pdf");
    let rendered = compile_report(&csv_path, &pdf_path);
    assert!(
        rendered.status.success(),
        "{}",
        String::from_utf8_lossy(&rendered.stderr)
    );
    assert!(pdf_path.exists());
}

#[test]
fn alternate_table_and_rubric_first_order_use_the_selected_chart_mapping() {
    let fixture = Fixture::new();
    let output = fixture.run("2025-01-01", "2025-01-31", "10", "20", "US", "23", "rubro");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let text = String::from_utf8(output.stdout).unwrap();
    let mut reader = csv::Reader::from_reader(text.as_bytes());
    let headers = reader.headers().unwrap().clone();
    let rows = reader.records().collect::<Result<Vec<_>, _>>().unwrap();
    let kind = headers
        .iter()
        .position(|header| header == "record_type")
        .unwrap();
    let primary = headers
        .iter()
        .position(|header| header == "primary_code")
        .unwrap();
    let codes = rows
        .iter()
        .filter(|row| &row[kind] == "primary")
        .map(|row| row[primary].to_owned())
        .collect::<Vec<_>>();
    assert_eq!(codes, ["08", "09"]);
}

#[test]
fn rejects_reversed_date_ranges() {
    let fixture = Fixture::new();
    let output = fixture.run("2025-02-01", "2025-01-31", "10", "20", "MN", "13", "centro");
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("start date"));
}
