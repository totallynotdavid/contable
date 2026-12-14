use std::{collections::HashSet, env, error::Error, fs, io::Write, path::Path};

use csv::{ReaderBuilder, StringRecord, Writer};
use time::OffsetDateTime;

const HEADERS: [&str; 12] = [
    "CG_CCOD",
    "CG_CRUC",
    "CG_CSUSU_ENV",
    "CG_CSPSW_ENV",
    "CG_CAPID_ENV",
    "CG_CAPCL_ENV",
    "CG_LNKAPI",
    "CG_LNKSUN",
    "CG_CUSUC",
    "CG_DFECC",
    "CG_CUSUM",
    "CG_DFECM",
];

#[derive(Clone)]
pub(crate) struct ServiceSettings {
    pub(crate) code: String,
    pub(crate) ruc: String,
    pub(crate) sol_username_env: String,
    pub(crate) sol_password_env: String,
    pub(crate) client_id_env: String,
    pub(crate) client_secret_env: String,
    pub(crate) api_url: String,
    pub(crate) token_url: String,
    created_by: String,
    created_date: String,
    modified_by: String,
    modified_date: String,
}

impl ServiceSettings {
    fn blank(code: &str, ruc: &str, actor: &str, date: &str) -> Self {
        Self {
            code: code.to_owned(),
            ruc: ruc.to_owned(),
            sol_username_env: String::new(),
            sol_password_env: String::new(),
            client_id_env: String::new(),
            client_secret_env: String::new(),
            api_url: String::new(),
            token_url: String::new(),
            created_by: actor.to_owned(),
            created_date: date.to_owned(),
            modified_by: actor.to_owned(),
            modified_date: date.to_owned(),
        }
    }

    fn to_record(&self) -> StringRecord {
        StringRecord::from(vec![
            self.code.clone(),
            self.ruc.clone(),
            self.sol_username_env.clone(),
            self.sol_password_env.clone(),
            self.client_id_env.clone(),
            self.client_secret_env.clone(),
            self.api_url.clone(),
            self.token_url.clone(),
            self.created_by.clone(),
            self.created_date.clone(),
            self.modified_by.clone(),
            self.modified_date.clone(),
        ])
    }
}

pub fn plantilla(mut out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut writer = Writer::from_writer(&mut out);
    writer.write_record(HEADERS)?;
    writer.flush()?;
    Ok(())
}

pub fn listar(
    path: &Path,
    ruc_filter: Option<String>,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let rows = read_settings(path)?;
    let filter = ruc_filter.as_deref().map(str::trim);
    if let Some(ruc) = filter {
        validate_ruc(ruc)?;
    }
    let mut writer = Writer::from_writer(&mut out);
    writer.write_record(HEADERS)?;
    for row in rows
        .iter()
        .filter(|row| filter.is_none_or(|ruc| row.ruc == ruc))
    {
        writer.write_record(row.to_record().iter())?;
    }
    writer.flush()?;
    Ok(())
}

pub fn guardar(
    input: &Path,
    output: &Path,
    ruc: &str,
    sol_username_env: &str,
    sol_password_env: &str,
    client_id_env: &str,
    client_secret_env: &str,
    api_url: &str,
    token_url: &str,
    actor: &str,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let ruc = ruc.trim();
    validate_ruc(ruc)?;
    let actor = actor.trim();
    validate_actor(actor)?;
    validate_env_name(sol_username_env, "SOL username")?;
    validate_env_name(sol_password_env, "SOL password")?;
    validate_env_name(client_id_env, "API client id")?;
    validate_env_name(client_secret_env, "API client secret")?;
    validate_env_value(sol_username_env)?;
    validate_env_value(sol_password_env)?;
    let api_url = optional_value(api_url).unwrap_or(crate::sunat_consulta_cpe::DEFAULT_API_BASE);
    let token_url =
        optional_value(token_url).unwrap_or(crate::sunat_consulta_cpe::DEFAULT_TOKEN_BASE);
    let client_id = env_value(client_id_env)?;
    let client_secret = env_value(client_secret_env)?;
    let mut rows = if input == Path::new("-") {
        Vec::new()
    } else {
        read_settings(input)?
    };
    let date = OffsetDateTime::now_utc().date().to_string();
    let mut consut = ServiceSettings::blank("CONSUT", ruc, actor, &date);
    consut.sol_username_env = sol_username_env.to_owned();
    consut.sol_password_env = sol_password_env.to_owned();
    consut.client_id_env = client_id_env.to_owned();
    consut.client_secret_env = client_secret_env.to_owned();
    consut.api_url = api_url.to_owned();
    consut.token_url = token_url.to_owned();
    upsert(&mut rows, consut);

    let data = encode_settings(&rows)?;
    match fs::symlink_metadata(output) {
        Ok(_) => return Err(format!("output file already exists: {}", output.display()).into()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => return Err(error.into()),
    }
    let parent = output
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    if !parent.is_dir() {
        return Err(format!("output parent is not a directory: {}", parent.display()).into());
    }
    crate::sunat_consulta_cpe::validar_credenciales_api_con(
        &client_id,
        &client_secret,
        Some(api_url),
        Some(token_url),
        Vec::new(),
    )?;
    let inputs = if input == Path::new("-") {
        Vec::new()
    } else {
        vec![input]
    };
    crate::contabilidad::comprobantes::write_new_files(&[(output, &data)], &inputs)?;

    let mut writer = Writer::from_writer(&mut out);
    writer.write_record(["settings_file", "company_ruc", "service_rows", "status"])?;
    writer.write_record([output.to_string_lossy().as_ref(), ruc, "1", "saved"])?;
    writer.flush()?;
    Ok(())
}

pub fn validar_settings(path: &Path, ruc: &str, out: impl Write) -> Result<(), Box<dyn Error>> {
    let settings = find_service(&read_settings(path)?, "CONSUT", ruc)?;
    validate_env_value(&settings.sol_username_env)?;
    validate_env_value(&settings.sol_password_env)?;
    let client_id = env_value(&settings.client_id_env)?;
    let client_secret = env_value(&settings.client_secret_env)?;
    crate::sunat_consulta_cpe::validar_credenciales_api_con(
        &client_id,
        &client_secret,
        optional_value(&settings.api_url),
        optional_value(&settings.token_url),
        out,
    )
}

pub fn validar(out: impl Write) -> Result<(), Box<dyn Error>> {
    crate::sunat_consulta_cpe::validar_credenciales_api(out)
}

pub(crate) fn service_from_environment(
    code: &str,
    ruc: &str,
) -> Result<Option<ServiceSettings>, Box<dyn Error>> {
    let path = match env::var_os("CONTAB_SUNAT_SETTINGS_CSV") {
        Some(path) => path,
        None => return Ok(None),
    };
    let rows = read_settings(Path::new(&path))?;
    Ok(Some(find_service(&rows, code, ruc)?))
}

pub(crate) fn required_env_value(name: &str) -> Result<String, Box<dyn Error>> {
    env_value(name)
}

fn find_service(
    rows: &[ServiceSettings],
    code: &str,
    ruc: &str,
) -> Result<ServiceSettings, Box<dyn Error>> {
    let ruc = ruc.trim();
    validate_ruc(ruc)?;
    rows.iter()
        .find(|row| row.code == code && row.ruc == ruc)
        .cloned()
        .ok_or_else(|| format!("CTPRXM settings have no {code} row for company RUC {ruc}").into())
}

fn read_settings(path: &Path) -> Result<Vec<ServiceSettings>, Box<dyn Error>> {
    let mut reader = ReaderBuilder::new().flexible(false).from_path(path)?;
    let headers = reader.headers()?.clone();
    if headers.iter().collect::<Vec<_>>() != HEADERS {
        return Err("CTPRXM settings CSV has an unexpected header".into());
    }
    let mut rows = Vec::new();
    let mut keys = HashSet::new();
    for (index, record) in reader.records().enumerate() {
        let record = record?;
        let row_number = index + 2;
        let settings = from_record(&record, row_number)?;
        if !keys.insert((settings.code.clone(), settings.ruc.clone())) {
            return Err(format!(
                "CTPRXM settings row {row_number} duplicates {}/{}",
                settings.code, settings.ruc
            )
            .into());
        }
        rows.push(settings);
    }
    Ok(rows)
}

fn from_record(
    record: &StringRecord,
    row_number: usize,
) -> Result<ServiceSettings, Box<dyn Error>> {
    let row = ServiceSettings {
        code: record[0].trim().to_owned(),
        ruc: record[1].trim().to_owned(),
        sol_username_env: record[2].trim().to_owned(),
        sol_password_env: record[3].trim().to_owned(),
        client_id_env: record[4].trim().to_owned(),
        client_secret_env: record[5].trim().to_owned(),
        api_url: record[6].trim().to_owned(),
        token_url: record[7].trim().to_owned(),
        created_by: record[8].trim().to_owned(),
        created_date: record[9].trim().to_owned(),
        modified_by: record[10].trim().to_owned(),
        modified_date: record[11].trim().to_owned(),
    };
    validate_record(&row).map_err(|error| format!("CTPRXM settings row {row_number}: {error}"))?;
    Ok(row)
}

fn validate_record(row: &ServiceSettings) -> Result<(), Box<dyn Error>> {
    if row.code != "CONAPI" && row.code != "CONSUT" {
        return Err("CG_CCOD must be CONAPI or CONSUT".into());
    }
    validate_ruc(&row.ruc)?;
    validate_optional_env_name(&row.sol_username_env, "CG_CSUSU_ENV")?;
    validate_optional_env_name(&row.sol_password_env, "CG_CSPSW_ENV")?;
    validate_optional_env_name(&row.client_id_env, "CG_CAPID_ENV")?;
    validate_optional_env_name(&row.client_secret_env, "CG_CAPCL_ENV")?;
    validate_width(&row.api_url, 100, "CG_LNKAPI")?;
    validate_width(&row.token_url, 100, "CG_LNKSUN")?;
    validate_actor(&row.created_by)?;
    validate_actor(&row.modified_by)?;
    validate_date(&row.created_date)?;
    validate_date(&row.modified_date)?;
    if row.code == "CONSUT"
        && (row.sol_username_env.is_empty()
            || row.sol_password_env.is_empty()
            || row.client_id_env.is_empty()
            || row.client_secret_env.is_empty())
    {
        return Err("CONSUT requires SOL and OAuth environment-variable names".into());
    }
    if row.code == "CONAPI" && (row.sol_username_env.is_empty() || row.sol_password_env.is_empty())
    {
        return Err("CONAPI requires SOL environment-variable names".into());
    }
    Ok(())
}

fn upsert(rows: &mut Vec<ServiceSettings>, mut replacement: ServiceSettings) {
    if let Some(existing) = rows
        .iter_mut()
        .find(|row| row.code == replacement.code && row.ruc == replacement.ruc)
    {
        replacement.created_by = existing.created_by.clone();
        replacement.created_date = existing.created_date.clone();
        *existing = replacement;
    } else {
        rows.push(replacement);
    }
}

fn encode_settings(rows: &[ServiceSettings]) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut writer = Writer::from_writer(Vec::new());
    writer.write_record(HEADERS)?;
    for row in rows {
        validate_record(row)?;
        writer.write_record(row.to_record().iter())?;
    }
    writer.flush()?;
    Ok(writer.into_inner()?)
}

fn validate_ruc(ruc: &str) -> Result<(), Box<dyn Error>> {
    if ruc.len() != 11 || !ruc.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err("company RUC must contain 11 digits".into());
    }
    Ok(())
}

fn validate_actor(actor: &str) -> Result<(), Box<dyn Error>> {
    if actor.trim().is_empty() {
        return Err("audit user must not be empty".into());
    }
    validate_width(actor, 5, "audit user")
}

fn validate_width(value: &str, max: usize, field: &str) -> Result<(), Box<dyn Error>> {
    if value.len() > max || value.chars().any(char::is_control) {
        return Err(
            format!("{field} must contain at most {max} bytes without control characters").into(),
        );
    }
    Ok(())
}

fn validate_date(date: &str) -> Result<(), Box<dyn Error>> {
    time::Date::parse(
        date,
        &time::format_description::parse_borrowed::<1>("[year]-[month]-[day]")?,
    )?;
    Ok(())
}

fn validate_env_name(name: &str, field: &str) -> Result<(), Box<dyn Error>> {
    if name.is_empty()
        || !(name.as_bytes()[0].is_ascii_alphabetic() || name.as_bytes()[0] == b'_')
        || !name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
        || name.len() > 100
    {
        return Err(format!("{field} environment-variable name is invalid").into());
    }
    Ok(())
}

fn validate_optional_env_name(name: &str, field: &str) -> Result<(), Box<dyn Error>> {
    if !name.is_empty() {
        validate_env_name(name, field)?;
    }
    Ok(())
}

fn validate_env_value(name: &str) -> Result<(), Box<dyn Error>> {
    let value = env_value(name)?;
    if value.trim().is_empty() {
        return Err(format!("environment variable {name} is empty").into());
    }
    Ok(())
}

fn env_value(name: &str) -> Result<String, Box<dyn Error>> {
    if name.is_empty() {
        return Err("credential environment-variable name is empty".into());
    }
    let value = env::var(name).map_err(|_| format!("environment variable {name} is not set"))?;
    if value.trim().is_empty() {
        return Err(format!("environment variable {name} is empty").into());
    }
    Ok(value)
}

fn optional_value(value: &str) -> Option<&str> {
    let value = value.trim();
    (!value.is_empty() && value != "-").then_some(value)
}
