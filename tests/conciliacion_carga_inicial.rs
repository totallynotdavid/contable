use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    time::{SystemTime, UNIX_EPOCH},
};

const HEADER: &str = "bank,date,subjournal,voucher,sequence,account,currency,side,document_type,document_number,document_date,description,amount,status\n";
const CHEQUE: &str = "011,2024-12-31,90,120001,0001,10401,MN,H,CH,001234,2024-12-20,\"Cheque, proveedor\",1500.50,P\n";

struct Fixture {
    dir: PathBuf,
    banks: PathBuf,
    types: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let dir = std::env::temp_dir().join(format!(
            "contable-carga-inicial-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&dir).unwrap();
        let banks = dir.join("bank-accounts.csv");
        fs::write(
            &banks,
            concat!(
                "code,description,bank_name,account_number,currency,financial_entity,report_account_type,report_order,ledger_account\n",
                "011,Cuenta soles,Banco Uno,000123,MN,002,1,,10401\n",
                "022,Cuenta dolares,Banco Uno,000456,US,002,1,,10402\n",
                "033,Sin cuenta contable,Banco Uno,000789,MN,002,1,,\n",
            ),
        )
        .unwrap();
        let types = dir.join("document-types.csv");
        fs::write(
            &types,
            "table,code,name,side\n06,FT,Factura,\n15,CH,Cheque,H\n15,EN,Deposito,D\n15,ZZ,Otro,D\n",
        )
        .unwrap();
        Self { dir, banks, types }
    }

    fn entries(&self, name: &str, content: &str) -> PathBuf {
        let path = self.dir.join(name);
        fs::write(&path, content).unwrap();
        path
    }

    fn run(&self, verb: &str, entries: &Path, args: &[&str]) -> Output {
        let mut command = Command::new(env!("CARGO_BIN_EXE_contable"));
        command.args([
            "conciliacion",
            "carga-inicial",
            verb,
            entries.to_str().unwrap(),
        ]);
        if matches!(verb, "agregar" | "modificar") {
            command.args([self.banks.to_str().unwrap(), self.types.to_str().unwrap()]);
        }
        command.args(args).output().unwrap()
    }

    fn succeed(&self, verb: &str, entries: &Path, args: &[&str]) -> String {
        let before = fs::read(entries).unwrap();
        let output = self.run(verb, entries, args);
        assert!(
            output.status.success(),
            "{verb}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert_eq!(
            fs::read(entries).unwrap(),
            before,
            "{verb} changed its input"
        );
        String::from_utf8(output.stdout).unwrap()
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

#[test]
fn maintains_initial_pending_entries_with_derived_bank_and_side() {
    let fixture = Fixture::new();
    let entries = fixture.entries("entries.csv", HEADER);

    let added = fixture.succeed(
        "agregar",
        &entries,
        &[
            "011",
            "2024-12-31",
            "120001",
            "0001",
            "CH",
            "001234",
            "2024-12-20",
            "Cheque, proveedor",
            "1500.5",
        ],
    );
    assert_eq!(added, format!("{HEADER}{CHEQUE}"));
    fs::write(&entries, added).unwrap();

    let added = fixture.succeed(
        "agregar",
        &entries,
        &[
            "022",
            "2024-12-31",
            "120001",
            "0001",
            "EN",
            "00078",
            "2024-12-30",
            "Depósito",
            "20",
        ],
    );
    let deposit = "022,2024-12-31,90,120001,0001,10402,US,D,EN,00078,2024-12-30,Depósito,20.00,P\n";
    assert_eq!(added, format!("{HEADER}{CHEQUE}{deposit}"));
    fs::write(&entries, added).unwrap();

    assert_eq!(
        fixture.succeed("listar", &entries, &["DEPÓSITO"]),
        format!("{HEADER}{deposit}")
    );
    assert_eq!(
        fixture.succeed("listar", &entries, &[]),
        format!("{HEADER}{CHEQUE}{deposit}")
    );

    let modified = fixture.succeed(
        "modificar",
        &entries,
        &[
            "011",
            "2024-12-31",
            "120001",
            "0001",
            "EN",
            "0099",
            "2024-12-21",
            "",
            "10",
        ],
    );
    assert_eq!(
        modified,
        format!(
            "{HEADER}011,2024-12-31,90,120001,0001,10401,MN,D,EN,0099,2024-12-21,,10.00,P\n{deposit}"
        )
    );
    fs::write(&entries, modified).unwrap();

    assert_eq!(
        fixture.succeed("eliminar", &entries, &["011", "120001", "0001"]),
        format!("{HEADER}{deposit}")
    );
}

#[test]
fn rejects_invalid_initial_entries() {
    let fixture = Fixture::new();
    let entry = |bank, date, voucher, sequence, document_type, number, document_date, amount| {
        vec![
            bank,
            date,
            voucher,
            sequence,
            document_type,
            number,
            document_date,
            "Pendiente",
            amount,
        ]
    };
    let valid = || {
        entry(
            "011",
            "2024-12-31",
            "120002",
            "0001",
            "EN",
            "77",
            "2024-12-15",
            "5.00",
        )
    };
    let with = |index: usize, value: &'static str| {
        let mut args = valid();
        args[index] = value;
        args
    };
    let stored = format!("{HEADER}{CHEQUE}");
    let cases: Vec<(&str, &str, String, Vec<&str>, &str)> = vec![
        (
            "date not month end",
            "agregar",
            stored.clone(),
            with(1, "2024-12-30"),
            "is not a month end",
        ),
        (
            "invalid date",
            "agregar",
            stored.clone(),
            with(1, "2024-02-30"),
            "invalid accounting date",
        ),
        (
            "voucher month differs",
            "agregar",
            stored.clone(),
            with(2, "110002"),
            "must start with accounting month 12",
        ),
        (
            "voucher counter zero",
            "agregar",
            stored.clone(),
            with(2, "120000"),
            "counter from 0001",
        ),
        (
            "voucher not six digits",
            "agregar",
            stored.clone(),
            with(2, "12002"),
            "counter from 0001",
        ),
        (
            "sequence not four digits",
            "agregar",
            stored.clone(),
            with(3, "1"),
            "sequence \"1\"",
        ),
        (
            "sequence zero",
            "agregar",
            stored.clone(),
            with(3, "0000"),
            "sequence \"0000\"",
        ),
        (
            "unknown bank",
            "agregar",
            stored.clone(),
            with(0, "099"),
            "unknown bank account 099",
        ),
        (
            "bank without ledger account",
            "agregar",
            stored.clone(),
            with(0, "033"),
            "has no ledger account",
        ),
        (
            "Table 06 document type",
            "agregar",
            stored.clone(),
            with(4, "FT"),
            "unsupported bank document type",
        ),
        (
            "unsupported Table 15 type",
            "agregar",
            stored.clone(),
            with(4, "ZZ"),
            "unsupported bank document type",
        ),
        (
            "supported type missing from catalog",
            "agregar",
            stored.clone(),
            with(4, "NA"),
            "missing Table 15 document type NA",
        ),
        (
            "blank document number",
            "agregar",
            stored.clone(),
            with(5, " "),
            "document number is required",
        ),
        (
            "invalid document date",
            "agregar",
            stored.clone(),
            with(6, "2024-13-01"),
            "invalid document date",
        ),
        (
            "document date after accounting date",
            "agregar",
            stored.clone(),
            with(6, "2025-01-02"),
            "is after accounting date 2024-12-31",
        ),
        (
            "zero amount",
            "agregar",
            stored.clone(),
            with(8, "0"),
            "greater than zero",
        ),
        (
            "negative amount",
            "agregar",
            stored.clone(),
            with(8, "-5"),
            "greater than zero",
        ),
        (
            "three decimals",
            "agregar",
            stored.clone(),
            with(8, "1.234"),
            "invalid amount",
        ),
        (
            "duplicate key",
            "agregar",
            stored.clone(),
            with(2, "120001"),
            "duplicate initial reconciliation entry 011/120001/0001",
        ),
        (
            "second date for one bank",
            "agregar",
            stored.clone(),
            entry(
                "011",
                "2024-11-30",
                "110001",
                "0001",
                "EN",
                "1",
                "2024-11-02",
                "1",
            ),
            "bank 011 already has initial entries dated 2024-12-31",
        ),
        (
            "modify missing entry",
            "modificar",
            stored.clone(),
            valid(),
            "entry 011/120002/0001 not found",
        ),
        (
            "delete missing entry",
            "eliminar",
            stored.clone(),
            vec!["011", "120002", "0001"],
            "entry 011/120002/0001 not found",
        ),
        (
            "stored subjournal",
            "listar",
            format!("{HEADER}{}", CHEQUE.replace(",90,", ",91,")),
            vec![],
            "row 2: subjournal must be 90",
        ),
        (
            "stored status",
            "listar",
            format!("{HEADER}{}", CHEQUE.replace(",P\n", ",C\n")),
            vec![],
            "row 2: status must be P",
        ),
        (
            "stored document date after accounting date",
            "listar",
            format!("{HEADER}{}", CHEQUE.replace(",2024-12-20,", ",2025-01-02,")),
            vec![],
            "row 2: document date 2025-01-02 is after accounting date",
        ),
        (
            "stored duplicate",
            "listar",
            format!("{HEADER}{CHEQUE}{CHEQUE}"),
            vec![],
            "row 3: duplicate initial reconciliation entry",
        ),
        (
            "wrong columns",
            "listar",
            "bank,date\n".to_owned(),
            vec![],
            "initial reconciliation columns must be",
        ),
    ];
    for (name, verb, content, args, message) in cases {
        let entries = fixture.entries("entries.csv", &content);
        let output = fixture.run(verb, &entries, &args);
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(1), "{name}: {stderr}");
        assert!(stderr.contains(message), "{name}: {stderr}");
        assert!(output.stdout.is_empty(), "{name}: wrote output");
        assert_eq!(
            fs::read_to_string(&entries).unwrap(),
            content,
            "{name}: changed input"
        );
    }
}
