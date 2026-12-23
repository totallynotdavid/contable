use std::{
    fs,
    path::PathBuf,
    process::Command,
    sync::atomic::{AtomicU64, Ordering},
};

static NEXT_FIXTURE_ID: AtomicU64 = AtomicU64::new(0);

struct Fixture {
    directory: PathBuf,
    inputs: Vec<(PathBuf, Vec<u8>)>,
}

impl Fixture {
    fn new() -> Self {
        let directory = loop {
            let directory = std::env::temp_dir().join(format!(
                "contable-ctutil07-month-scope-{}-{}",
                std::process::id(),
                NEXT_FIXTURE_ID.fetch_add(1, Ordering::Relaxed)
            ));
            match fs::create_dir(&directory) {
                Ok(()) => break directory,
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(error) => panic!("could not create {}: {error}", directory.display()),
            }
        };

        let journal = directory.join("journal.csv");
        fs::write(
            &journal,
            concat!(
                "date,subjournal,voucher,currency,account,side,amount\n",
                "2024-05-31,01,050001,MN,101,D,10.00\n",
                "2024-05-31,01,050001,MN,201,H,10.00\n",
                "2025-05-31,01,050001,MN,101,D,20.00\n",
                "2025-05-31,01,050001,MN,201,H,20.00\n",
            ),
        )
        .unwrap();
        let states = directory.join("states.csv");
        fs::write(
            &states,
            concat!(
                "date,subjournal,voucher,status,finalized_hash\n",
                "2024-05-31,01,050001,P,\n",
                "2025-05-31,01,050001,P,\n",
            ),
        )
        .unwrap();
        let source_accounts = directory.join("source-accounts.csv");
        fs::write(
            &source_accounts,
            concat!(
                "code,name,type,legacy_PCTAEXT\n",
                "101,Cash,A,1001\n",
                "201,Equity,P,2001\n",
            ),
        )
        .unwrap();
        let target_accounts = directory.join("target-accounts.csv");
        fs::write(
            &target_accounts,
            concat!(
                "code,name,type\n",
                "1001,Target cash,A\n",
                "2001,Target equity,P\n"
            ),
        )
        .unwrap();
        let source_annexes = directory.join("source-annexes.csv");
        fs::write(
            &source_annexes,
            concat!(
                "type,code,name\n",
                "H,00001,Source only\n",
                "H,00002,Shared\n",
            ),
        )
        .unwrap();
        let target_annexes = directory.join("target-annexes.csv");
        fs::write(&target_annexes, "type,code,name\nH,00002,Shared target\n").unwrap();

        let input_paths = [
            states,
            journal,
            source_accounts,
            target_accounts,
            source_annexes,
            target_annexes,
        ];
        let inputs = input_paths
            .into_iter()
            .map(|path| {
                let bytes = fs::read(&path).unwrap();
                (path, bytes)
            })
            .collect();
        Self { directory, inputs }
    }

    fn run(&self) -> std::process::Output {
        Command::new(env!("CARGO_BIN_EXE_contable"))
            .args(["ctutil07", "preparar"])
            .args(self.inputs.iter().take(6).map(|(path, _)| path))
            .arg("2024-05")
            .arg(self.directory.join("converted-journal.csv"))
            .arg(self.directory.join("converted-states.csv"))
            .arg(self.directory.join("merged-annexes.csv"))
            .output()
            .unwrap()
    }

    fn assert_inputs_unchanged(&self) {
        for (path, original) in &self.inputs {
            assert_eq!(fs::read(path).unwrap(), *original, "{}", path.display());
        }
    }

    fn assert_outputs(&self, summary_output: &[u8]) {
        let mut journal =
            csv::Reader::from_path(self.directory.join("converted-journal.csv")).unwrap();
        let journal_headers = journal.headers().unwrap().clone();
        let date = journal_headers
            .iter()
            .position(|header| header == "date")
            .unwrap();
        let voucher = journal_headers
            .iter()
            .position(|header| header == "voucher")
            .unwrap();
        let account = journal_headers
            .iter()
            .position(|header| header == "account")
            .unwrap();
        let journal_rows = journal.records().map(Result::unwrap).collect::<Vec<_>>();
        assert_eq!(journal_rows.len(), 2);
        assert_eq!(
            journal_rows
                .iter()
                .map(|row| (
                    row.get(date).unwrap(),
                    row.get(voucher).unwrap(),
                    row.get(account).unwrap(),
                ))
                .collect::<Vec<_>>(),
            [
                ("2024-05-31", "050001", "1001"),
                ("2024-05-31", "050001", "2001"),
            ]
        );

        let mut states =
            csv::Reader::from_path(self.directory.join("converted-states.csv")).unwrap();
        let state_rows = states.records().map(Result::unwrap).collect::<Vec<_>>();
        assert_eq!(state_rows.len(), 1);
        assert_eq!(
            state_rows[0].iter().collect::<Vec<_>>(),
            ["2024-05-31", "01", "050001", "P", ""]
        );

        let mut annexes =
            csv::Reader::from_path(self.directory.join("merged-annexes.csv")).unwrap();
        let annex_rows = annexes.records().map(Result::unwrap).collect::<Vec<_>>();
        assert_eq!(annex_rows.len(), 2);
        assert_eq!(
            annex_rows
                .iter()
                .map(|row| (
                    row.get(0).unwrap(),
                    row.get(1).unwrap(),
                    row.get(2).unwrap()
                ))
                .collect::<Vec<_>>(),
            [
                ("H", "00002", "Shared target"),
                ("H", "00001", "Source only")
            ]
        );

        let mut summary = csv::Reader::from_reader(summary_output);
        let summary_rows = summary.records().map(Result::unwrap).collect::<Vec<_>>();
        assert_eq!(summary_rows.len(), 2);
        assert_eq!(
            summary_rows[0].iter().collect::<Vec<_>>(),
            [
                "voucher",
                "01",
                "050001",
                "2024-05-31",
                "P",
                "2",
                "2",
                "",
                ""
            ]
        );
        assert_eq!(
            summary_rows[1].iter().collect::<Vec<_>>(),
            ["annexes", "", "", "", "", "", "", "1", "1"]
        );
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.directory);
    }
}

#[test]
fn ctutil07_prepares_only_the_selected_month_when_voucher_numbers_repeat() {
    let fixture = Fixture::new();
    let result = fixture.run();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );

    let summary = String::from_utf8(result.stdout).unwrap();
    fixture.assert_outputs(summary.as_bytes());
    fixture.assert_inputs_unchanged();
}
