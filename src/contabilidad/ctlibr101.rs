use crate::vouchers::column;
use std::{error::Error, io::Write, path::Path};

const HEADERS: [&str; 6] = [
    "code",
    "name",
    "calculation_type",
    "formula",
    "subjournals",
    "accounts",
];

#[derive(Clone)]
pub(crate) struct Rubric {
    pub(crate) code: String,
    pub(crate) name: String,
    pub(crate) calculation_type: String,
    pub(crate) formula: String,
    pub(crate) subjournals: String,
    pub(crate) accounts: String,
}

pub fn crear(out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(HEADERS)?;
    writer.flush()?;
    Ok(())
}

pub fn listar(path: &Path, out: impl Write) -> Result<(), Box<dyn Error>> {
    write_rubrics(load(path)?, out)
}

pub fn consultar(path: &Path, query: &str, out: impl Write) -> Result<(), Box<dyn Error>> {
    let query = query.to_lowercase();
    let rubrics = load(path)?;
    let selected = rubrics.into_iter().filter(|rubric| {
        query.is_empty()
            || rubric.code.to_lowercase().contains(&query)
            || rubric.name.to_lowercase().contains(&query)
    });
    write_rubrics(selected, out)
}

pub fn agregar(
    path: &Path,
    code: &str,
    name: &str,
    calculation_type: &str,
    formula: &str,
    subjournals: &str,
    accounts: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let rubric = Rubric {
        code: code.to_owned(),
        name: name.to_owned(),
        calculation_type: calculation_type.to_owned(),
        formula: formula.to_owned(),
        subjournals: subjournals.to_owned(),
        accounts: accounts.to_owned(),
    };
    validate(&rubric)?;
    let mut rubrics = load(path)?;
    if rubrics.iter().any(|existing| existing.code == code) {
        return Err(format!("duplicate cost rubric {code}").into());
    }
    rubrics.push(rubric);
    write_rubrics(rubrics, out)
}

pub fn modificar(
    path: &Path,
    code: &str,
    name: &str,
    calculation_type: &str,
    formula: &str,
    subjournals: &str,
    accounts: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let rubric = Rubric {
        code: code.to_owned(),
        name: name.to_owned(),
        calculation_type: calculation_type.to_owned(),
        formula: formula.to_owned(),
        subjournals: subjournals.to_owned(),
        accounts: accounts.to_owned(),
    };
    validate(&rubric)?;
    let mut rubrics = load(path)?;
    let current = rubrics
        .iter_mut()
        .find(|existing| existing.code == code)
        .ok_or("unknown cost rubric")?;
    *current = rubric;
    write_rubrics(rubrics, out)
}

pub fn eliminar(path: &Path, code: &str, out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut rubrics = load(path)?;
    let before = rubrics.len();
    rubrics.retain(|rubric| rubric.code != code);
    if rubrics.len() == before {
        return Err("unknown cost rubric".into());
    }
    write_rubrics(rubrics, out)
}

pub(crate) fn load(path: &Path) -> Result<Vec<Rubric>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    if headers.iter().ne(HEADERS) {
        return Err("cost rubric CSV columns must be code,name,calculation_type,formula,subjournals,accounts".into());
    }
    let code = column(&headers, "code")?;
    let name = column(&headers, "name")?;
    let calculation_type = column(&headers, "calculation_type")?;
    let formula = column(&headers, "formula")?;
    let subjournals = column(&headers, "subjournals")?;
    let accounts = column(&headers, "accounts")?;
    let mut rubrics = Vec::new();
    for row in reader.records() {
        let row = row?;
        let rubric = Rubric {
            code: row[code].to_owned(),
            name: row[name].to_owned(),
            calculation_type: row[calculation_type].to_owned(),
            formula: row[formula].to_owned(),
            subjournals: row[subjournals].to_owned(),
            accounts: row[accounts].to_owned(),
        };
        validate(&rubric)?;
        if rubrics
            .iter()
            .any(|existing: &Rubric| existing.code == rubric.code)
        {
            return Err(format!("duplicate cost rubric {}", rubric.code).into());
        }
        rubrics.push(rubric);
    }
    Ok(rubrics)
}

fn validate(rubric: &Rubric) -> Result<(), Box<dyn Error>> {
    if rubric.code.is_empty()
        || rubric.code.len() > 8
        || !rubric.code.bytes().all(|byte| byte.is_ascii_alphanumeric())
    {
        return Err("cost rubric code must contain one to eight letters or digits".into());
    }
    if rubric.name.trim().is_empty() || rubric.name.chars().count() > 120 {
        return Err("cost rubric name must contain 1 to 120 characters".into());
    }
    match rubric.calculation_type.as_str() {
        "FIL" => {
            if !rubric.formula.trim().is_empty() {
                return Err("filter rubrics cannot have a formula".into());
            }
            validate_code_list(&rubric.subjournals, "subjournal")?;
            validate_code_list(&rubric.accounts, "account")?;
        }
        "FOR" => {
            if rubric.formula.trim().is_empty() {
                return Err("formula rubrics need a formula".into());
            }
            if !rubric.subjournals.trim().is_empty() || !rubric.accounts.trim().is_empty() {
                return Err("formula rubrics cannot have subjournal or account filters".into());
            }
        }
        _ => return Err("calculation type must be FIL or FOR".into()),
    }
    Ok(())
}

fn validate_code_list(value: &str, label: &str) -> Result<(), Box<dyn Error>> {
    if value == "*" {
        return Ok(());
    }
    if value.is_empty() {
        return Err(format!("{label} filter must be * or a pipe-separated code list").into());
    }
    let mut seen = std::collections::HashSet::new();
    for code in value.split('|') {
        if code.is_empty()
            || code.len() > 16
            || !code.bytes().all(|byte| byte.is_ascii_alphanumeric())
            || !seen.insert(code)
        {
            return Err(format!("invalid or repeated {label} code {code}").into());
        }
    }
    Ok(())
}

pub(crate) fn write_rubrics(
    rubrics: impl IntoIterator<Item = Rubric>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(HEADERS)?;
    for rubric in rubrics {
        writer.write_record([
            rubric.code,
            rubric.name,
            rubric.calculation_type,
            rubric.formula,
            rubric.subjournals,
            rubric.accounts,
        ])?;
    }
    writer.flush()?;
    Ok(())
}
