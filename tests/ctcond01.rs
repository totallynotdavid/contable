use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    sync::atomic::{AtomicUsize, Ordering},
};

static NEXT_FIXTURE_ID: AtomicUsize = AtomicUsize::new(0);

struct Fixture {
    directory: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let directory = loop {
            let id = NEXT_FIXTURE_ID.fetch_add(1, Ordering::Relaxed);
            let path =
                std::env::temp_dir().join(format!("contable-ctcond01-{}-{id}", std::process::id()));
            match fs::create_dir(&path) {
                Ok(()) => break path,
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(error) => panic!("create CTCOND01 fixture directory: {error}"),
            }
        };
        Self { directory }
    }

    fn path(&self, name: &str) -> PathBuf {
        self.directory.join(name)
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.directory);
    }
}

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(args)
        .output()
        .unwrap()
}

fn path_arg(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

fn assert_success(output: &Output) {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

fn assert_table(output: &[u8], expected_headers: &[&str], expected_rows: &[&[&str]]) {
    let mut reader = csv::Reader::from_reader(output);
    assert_eq!(
        reader.headers().unwrap().iter().collect::<Vec<_>>(),
        expected_headers
    );
    let rows = reader
        .records()
        .map(|row| row.unwrap().iter().map(str::to_owned).collect::<Vec<_>>())
        .collect::<Vec<_>>();
    let expected_rows = expected_rows
        .iter()
        .map(|row| {
            row.iter()
                .map(|field| (*field).to_owned())
                .collect::<Vec<_>>()
        })
        .collect::<Vec<_>>();
    assert_eq!(rows, expected_rows);
}

#[test]
fn ctcond01_maintains_ple_parameter_catalogs_through_its_legacy_route() {
    let fixture = Fixture::new();
    let catalogs = [
        ("documentos", vec!["document_type", "side"]),
        ("subdiarios", vec!["subjournal"]),
        (
            "parametros",
            vec!["income_tax_account", "beneficiary_annex_type"],
        ),
        ("otros-impuestos", vec!["account"]),
        (
            "monedas-referencia",
            vec!["currency", "description", "account"],
        ),
        ("cuentas-gasto", vec!["account"]),
    ];
    let mut paths = Vec::new();
    for (catalog, headers) in &catalogs {
        let output = run(&["ctcond01", "inicializar", catalog]);
        assert_success(&output);
        assert_table(&output.stdout, headers, &[]);
        let path = fixture.path(&format!("{catalog}.csv"));
        fs::write(&path, output.stdout).unwrap();
        paths.push((catalog, path));
    }

    let documents = path_arg(&paths[0].1);
    let source_documents = fs::read(&paths[0].1).unwrap();
    let added_document = run(&["ctcond01", "agregar", "documentos", &documents, "91", "H"]);
    assert_success(&added_document);
    assert_table(
        &added_document.stdout,
        &["document_type", "side"],
        &[&["91", "H"]],
    );
    assert_eq!(fs::read(&paths[0].1).unwrap(), source_documents);

    let populated_documents = fixture.path("documentos-populated.csv");
    fs::write(&populated_documents, &added_document.stdout).unwrap();
    let populated_documents_arg = path_arg(&populated_documents);
    let listed_document = run(&[
        "ctcond01",
        "listar",
        "documentos",
        &populated_documents_arg,
        "91",
    ]);
    assert_success(&listed_document);
    assert_eq!(listed_document.stdout, added_document.stdout);

    let modified_document = run(&[
        "ctcond01",
        "modificar",
        "documentos",
        &populated_documents_arg,
        "91",
        "92",
        "D",
    ]);
    assert_success(&modified_document);
    assert_table(
        &modified_document.stdout,
        &["document_type", "side"],
        &[&["92", "D"]],
    );
    assert_eq!(
        fs::read(&populated_documents).unwrap(),
        added_document.stdout
    );
    let modified_documents = fixture.path("documentos-modified.csv");
    fs::write(&modified_documents, &modified_document.stdout).unwrap();
    let modified_documents_arg = path_arg(&modified_documents);
    let deleted_document = run(&[
        "ctcond01",
        "eliminar",
        "documentos",
        &modified_documents_arg,
        "92",
    ]);
    assert_success(&deleted_document);
    assert_table(&deleted_document.stdout, &["document_type", "side"], &[]);
    assert_eq!(
        fs::read(&modified_documents).unwrap(),
        modified_document.stdout
    );

    let invalid_ft = run(&["ctcond01", "agregar", "documentos", &documents, "FT", "D"]);
    assert!(!invalid_ft.status.success());
    assert!(invalid_ft.stdout.is_empty());
    assert!(String::from_utf8_lossy(&invalid_ft.stderr).contains("FT is reserved"));
    let duplicate_document = run(&[
        "ctcond01",
        "agregar",
        "documentos",
        &populated_documents_arg,
        "91",
        "D",
    ]);
    assert!(!duplicate_document.status.success());
    assert!(duplicate_document.stdout.is_empty());
    assert!(String::from_utf8_lossy(&duplicate_document.stderr).contains("duplicate key 91"));

    let subjournals = path_arg(&paths[1].1);
    let added_subjournal = run(&["ctcond01", "agregar", "subdiarios", &subjournals, "ZN"]);
    assert_success(&added_subjournal);
    assert_table(&added_subjournal.stdout, &["subjournal"], &[&["ZN"]]);
    let populated_subjournals = fixture.path("subdiarios-populated.csv");
    fs::write(&populated_subjournals, &added_subjournal.stdout).unwrap();

    let settings = path_arg(&paths[2].1);
    let configured_settings = run(&["ctcond01", "configurar", &settings, "401701", "P"]);
    assert_success(&configured_settings);
    assert_table(
        &configured_settings.stdout,
        &["income_tax_account", "beneficiary_annex_type"],
        &[&["401701", "P"]],
    );
    let populated_settings = fixture.path("parametros-populated.csv");
    fs::write(&populated_settings, &configured_settings.stdout).unwrap();

    let other_taxes = path_arg(&paths[3].1);
    let added_other_tax = run(&[
        "ctcond01",
        "agregar",
        "otros-impuestos",
        &other_taxes,
        "401702",
    ]);
    assert_success(&added_other_tax);
    assert_table(&added_other_tax.stdout, &["account"], &[&["401702"]]);
    let populated_other_taxes = fixture.path("otros-impuestos-populated.csv");
    fs::write(&populated_other_taxes, &added_other_tax.stdout).unwrap();

    let currencies = path_arg(&paths[4].1);
    let added_currency = run(&[
        "ctcond01",
        "agregar",
        "monedas-referencia",
        &currencies,
        "USD",
        "Dolar",
        "421001",
    ]);
    assert_success(&added_currency);
    assert_table(
        &added_currency.stdout,
        &["currency", "description", "account"],
        &[&["USD", "Dolar", "421001"]],
    );
    let populated_currencies = fixture.path("monedas-referencia-populated.csv");
    fs::write(&populated_currencies, &added_currency.stdout).unwrap();

    let expenses = path_arg(&paths[5].1);
    let added_expense = run(&["ctcond01", "agregar", "cuentas-gasto", &expenses, "631101"]);
    assert_success(&added_expense);
    assert_table(&added_expense.stdout, &["account"], &[&["631101"]]);
    let populated_expenses = fixture.path("cuentas-gasto-populated.csv");
    fs::write(&populated_expenses, &added_expense.stdout).unwrap();

    let accounts = fixture.path("accounts.csv");
    let annex_types = fixture.path("annex-types.csv");
    let document_types = fixture.path("document-types.csv");
    let subjournal_catalog = fixture.path("subjournal-catalog.csv");
    fs::write(
        &accounts,
        "code,name\n401701,Income tax\n401702,Other tax\n421001,Reference currency\n631101,Expense\n",
    )
    .unwrap();
    fs::write(&annex_types, "code,name\nP,Provider\n").unwrap();
    fs::write(&document_types, "table,code,name,side\n06,91,Invoice,\n").unwrap();
    fs::write(
        &subjournal_catalog,
        "code,name\nZN,Non-domiciled purchases\n",
    )
    .unwrap();
    let validate_paths = [
        path_arg(&populated_subjournals),
        path_arg(&populated_settings),
        path_arg(&populated_other_taxes),
        path_arg(&populated_currencies),
        path_arg(&populated_expenses),
        path_arg(&accounts),
        path_arg(&annex_types),
        path_arg(&document_types),
        path_arg(&subjournal_catalog),
    ];
    let mut validate_args = vec!["ctcond01", "validar", populated_documents_arg.as_str()];
    validate_args.extend(validate_paths.iter().map(String::as_str));
    let validated = run(&validate_args);
    assert_success(&validated);
    assert_eq!(
        String::from_utf8(validated.stdout).unwrap(),
        concat!(
            "catalog,rows,valid\n",
            "documents,1,S\n",
            "subjournals,1,S\n",
            "settings,1,S\n",
            "other_taxes,1,S\n",
            "reference_currencies,1,S\n",
            "expense_accounts,1,S\n",
        )
    );

    for (path, expected) in [
        (&populated_documents, added_document.stdout),
        (&populated_subjournals, added_subjournal.stdout),
        (&populated_settings, configured_settings.stdout),
        (&populated_other_taxes, added_other_tax.stdout),
        (&populated_currencies, added_currency.stdout),
        (&populated_expenses, added_expense.stdout),
    ] {
        assert_eq!(fs::read(path).unwrap(), expected);
    }

    for (path, original) in [
        (&paths[0].1, source_documents),
        (&paths[1].1, b"subjournal\n".to_vec()),
        (
            &paths[2].1,
            b"income_tax_account,beneficiary_annex_type\n".to_vec(),
        ),
        (&paths[3].1, b"account\n".to_vec()),
        (&paths[4].1, b"currency,description,account\n".to_vec()),
        (&paths[5].1, b"account\n".to_vec()),
    ] {
        assert_eq!(fs::read(path).unwrap(), original);
    }
}
