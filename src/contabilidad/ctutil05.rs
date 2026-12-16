use crate::contabilidad::{ctcias, ctcier01, ctfluj01, ctpatn01, cuentas_bancos, transferencias};
use csv::StringRecord;
use std::{
    collections::{BTreeMap, HashSet},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

const CURRENT_EXERCISE_DATASETS: [(&str, &str); 5] = [
    ("accounts", "accounts.csv"),
    ("general-tables", "CTG.csv"),
    ("cost-center-transfers", "transferencias.csv"),
    ("closing-rules", "closing.csv"),
    ("bank-accounts", "bank-accounts.csv"),
];

const MODEL_EXERCISE_DATASETS: [(&str, &str); 7] = [
    ("accounts", "accounts.csv"),
    ("general-tables", "CTG.csv"),
    ("cost-center-transfers", "transferencias.csv"),
    ("closing-rules", "closing.csv"),
    ("bank-accounts", "bank-accounts.csv"),
    ("cashflow", "cashflow.csv"),
    ("equity-items", "equity-items.csv"),
];

const COMPANY_GENERAL_TABLE_CODES: [&str; 8] = ["02", "06", "07", "26", "42", "55", "58", "93"];

pub fn crear_ejercicio(
    companies_path: &Path,
    code: &str,
    exercise: &str,
    data_root: &Path,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut companies = ctcias::read(companies_path)?;
    crear_desde_compania(
        &mut companies,
        code,
        exercise,
        code,
        data_root,
        &CURRENT_EXERCISE_DATASETS,
        out,
    )
}

pub fn copiar_modelo(
    companies_path: &Path,
    code: &str,
    exercise: &str,
    model_code: &str,
    data_root: &Path,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    if code == model_code {
        return Err("model company must differ from the target company".into());
    }
    let mut companies = ctcias::read(companies_path)?;
    let model = ctcias::company_row(&companies, model_code)?;
    if model[2] != exercise {
        return Err(format!("model company {model_code} must have exercise {exercise}").into());
    }
    crear_desde_compania(
        &mut companies,
        code,
        exercise,
        model_code,
        data_root,
        &MODEL_EXERCISE_DATASETS,
        out,
    )
}

pub fn crear_desde_plantilla(
    companies_path: &Path,
    code: &str,
    exercise: &str,
    template_root: &Path,
    data_root: &Path,
    account_csv: Option<&Path>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    if template_root.as_os_str().is_empty() {
        return Err("template root is required".into());
    }
    let mut companies = ctcias::read(companies_path)?;
    let template_dir = template_root.join("PCGE2020");
    let accounts = match account_csv {
        Some(path) => fs::read(path)?,
        None => fs::read(template_dir.join("accounts.csv"))?,
    };
    ctcias::validate_account_csv(&accounts)?;
    if crate::contabilidad::plan_de_cuentas::load_active_account_names(&accounts)?.is_empty() {
        return Err("PCGE 2020 chart contains no active accounts".into());
    }

    let template_general = fs::read(template_dir.join("CTG.csv"))?;
    ctcias::validate_general_table(&template_general)?;
    let (_, company_general_path) =
        ctcias::dataset_location(&companies, code, "general-tables", data_root)?;
    let company_general = fs::read(company_general_path)?;
    let general = preserve_company_tables(&template_general, &company_general)?;

    let closing = fs::read(template_dir.join("closing.csv"))?;
    ctcier01::validate_template(&closing, &accounts)?;
    let (_, transfer_path) =
        ctcias::dataset_location(&companies, code, "cost-center-transfers", data_root)?;
    let transfers = fs::read(transfer_path)?;
    transferencias::validate_template(&transfers)?;
    let (_, bank_accounts_path) =
        ctcias::dataset_location(&companies, code, "bank-accounts", data_root)?;
    let bank_accounts = fs::read(bank_accounts_path)?;
    cuentas_bancos::validate_csv(&bank_accounts)?;

    let mut files = vec![
        ("accounts.csv", accounts),
        ("CTG.csv", general),
        ("transferencias.csv", transfers),
        ("closing.csv", closing),
        ("bank-accounts.csv", bank_accounts),
    ];
    for (dataset, filename) in ctcias::PARAMETER_DATASETS {
        let (_, source) = ctcias::dataset_location(&companies, code, dataset, data_root)?;
        if source.exists() {
            if !source.is_file() {
                return Err(
                    format!("company parameter path {} is not a file", source.display()).into(),
                );
            }
            let data = fs::read(&source)
                .map_err(|error| format!("could not read {}: {error}", source.display()))?;
            validate_parameter_csv(filename, &data).map_err(|error| {
                format!("invalid {} at {}: {error}", filename, source.display())
            })?;
            files.push((filename, data));
        }
    }
    create_exercise(&mut companies, code, exercise, data_root, &files, out)
}

pub fn crear_compania_pcge2020_modelo(
    companies_path: &Path,
    code: &str,
    template_root: &Path,
    data_root: &Path,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    if template_root.as_os_str().is_empty() || data_root.as_os_str().is_empty() {
        return Err("template and data roots are required".into());
    }
    let companies = ctcias::read(companies_path)?;
    let company = ctcias::company_row(&companies, code)?;
    if company[9] != "pcge2020_model" {
        return Err("PCGE 2020 model setup requires pcge2020_model mode".into());
    }
    let model_code = company[10].as_str();
    if model_code.is_empty() || model_code == code {
        return Err("PCGE 2020 model setup requires a different model company".into());
    }
    ctcias::company_row(&companies, model_code)?;
    let template_dir = template_root.join("PCGE2020");
    let mut files = Vec::new();
    for filename in [
        "accounts.csv",
        "annexes.csv",
        "closing.csv",
        "CTG.csv",
        "transferencias.csv",
    ] {
        files.push((filename, fs::read(template_dir.join(filename))?));
    }

    ctcias::validate_account_csv(&files[0].1)?;
    if crate::contabilidad::plan_de_cuentas::load_active_account_names(&files[0].1)?.is_empty() {
        return Err("PCGE 2020 chart template contains no active accounts".into());
    }

    let (_, model_general_path) =
        ctcias::dataset_location(&companies, model_code, "general-tables", data_root)?;
    let model_general = fs::read(&model_general_path).map_err(|error| {
        format!(
            "could not read model general tables at {}: {error}",
            model_general_path.display()
        )
    })?;
    let general = preserve_company_tables(&files[3].1, &model_general)?;
    files[3].1 = general;

    if company[11] == "S" {
        let (_, model_annexes_path) =
            ctcias::dataset_location(&companies, model_code, "annexes", data_root)?;
        let model_annexes = fs::read(&model_annexes_path).map_err(|error| {
            format!(
                "could not read model annexes at {}: {error}",
                model_annexes_path.display()
            )
        })?;
        crate::contabilidad::anexos::load_keys(&model_annexes)?;
        files[1].1 = model_annexes;
    } else {
        crate::contabilidad::anexos::load_keys(&files[1].1)?;
    }
    crate::contabilidad::ctcier01::validate_template(&files[2].1, &files[0].1)?;
    ctcias::validate_general_table(&files[3].1)?;
    transferencias::validate_template(&files[4].1)?;

    let mut bank_accounts = Vec::new();
    cuentas_bancos::crear(&mut bank_accounts)?;
    cuentas_bancos::validate_csv(&bank_accounts)?;
    files.push(("bank-accounts.csv", bank_accounts));

    for (dataset, filename) in ctcias::PARAMETER_DATASETS {
        let (_, source) = ctcias::dataset_location(&companies, model_code, dataset, data_root)?;
        if source.exists() {
            if !source.is_file() {
                return Err(
                    format!("model parameter path {} is not a file", source.display()).into(),
                );
            }
            let data = fs::read(&source)
                .map_err(|error| format!("could not read {}: {error}", source.display()))?;
            validate_parameter_csv(filename, &data).map_err(|error| {
                format!("invalid {} at {}: {error}", filename, source.display())
            })?;
            files.push((filename, data));
        }
    }

    let mut manifest_writer = csv::Writer::from_writer(Vec::new());
    manifest_writer.write_record(["file", "bytes"])?;
    for (filename, data) in &files {
        manifest_writer.write_record([*filename, data.len().to_string().as_str()])?;
    }
    manifest_writer.flush()?;
    let manifest = manifest_writer.into_inner()?;

    fs::create_dir_all(data_root)?;
    let destination = data_root.join(code);
    if destination.exists() {
        return Err(format!(
            "PCGE 2020 destination {} already exists",
            destination.display()
        )
        .into());
    }
    fs::create_dir(&destination)?;
    let write_result: Result<(), Box<dyn Error>> = (|| {
        for (filename, data) in &files {
            fs::write(destination.join(filename), data)?;
        }
        Ok(())
    })();
    if let Err(error) = write_result {
        if fs::remove_dir_all(&destination).is_err() {
            return Err(format!(
                "failed to write PCGE 2020 model dataset ({error}); incomplete directory could not be removed"
            )
            .into());
        }
        return Err(error);
    }

    if let Err(error) = out.write_all(&manifest).and_then(|()| out.flush()) {
        if fs::remove_dir_all(&destination).is_err() {
            return Err(format!(
                "failed to write PCGE 2020 model manifest ({error}); incomplete directory could not be removed"
            )
            .into());
        }
        return Err(error.into());
    }
    Ok(())
}

fn crear_desde_compania(
    companies: &mut [ctcias::Row],
    code: &str,
    exercise: &str,
    source_code: &str,
    data_root: &Path,
    datasets: &[(&str, &str)],
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    if data_root.as_os_str().is_empty() {
        return Err("data root is required".into());
    }
    let current = ctcias::company_row(companies, code)?[2].clone();
    if !ctcias::valid_year(exercise) {
        return Err("exercise must be a four-digit year".into());
    }
    if exercise <= current.as_str() {
        return Err("new exercise must be later than the current exercise".into());
    }

    let mut files: Vec<(&str, Vec<u8>)> = Vec::new();
    for (dataset, filename) in datasets {
        let (_, source) = ctcias::dataset_location(companies, source_code, dataset, data_root)?;
        let data = fs::read(&source)
            .map_err(|error| format!("could not read {}: {error}", source.display()))?;
        validate_dataset(dataset, filename, &data, &files)
            .map_err(|error| format!("invalid {} at {}: {error}", filename, source.display()))?;
        files.push((filename, data));
    }

    create_exercise(companies, code, exercise, data_root, &files, out)
}

fn create_exercise(
    companies: &mut [ctcias::Row],
    code: &str,
    exercise: &str,
    data_root: &Path,
    files: &[(&str, Vec<u8>)],
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    ctcias::set_exercise(companies, code, exercise)?;
    let mut updated_companies = Vec::new();
    ctcias::write(companies, &mut updated_companies)?;

    let destination = data_root.join(code).join(exercise);
    if destination.exists() {
        return Err(format!(
            "exercise destination {} already exists",
            destination.display()
        )
        .into());
    }
    fs::create_dir_all(data_root.join(code))?;
    fs::create_dir(&destination)?;

    let write_result: Result<(), Box<dyn Error>> = (|| {
        for (filename, data) in files {
            let path = destination.join(filename);
            fs::write(&path, data)
                .map_err(|error| format!("could not write {}: {error}", path.display()))?;
        }
        Ok(())
    })();
    if let Err(error) = write_result {
        return Err(discard_incomplete_exercise(&destination, error));
    }

    if let Err(error) = out.write_all(&updated_companies).and_then(|()| out.flush()) {
        return Err(discard_incomplete_exercise(&destination, error.into()));
    }
    Ok(())
}

fn preserve_company_tables(template: &[u8], company: &[u8]) -> Result<Vec<u8>, Box<dyn Error>> {
    ctcias::validate_general_table(template)?;
    ctcias::validate_general_table(company)?;

    let mut template_reader = csv::Reader::from_reader(template);
    let template_headers = template_reader.headers()?.clone();
    let table_column = template_headers
        .iter()
        .position(|header| header == "TCOD")
        .ok_or("general-table CSV is missing TCOD")?;
    let mut company_reader = csv::Reader::from_reader(company);
    let company_headers = company_reader.headers()?.clone();
    if template_headers != company_headers {
        return Err("PCGE 2020 and company general-table CSV columns must match".into());
    }

    let mut company_rows: BTreeMap<String, Vec<StringRecord>> = BTreeMap::new();
    for row in company_reader.records() {
        let row = row?;
        if is_company_general_table(&row[table_column]) {
            company_rows
                .entry(row[table_column].to_owned())
                .or_default()
                .push(row);
        }
    }

    let mut writer = csv::Writer::from_writer(Vec::new());
    writer.write_record(&template_headers)?;
    let mut emitted_tables = HashSet::new();
    for result in template_reader.records() {
        let row = result?;
        let table = &row[table_column];
        if is_company_general_table(table) {
            if emitted_tables.insert(table.to_owned()) {
                if let Some(company_rows) = company_rows.get(table) {
                    for company_row in company_rows {
                        writer.write_record(company_row)?;
                    }
                }
            }
        } else {
            writer.write_record(&row)?;
        }
    }
    for (table, rows) in company_rows {
        if !emitted_tables.contains(&table) {
            for row in rows {
                writer.write_record(&row)?;
            }
        }
    }
    writer.flush()?;
    let merged = writer.into_inner()?;
    ctcias::validate_general_table(&merged)?;
    Ok(merged)
}

fn is_company_general_table(code: &str) -> bool {
    COMPANY_GENERAL_TABLE_CODES.contains(&code)
}

fn validate_parameter_csv(filename: &str, data: &[u8]) -> Result<(), Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let mut seen = HashSet::new();
    if headers.is_empty()
        || headers
            .iter()
            .any(|header| header.is_empty() || !seen.insert(header))
    {
        return Err(format!("{filename} has empty or duplicate columns").into());
    }
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        if row.len() != headers.len() {
            return Err(format!(
                "{filename} row {} has {} columns; expected {}",
                index + 2,
                row.len(),
                headers.len()
            )
            .into());
        }
    }
    Ok(())
}

fn validate_dataset(
    dataset: &str,
    filename: &str,
    data: &[u8],
    files: &[(&str, Vec<u8>)],
) -> Result<(), Box<dyn Error>> {
    match dataset {
        "accounts" => ctcias::validate_account_csv(data),
        "general-tables" => ctcias::validate_general_table(data),
        "cost-center-transfers" => transferencias::validate_template(data),
        "closing-rules" => ctcier01::validate_template(data, copied_accounts(files)?),
        "bank-accounts" => cuentas_bancos::validate_csv(data),
        "cashflow" => ctfluj01::validate_csv(data),
        "equity-items" => ctpatn01::validate_template(data, copied_accounts(files)?),
        _ => Err(format!("unsupported exercise dataset {filename}").into()),
    }
}

fn copied_accounts<'a>(files: &'a [(&str, Vec<u8>)]) -> Result<&'a [u8], Box<dyn Error>> {
    files
        .first()
        .map(|(_, data)| data.as_slice())
        .ok_or("account chart must precede dependent exercise tables".into())
}

fn discard_incomplete_exercise(destination: &Path, cause: Box<dyn Error>) -> Box<dyn Error> {
    match fs::remove_dir_all(destination) {
        Ok(()) => cause,
        Err(cleanup_error) => format!(
            "{cause}; incomplete exercise directory {} could not be removed: {cleanup_error}",
            destination.display()
        )
        .into(),
    }
}
