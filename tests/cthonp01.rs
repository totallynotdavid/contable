use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    sync::atomic::{AtomicUsize, Ordering},
};

static NEXT_FIXTURE_ID: AtomicUsize = AtomicUsize::new(0);

fn temp_dir() -> PathBuf {
    loop {
        let id = NEXT_FIXTURE_ID.fetch_add(1, Ordering::Relaxed);
        let path =
            std::env::temp_dir().join(format!("contable-cthonp01-{}-{id}", std::process::id()));
        match fs::create_dir(&path) {
            Ok(()) => return path,
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => panic!("create CTHONP01 fixture directory: {error}"),
        }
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

#[test]
fn cthonp01_routes_native_settings_and_preserves_its_catalog_inputs() {
    let dir = temp_dir();
    let settings = dir.join("settings.csv");
    let account_catalog = dir.join("accounts.csv");
    let document_catalog = dir.join("document-types.csv");
    let subjournal_catalog = dir.join("subjournals.csv");
    let account_settings = dir.join("account-settings.csv");
    let document_settings = dir.join("document-settings.csv");
    let all_settings = dir.join("all-settings.csv");
    let remaining_settings = dir.join("remaining-settings.csv");

    let account_data = "code,name,type,reference_currency\n62601,Servicios profesionales,G,MN\n";
    let document_data = "table,code,name,side\n06,RH,Recibo por honorarios,\n";
    let subjournal_data = "code,name\n07,Honorarios\n";
    fs::write(&account_catalog, account_data).unwrap();
    fs::write(&document_catalog, document_data).unwrap();
    fs::write(&subjournal_catalog, subjournal_data).unwrap();

    let initialized = run(&["cthonp01", "inicializar"]);
    assert_success(&initialized);
    assert_eq!(
        String::from_utf8(initialized.stdout).unwrap(),
        "section,code,value\n"
    );
    fs::write(&settings, "section,code,value\n").unwrap();

    let settings_arg = path_arg(&settings);
    let accounts_arg = path_arg(&account_catalog);
    let documents_arg = path_arg(&document_catalog);
    let subjournals_arg = path_arg(&subjournal_catalog);
    let configured = run(&[
        "cthonp01",
        "configurar",
        &settings_arg,
        &accounts_arg,
        &documents_arg,
        &subjournals_arg,
        "cuenta-honorario",
        "62601",
        "MN",
    ]);
    assert_success(&configured);
    assert_eq!(
        String::from_utf8(configured.stdout.clone()).unwrap(),
        "section,code,value\ncuenta-honorario,62601,MN\n"
    );
    assert_eq!(
        fs::read_to_string(&settings).unwrap(),
        "section,code,value\n"
    );
    fs::write(&account_settings, &configured.stdout).unwrap();

    let account_settings_arg = path_arg(&account_settings);
    let configured_document = run(&[
        "cthonp01",
        "configurar",
        &account_settings_arg,
        &accounts_arg,
        &documents_arg,
        &subjournals_arg,
        "tipo-documento",
        "RH",
        "",
    ]);
    assert_success(&configured_document);
    fs::write(&document_settings, &configured_document.stdout).unwrap();

    let document_settings_arg = path_arg(&document_settings);
    let configured_subjournal = run(&[
        "cthonp01",
        "configurar",
        &document_settings_arg,
        &accounts_arg,
        &documents_arg,
        &subjournals_arg,
        "subdiario",
        "07",
        "",
    ]);
    assert_success(&configured_subjournal);
    assert_eq!(
        String::from_utf8(configured_subjournal.stdout.clone()).unwrap(),
        concat!(
            "section,code,value\n",
            "cuenta-honorario,62601,MN\n",
            "subdiario,07,\n",
            "tipo-documento,RH,\n",
        )
    );
    assert_eq!(
        fs::read_to_string(&document_settings).unwrap(),
        String::from_utf8(configured_document.stdout).unwrap()
    );
    fs::write(&all_settings, &configured_subjournal.stdout).unwrap();

    let all_settings_arg = path_arg(&all_settings);
    let listed = run(&[
        "cthonp01",
        "listar",
        &all_settings_arg,
        &accounts_arg,
        &documents_arg,
        &subjournals_arg,
        "62601",
    ]);
    assert_success(&listed);
    assert_eq!(
        String::from_utf8(listed.stdout).unwrap(),
        concat!(
            "section,code,description,value,value_description\n",
            "cuenta-honorario,62601,Servicios profesionales,MN,\n",
        )
    );

    let deleted = run(&[
        "cthonp01",
        "eliminar",
        &all_settings_arg,
        "cuenta-honorario",
        "62601",
    ]);
    assert_success(&deleted);
    assert_eq!(
        String::from_utf8(deleted.stdout.clone()).unwrap(),
        concat!(
            "section,code,value\n",
            "subdiario,07,\n",
            "tipo-documento,RH,\n",
        )
    );
    assert_eq!(
        fs::read_to_string(&all_settings).unwrap(),
        String::from_utf8(configured_subjournal.stdout).unwrap()
    );
    fs::write(&remaining_settings, &deleted.stdout).unwrap();

    let remaining_arg = path_arg(&remaining_settings);
    let account_after_delete = run(&[
        "cthonp01",
        "listar",
        &remaining_arg,
        &accounts_arg,
        &documents_arg,
        &subjournals_arg,
        "62601",
    ]);
    assert_success(&account_after_delete);
    assert_eq!(
        String::from_utf8(account_after_delete.stdout).unwrap(),
        "section,code,description,value,value_description\n"
    );

    assert_eq!(fs::read_to_string(&account_catalog).unwrap(), account_data);
    assert_eq!(
        fs::read_to_string(&document_catalog).unwrap(),
        document_data
    );
    assert_eq!(
        fs::read_to_string(&subjournal_catalog).unwrap(),
        subjournal_data
    );
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn cthonp01_routes_pension_rate_import_and_maintenance() {
    let dir = temp_dir();
    let settings = dir.join("settings.csv");
    let annexes = dir.join("annexes.csv");
    let legacy_rates = dir.join("CSISPEN.csv");
    let rates = dir.join("rates.csv");
    let onp_entry = dir.join("onp-entry.csv");
    let rates_with_onp = dir.join("rates-with-onp.csv");
    let afp_entry = dir.join("afp-entry.csv");
    let updated_rates = dir.join("updated-rates.csv");
    let final_rates = dir.join("final-rates.csv");

    let settings_data = "section,code,value\nparametros,anexo-pension,P\n";
    let annexes_data = concat!(
        "type,code,name,reference,ruc,currency,status\n",
        "P,0005,AFP Prima,,,,V\n",
        "P,0008,ONP,,,,V\n",
    );
    let legacy_data = concat!(
        "_deleted,SP_CCODIGO,SP_CTPSIST,SP_CDESCRI,SP_NAPORTA,SP_NMIXTAS,SP_NFLUTAS,SP_NPRITAS,SP_DFECVIG,SP_CEDITAR\n",
        "false,0005,02,AFP Prima,10.00,0.35,0.35,1.23,2025-01-01,S\n",
        "true,0099,02,Deleted AFP,12.00,0.30,0.30,1.20,2025-01-01,S\n",
    );
    fs::write(&settings, settings_data).unwrap();
    fs::write(&annexes, annexes_data).unwrap();
    fs::write(&legacy_rates, legacy_data).unwrap();

    let initialized = run(&["cthonp01", "tarifas", "inicializar"]);
    assert_success(&initialized);
    assert_eq!(
        String::from_utf8(initialized.stdout).unwrap(),
        concat!(
            "system,institution,contribution_rate,mixed_commission_rate,",
            "flow_commission_rate,insurance_rate\n",
        )
    );

    let settings_arg = path_arg(&settings);
    let annexes_arg = path_arg(&annexes);
    let legacy_arg = path_arg(&legacy_rates);
    let imported = run(&[
        "cthonp01",
        "tarifas",
        "importar",
        &settings_arg,
        &annexes_arg,
        &legacy_arg,
    ]);
    assert_success(&imported);
    let imported_data = concat!(
        "system,institution,contribution_rate,mixed_commission_rate,flow_commission_rate,insurance_rate\n",
        "02,0005,10.00,0.35,0.35,1.23\n",
    );
    assert_eq!(
        String::from_utf8(imported.stdout.clone()).unwrap(),
        imported_data
    );
    fs::write(&rates, &imported.stdout).unwrap();

    let rates_arg = path_arg(&rates);
    let listed = run(&["cthonp01", "tarifas", "listar", &rates_arg]);
    assert_success(&listed);
    assert_eq!(String::from_utf8(listed.stdout).unwrap(), imported_data);

    let consulted = run(&["cthonp01", "tarifas", "consultar", &rates_arg, "02", "0005"]);
    assert_success(&consulted);
    assert_eq!(String::from_utf8(consulted.stdout).unwrap(), imported_data);

    let onp_data = "system,institution,contribution_rate,mixed_commission_rate,flow_commission_rate,insurance_rate\n01,0008,5.00,,,\n";
    fs::write(&onp_entry, onp_data).unwrap();
    let onp_entry_arg = path_arg(&onp_entry);
    let added = run(&[
        "cthonp01",
        "tarifas",
        "agregar",
        &settings_arg,
        &annexes_arg,
        &rates_arg,
        &onp_entry_arg,
    ]);
    assert_success(&added);
    assert_eq!(
        String::from_utf8(added.stdout.clone()).unwrap(),
        concat!(
            "system,institution,contribution_rate,mixed_commission_rate,flow_commission_rate,insurance_rate\n",
            "02,0005,10.00,0.35,0.35,1.23\n",
            "01,0008,5.00,,,\n",
        )
    );
    fs::write(&rates_with_onp, &added.stdout).unwrap();

    let replacement_data = "system,institution,contribution_rate,mixed_commission_rate,flow_commission_rate,insurance_rate\n02,0005,11.00,0.50,0.50,1.25\n";
    fs::write(&afp_entry, replacement_data).unwrap();
    let rates_with_onp_arg = path_arg(&rates_with_onp);
    let afp_entry_arg = path_arg(&afp_entry);
    let modified = run(&[
        "cthonp01",
        "tarifas",
        "modificar",
        &settings_arg,
        &annexes_arg,
        &rates_with_onp_arg,
        "02",
        "0005",
        &afp_entry_arg,
    ]);
    assert_success(&modified);
    assert_eq!(
        String::from_utf8(modified.stdout.clone()).unwrap(),
        concat!(
            "system,institution,contribution_rate,mixed_commission_rate,flow_commission_rate,insurance_rate\n",
            "02,0005,11.00,0.50,0.50,1.25\n",
            "01,0008,5.00,,,\n",
        )
    );
    fs::write(&updated_rates, &modified.stdout).unwrap();

    let updated_rates_arg = path_arg(&updated_rates);
    let deleted = run(&[
        "cthonp01",
        "tarifas",
        "eliminar",
        &updated_rates_arg,
        "01",
        "0008",
    ]);
    assert_success(&deleted);
    assert_eq!(
        String::from_utf8(deleted.stdout.clone()).unwrap(),
        concat!(
            "system,institution,contribution_rate,mixed_commission_rate,flow_commission_rate,insurance_rate\n",
            "02,0005,11.00,0.50,0.50,1.25\n",
        )
    );
    fs::write(&final_rates, &deleted.stdout).unwrap();

    assert_eq!(fs::read_to_string(&settings).unwrap(), settings_data);
    assert_eq!(fs::read_to_string(&annexes).unwrap(), annexes_data);
    assert_eq!(fs::read_to_string(&legacy_rates).unwrap(), legacy_data);
    assert_eq!(fs::read_to_string(&rates).unwrap(), imported_data);
    assert_eq!(
        fs::read_to_string(&rates_with_onp).unwrap(),
        String::from_utf8(added.stdout).unwrap()
    );
    assert_eq!(
        fs::read_to_string(&updated_rates).unwrap(),
        String::from_utf8(modified.stdout).unwrap()
    );
    fs::remove_dir_all(dir).unwrap();
}
