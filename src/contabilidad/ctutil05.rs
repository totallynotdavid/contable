use crate::contabilidad::{ctcias, ctcier01, cuentas_bancos, transferencias};
use std::{error::Error, fs, io::Write, path::Path};

pub fn crear_ejercicio(
    companies_path: &Path,
    code: &str,
    exercise: &str,
    data_root: &Path,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    if data_root.as_os_str().is_empty() {
        return Err("data root is required".into());
    }

    let mut companies = ctcias::read(companies_path)?;
    let company = ctcias::company_row(&companies, code)?;
    let current_exercise = company[2].clone();
    if !ctcias::valid_year(exercise) {
        return Err("exercise must be a four-digit year".into());
    }
    if exercise <= current_exercise.as_str() {
        return Err("new exercise must be later than the current exercise".into());
    }

    let mut files: Vec<(&str, Vec<u8>)> = Vec::new();
    for (dataset, filename) in [
        ("accounts", "accounts.csv"),
        ("general-tables", "CTG.csv"),
        ("cost-center-transfers", "transferencias.csv"),
        ("closing-rules", "closing.csv"),
        ("bank-accounts", "bank-accounts.csv"),
    ] {
        let (_, source) = ctcias::dataset_location(&companies, code, dataset, data_root)?;
        let data = fs::read(&source)
            .map_err(|error| format!("could not read {}: {error}", source.display()))?;
        let validation = match dataset {
            "accounts" => ctcias::validate_account_csv(&data),
            "general-tables" => ctcias::validate_general_table(&data),
            "cost-center-transfers" => transferencias::validate_template(&data),
            "closing-rules" => ctcier01::validate_template(&data, &files[0].1),
            "bank-accounts" => cuentas_bancos::validate_csv(&data),
            _ => unreachable!(),
        };
        validation.map_err(|error| format!("invalid {filename}: {error}"))?;
        files.push((filename, data));
    }

    ctcias::set_exercise(&mut companies, code, exercise)?;
    let mut updated_companies = Vec::new();
    ctcias::write(&companies, &mut updated_companies)?;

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
