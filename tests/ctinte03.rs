use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
    sync::atomic::{AtomicU64, Ordering},
};

static NEXT_FIXTURE_ID: AtomicU64 = AtomicU64::new(0);

struct Fixture {
    directory: PathBuf,
    companies: PathBuf,
    voucher_map: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let directory = loop {
            let directory = std::env::temp_dir().join(format!(
                "contable-ctinte03-month-scope-{}-{}",
                std::process::id(),
                NEXT_FIXTURE_ID.fetch_add(1, Ordering::Relaxed)
            ));
            match fs::create_dir(&directory) {
                Ok(()) => break directory,
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(error) => panic!("could not create {}: {error}", directory.display()),
            }
        };

        for company in ["alpha", "beta"] {
            let company_directory = directory.join(company);
            fs::create_dir(&company_directory).unwrap();
            fs::write(
                company_directory.join("journal.csv"),
                concat!(
                    "date,subjournal,voucher,currency,account,side,amount\n",
                    "2024-05-31,01,050001,MN,101,D,10.00\n",
                    "2024-05-31,01,050001,MN,201,H,10.00\n",
                    "2025-05-31,01,050001,MN,101,D,20.00\n",
                    "2025-05-31,01,050001,MN,201,H,20.00\n",
                ),
            )
            .unwrap();
            fs::write(
                company_directory.join("states.csv"),
                concat!(
                    "date,subjournal,voucher,status,finalized_hash\n",
                    "2024-05-31,01,050001,P,\n",
                    "2025-05-31,01,050001,P,\n",
                ),
            )
            .unwrap();
            fs::write(
                company_directory.join("accounts.csv"),
                concat!(
                    "code,name,type,balance_level,annex_type\n",
                    "101,Receivable,A,3,\n",
                    "201,Offset,P,3,\n",
                ),
            )
            .unwrap();
            fs::write(
                company_directory.join("account-equivalences.csv"),
                "source_account,target_account\n101,1101\n201,1201\n",
            )
            .unwrap();
        }

        let companies = directory.join("companies.csv");
        fs::write(
            &companies,
            concat!(
                "company,states,journal\n",
                "alpha,alpha/states.csv,alpha/journal.csv\n",
                "beta,beta/states.csv,beta/journal.csv\n",
            ),
        )
        .unwrap();
        fs::write(
            directory.join("independent-companies.csv"),
            concat!(
                "company,states,journal,accounts,account_equivalences\n",
                "alpha,alpha/states.csv,alpha/journal.csv,alpha/accounts.csv,alpha/account-equivalences.csv\n",
                "beta,beta/states.csv,beta/journal.csv,beta/accounts.csv,beta/account-equivalences.csv\n",
            ),
        )
        .unwrap();
        let voucher_map = directory.join("voucher-map.csv");
        fs::write(
            &voucher_map,
            concat!(
                "company,source_subjournal,source_voucher,target_subjournal,target_voucher\n",
                "alpha,01,050001,01,050101\n",
                "beta,01,050001,01,050102\n",
            ),
        )
        .unwrap();
        fs::write(
            directory.join("target-accounts.csv"),
            concat!(
                "code,name,type,balance_level,annex_type\n",
                "1101,Target receivable,A,3,\n",
                "1201,Target offset,P,3,\n",
            ),
        )
        .unwrap();

        Self {
            directory,
            companies,
            voucher_map,
        }
    }

    fn run_common_consolidation(&self) -> Output {
        Command::new(env!("CARGO_BIN_EXE_contable"))
            .args(["ctinte03", "consolidar", "2024-05"])
            .arg(&self.companies)
            .arg(&self.voucher_map)
            .arg(self.directory.join("common-journal.csv"))
            .arg(self.directory.join("common-states.csv"))
            .arg(self.directory.join("common-applied-map.csv"))
            .output()
            .unwrap()
    }

    fn run_independent_consolidation(&self) -> Output {
        Command::new(env!("CARGO_BIN_EXE_contable"))
            .args(["ctinte04", "consolidar", "2024-05"])
            .arg(self.directory.join("independent-companies.csv"))
            .arg(self.directory.join("target-accounts.csv"))
            .arg(&self.voucher_map)
            .arg(self.directory.join("independent-journal.csv"))
            .arg(self.directory.join("independent-states.csv"))
            .arg(self.directory.join("independent-applied-map.csv"))
            .output()
            .unwrap()
    }

    fn input_snapshot(&self) -> Vec<(PathBuf, Vec<u8>)> {
        let mut paths = vec![
            self.companies.clone(),
            self.directory.join("independent-companies.csv"),
            self.voucher_map.clone(),
            self.directory.join("target-accounts.csv"),
        ];
        for company in ["alpha", "beta"] {
            let company_directory = self.directory.join(company);
            paths.extend([
                company_directory.join("journal.csv"),
                company_directory.join("states.csv"),
                company_directory.join("accounts.csv"),
                company_directory.join("account-equivalences.csv"),
            ]);
        }
        paths
            .into_iter()
            .map(|path| {
                let contents = fs::read(&path).unwrap();
                (path, contents)
            })
            .collect()
    }

    fn assert_inputs_unchanged(&self, before: &[(PathBuf, Vec<u8>)]) {
        for (path, original) in before {
            assert_eq!(fs::read(path).unwrap(), *original, "{}", path.display());
        }
    }

    fn assert_selected_month(&self, prefix: &str, expected_accounts: [&str; 4]) {
        let journal_path = self.directory.join(format!("{prefix}-journal.csv"));
        let mut journal = csv::Reader::from_path(journal_path).unwrap();
        let headers = journal.headers().unwrap().clone();
        let date = headers.iter().position(|header| header == "date").unwrap();
        let voucher = headers
            .iter()
            .position(|header| header == "voucher")
            .unwrap();
        let account = headers
            .iter()
            .position(|header| header == "account")
            .unwrap();
        let rows = journal.records().map(Result::unwrap).collect::<Vec<_>>();
        assert_eq!(rows.len(), 4);
        assert!(rows.iter().all(|row| row.get(date) == Some("2024-05-31")));
        assert_eq!(
            rows.iter()
                .map(|row| row.get(voucher).unwrap())
                .collect::<Vec<_>>(),
            ["050101", "050101", "050102", "050102"]
        );
        assert_eq!(
            rows.iter()
                .map(|row| row.get(account).unwrap())
                .collect::<Vec<_>>(),
            expected_accounts
        );

        let states_path = self.directory.join(format!("{prefix}-states.csv"));
        let mut states = csv::Reader::from_path(states_path).unwrap();
        let state_headers = states.headers().unwrap().clone();
        let state_date = state_headers
            .iter()
            .position(|header| header == "date")
            .unwrap();
        let state_subjournal = state_headers
            .iter()
            .position(|header| header == "subjournal")
            .unwrap();
        let state_voucher = state_headers
            .iter()
            .position(|header| header == "voucher")
            .unwrap();
        let state_status = state_headers
            .iter()
            .position(|header| header == "status")
            .unwrap();
        let rows = states.records().map(Result::unwrap).collect::<Vec<_>>();
        assert_eq!(rows.len(), 2);
        assert_eq!(
            rows.iter()
                .map(|row| (
                    row.get(state_date).unwrap(),
                    row.get(state_subjournal).unwrap(),
                    row.get(state_voucher).unwrap(),
                    row.get(state_status).unwrap(),
                ))
                .collect::<Vec<_>>(),
            [
                ("2024-05-31", "01", "050101", "P"),
                ("2024-05-31", "01", "050102", "P"),
            ]
        );

        let applied_map =
            fs::read_to_string(self.directory.join(format!("{prefix}-applied-map.csv"))).unwrap();
        assert_eq!(
            applied_map,
            concat!(
                "company,source_subjournal,source_voucher,target_subjournal,target_voucher\n",
                "alpha,01,050001,01,050101\n",
                "beta,01,050001,01,050102\n",
            )
        );
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.directory);
    }
}

fn assert_ok(output: Output) {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "month,companies,vouchers,detail_lines\n2024-05,2,2,4\n"
    );
}

#[test]
fn common_company_route_selects_month_before_grouping_reused_voucher_numbers() {
    let fixture = Fixture::new();
    let before = fixture.input_snapshot();

    assert_ok(fixture.run_common_consolidation());
    fixture.assert_selected_month("common", ["101", "201", "101", "201"]);
    fixture.assert_inputs_unchanged(&before);
}

#[test]
fn independent_company_route_selects_month_before_grouping_reused_voucher_numbers() {
    let fixture = Fixture::new();
    let before = fixture.input_snapshot();

    assert_ok(fixture.run_independent_consolidation());
    fixture.assert_selected_month("independent", ["1101", "1201", "1101", "1201"]);
    fixture.assert_inputs_unchanged(&before);
}
