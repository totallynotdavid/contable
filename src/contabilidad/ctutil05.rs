use crate::contabilidad::{ctcias, ctcier01, ctfluj01, ctpatn01, cuentas_bancos, transferencias};
use std::{error::Error, fs, io::Write, path::Path};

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

fn crear_desde_compania(
    companies: &mut [ctcias::Row],
    code: &str,
    exercise: &str,
    source_code: &str,
    data_root: &Path,
    datasets: &[(&str, &str)],
    mut out: impl Write,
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
        for (filename, data) in &files {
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
