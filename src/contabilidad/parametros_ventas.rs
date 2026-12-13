use crate::contabilidad::{
    anexos, ctutil22, plan_de_cuentas, subdiarios, tipo_cambio, tipos_documento,
};
use std::{
    collections::{HashMap, HashSet},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

const CTUTIL50_UPDATE_HEADERS: [&str; 5] = [
    "parameter_group",
    "record_key",
    "parameter_field",
    "source_account",
    "target_account",
];

#[derive(Clone, Copy)]
enum Catalogo {
    CuentasPorCobrar,
    Documentos,
    Subdiarios,
    Parametros,
    Ingresos,
    Inafectos,
    TasasIgv,
    TasasIsc,
}

impl Catalogo {
    fn parse(value: &str) -> Result<Self, Box<dyn Error>> {
        match value {
            "cuentas" => Ok(Self::CuentasPorCobrar),
            "documentos" => Ok(Self::Documentos),
            "subdiarios" => Ok(Self::Subdiarios),
            "parametros" => Ok(Self::Parametros),
            "ingresos" => Ok(Self::Ingresos),
            "inafectos" => Ok(Self::Inafectos),
            "tasas-igv" => Ok(Self::TasasIgv),
            "tasas-isc" => Ok(Self::TasasIsc),
            _ => Err("catalog must be cuentas, documentos, subdiarios, parametros, ingresos, inafectos, tasas-igv, or tasas-isc".into()),
        }
    }

    fn headers(self) -> &'static [&'static str] {
        match self {
            Self::CuentasPorCobrar => &["account", "currency"],
            Self::Documentos => &["document_type", "side"],
            Self::Subdiarios => &[
                "subjournal",
                "igv_rate",
                "register_column",
                "pdb_destination",
                "external_sale",
            ],
            Self::Parametros => &[
                "igv_account",
                "isc_account",
                "other_non_base_account",
                "discount_account",
                "voided_client",
                "generic_client",
            ],
            Self::Ingresos => &["account", "sales_type"],
            Self::Inafectos => &["account"],
            Self::TasasIgv | Self::TasasIsc => &["code", "rate"],
        }
    }

    fn key(self) -> Option<usize> {
        match self {
            Self::Parametros => None,
            _ => Some(0),
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::CuentasPorCobrar => "receivable accounts",
            Self::Documentos => "sales document types",
            Self::Subdiarios => "sales subjournals",
            Self::Parametros => "sales settings",
            Self::Ingresos => "sales accounts",
            Self::Inafectos => "unaffected sales accounts",
            Self::TasasIgv => "IGV rates",
            Self::TasasIsc => "ISC rates",
        }
    }
}

fn validate_row(kind: Catalogo, fields: &[String], row: usize) -> Result<(), Box<dyn Error>> {
    if fields.len() != kind.headers().len() {
        return Err(format!("row {row}: expected {} fields", kind.headers().len()).into());
    }
    let required = |index: usize, label: &str| -> Result<(), Box<dyn Error>> {
        if fields[index].trim().is_empty() {
            return Err(format!("row {row}: {label} is required").into());
        }
        Ok(())
    };
    match kind {
        Catalogo::CuentasPorCobrar => {
            validate_account_code(&fields[0], row)?;
            if !fields[0].starts_with("12") && !fields[0].starts_with("13") {
                return Err(
                    format!("row {row}: receivable account must start with 12 or 13").into(),
                );
            }
            if !matches!(fields[1].as_str(), "MN" | "US") {
                return Err(format!("row {row}: currency must be MN or US").into());
            }
        }
        Catalogo::Documentos => {
            required(0, "document type")?;
            if !matches!(fields[1].as_str(), "D" | "H") {
                return Err(format!("row {row}: side must be D or H").into());
            }
        }
        Catalogo::Subdiarios => {
            required(0, "subjournal")?;
            if fields[0].len() > 2 || !fields[0].bytes().all(|byte| byte.is_ascii_alphanumeric()) {
                return Err(format!(
                    "row {row}: subjournal must contain one or two letters or digits"
                )
                .into());
            }
            required(2, "register column")?;
            if !fields[1].is_empty() {
                validate_rate(&fields[1], row, "IGV rate")?;
            }
            if !matches!(fields[4].as_str(), "S" | "N") {
                return Err(format!("row {row}: external_sale must be S or N").into());
            }
        }
        Catalogo::Parametros => {
            required(0, "IGV account")?;
            required(5, "generic client")?;
        }
        Catalogo::Ingresos => {
            validate_sales_account(&fields[0], row)?;
            if !matches!(
                fields[1].as_str(),
                "" | "EXONERADA" | "INAFECTA" | "EXPORTACION"
            ) {
                return Err(format!(
                    "row {row}: sales_type must be blank, EXONERADA, INAFECTA, or EXPORTACION"
                )
                .into());
            }
        }
        Catalogo::Inafectos => validate_sales_account(&fields[0], row)?,
        Catalogo::TasasIgv | Catalogo::TasasIsc => {
            required(0, "rate code")?;
            if !fields[0].bytes().all(|byte| byte.is_ascii_digit())
                || fields[0].parse::<u32>().unwrap_or(0) == 0
            {
                return Err(format!("row {row}: rate code must be a positive number").into());
            }
            validate_rate(&fields[1], row, "rate")?;
        }
    }
    Ok(())
}

fn validate_rate(value: &str, row: usize, label: &str) -> Result<(), Box<dyn Error>> {
    let rate = percentage_units(value).map_err(|error| format!("row {row}: {label}: {error}"))?;
    if rate > 100 * tipo_cambio::RATE_SCALE {
        return Err(format!("row {row}: {label} cannot exceed 100").into());
    }
    Ok(())
}

fn percentage_units(value: &str) -> Result<i128, Box<dyn Error>> {
    let (whole, fraction) = value.split_once('.').unwrap_or((value, ""));
    let valid_decimal = !whole.is_empty()
        && whole.bytes().all(|byte| byte.is_ascii_digit())
        && fraction.len() <= 7
        && fraction.bytes().all(|byte| byte.is_ascii_digit())
        && !value.ends_with('.');
    if valid_decimal
        && whole.bytes().all(|byte| byte == b'0')
        && fraction.bytes().all(|byte| byte == b'0')
    {
        return Ok(0);
    }
    tipo_cambio::rate_units(value)
}

fn validate_account_code(value: &str, row: usize) -> Result<(), Box<dyn Error>> {
    if value.is_empty() || value.len() > 8 || !value.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(format!("row {row}: account must contain one to eight digits").into());
    }
    Ok(())
}

fn validate_sales_account(value: &str, row: usize) -> Result<(), Box<dyn Error>> {
    validate_account_code(value, row)?;
    if !value.starts_with('7') {
        return Err(format!("row {row}: sales account must be in element 7").into());
    }
    Ok(())
}

fn read(kind: Catalogo, path: &Path) -> Result<Vec<Vec<String>>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    if reader.headers()?.iter().ne(kind.headers().iter().copied()) {
        return Err(format!(
            "{} columns must be {}",
            kind.name(),
            kind.headers().join(",")
        )
        .into());
    }
    let mut rows = Vec::new();
    let mut keys = HashSet::new();
    for (index, record) in reader.records().enumerate() {
        let record = record?;
        let fields: Vec<_> = record.iter().map(str::to_owned).collect();
        validate_row(kind, &fields, index + 2).map_err(|error| error.to_string())?;
        if let Some(key) = kind.key().map(|column| fields[column].clone()) {
            if !keys.insert(key.clone()) {
                return Err(format!("row {}: duplicate key {key}", index + 2).into());
            }
        }
        rows.push(fields);
    }
    if matches!(kind, Catalogo::Parametros) && rows.len() > 1 {
        return Err("sales settings CSV must have at most one row".into());
    }
    Ok(rows)
}

fn write(kind: Catalogo, rows: &[Vec<String>], out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(kind.headers())?;
    for row in rows {
        writer.write_record(row)?;
    }
    writer.flush()?;
    Ok(())
}

pub fn inicializar(catalog: &str, out: impl Write) -> Result<(), Box<dyn Error>> {
    write(Catalogo::parse(catalog)?, &[], out)
}

pub fn listar(
    catalog: &str,
    path: &Path,
    query: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let kind = Catalogo::parse(catalog)?;
    let query = query.to_lowercase();
    let rows = read(kind, path)?
        .into_iter()
        .filter(|row| {
            query.is_empty()
                || row
                    .iter()
                    .any(|field| field.to_lowercase().contains(&query))
        })
        .collect::<Vec<_>>();
    write(kind, &rows, out)
}

pub fn agregar(
    catalog: &str,
    path: &Path,
    fields: &[String],
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let kind = Catalogo::parse(catalog)?;
    validate_row(kind, fields, 2)?;
    let mut rows = read(kind, path)?;
    if let Some(key_column) = kind.key() {
        let key = &fields[key_column];
        if rows.iter().any(|row| row[key_column] == key.as_str()) {
            return Err(format!("duplicate key {key}").into());
        }
    } else if !rows.is_empty() {
        return Err("sales settings already exist; use configurar".into());
    }
    rows.push(fields.to_vec());
    write(kind, &rows, out)
}

pub fn modificar(
    catalog: &str,
    path: &Path,
    key: &str,
    fields: &[String],
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let kind = Catalogo::parse(catalog)?;
    let key_column = kind.key().ok_or("sales settings use configurar")?;
    validate_row(kind, fields, 2)?;
    let mut rows = read(kind, path)?;
    let index = rows
        .iter()
        .position(|row| row[key_column] == key)
        .ok_or("catalog key not found")?;
    if rows
        .iter()
        .enumerate()
        .any(|(other, row)| other != index && row[key_column] == fields[key_column])
    {
        return Err("modified key already exists".into());
    }
    rows[index] = fields.to_vec();
    write(kind, &rows, out)
}

pub fn eliminar(
    catalog: &str,
    path: &Path,
    key: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let kind = Catalogo::parse(catalog)?;
    let key_column = kind.key().ok_or("sales settings cannot be deleted")?;
    let mut rows = read(kind, path)?;
    let index = rows
        .iter()
        .position(|row| row[key_column] == key)
        .ok_or("catalog key not found")?;
    rows.remove(index);
    write(kind, &rows, out)
}

pub fn configurar(path: &Path, fields: &[String], out: impl Write) -> Result<(), Box<dyn Error>> {
    let kind = Catalogo::Parametros;
    validate_row(kind, fields, 2)?;
    let mut rows = read(kind, path)?;
    rows.clear();
    rows.push(fields.to_vec());
    write(kind, &rows, out)
}

pub fn aplicar_equivalencias(
    settings_path: &Path,
    updates_path: &Path,
    equivalences_path: &Path,
    source_accounts_path: &Path,
    target_accounts_path: &Path,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let kind = Catalogo::Parametros;
    let mut settings = read(kind, settings_path)?;
    if settings.len() != 1 {
        return Err("sales settings must contain exactly one row".into());
    }

    let source_chart = plan_de_cuentas::load_account_settings(&fs::read(source_accounts_path)?)?;
    let target_chart = plan_de_cuentas::load_account_settings(&fs::read(target_accounts_path)?)?;
    let equivalences =
        ctutil22::load_equivalences(equivalences_path, &source_chart, &target_chart)?;
    let mut reader = csv::ReaderBuilder::new()
        .trim(csv::Trim::All)
        .from_path(updates_path)?;
    if reader.headers()?.iter().ne(CTUTIL50_UPDATE_HEADERS) {
        return Err(format!(
            "CTUTIL50 update columns must be {}",
            CTUTIL50_UPDATE_HEADERS.join(",")
        )
        .into());
    }

    let mut updated_fields = HashSet::new();
    for (index, result) in reader.records().enumerate() {
        let row = result?;
        let line = index + 2;
        if row.len() != CTUTIL50_UPDATE_HEADERS.len() || row.iter().any(str::is_empty) {
            return Err(format!("row {line}: all CTUTIL50 update fields are required").into());
        }
        if row.get(0) != Some("sales_56") {
            continue;
        }
        if row.get(1) != Some("settings") {
            return Err(format!("row {line}: sales settings record_key must be settings").into());
        }
        let field_index = match row.get(2).unwrap_or_default() {
            "igv_account" => 0,
            "isc_account" => 1,
            "other_non_base_account" => 2,
            "discount_account" => 3,
            field => {
                return Err(format!("row {line}: unsupported sales account field {field}").into());
            }
        };
        if !updated_fields.insert(field_index) {
            return Err(format!("row {line}: duplicate sales setting field").into());
        }
        if settings[0][field_index] != row[3] {
            return Err(format!(
                "row {line}: source_account does not match the current {} value",
                &row[2]
            )
            .into());
        }
        let mapped_target = equivalences
            .get(&row[3])
            .ok_or_else(|| format!("row {line}: source account {} has no equivalence", &row[3]))?;
        if mapped_target != &row[4] {
            return Err(format!(
                "row {line}: target_account {} does not match CTUTIL22 equivalence {}",
                &row[4], mapped_target
            )
            .into());
        }
        settings[0][field_index] = row[4].to_string();
    }

    validate_row(kind, &settings[0], 2)?;
    write(kind, &settings, out)
}

pub fn validar(
    receivable_accounts_path: &Path,
    documents_path: &Path,
    subjournals_path: &Path,
    settings_path: &Path,
    sales_accounts_path: &Path,
    unaffected_accounts_path: &Path,
    igv_rates_path: &Path,
    isc_rates_path: &Path,
    accounts_path: &Path,
    annexes_path: &Path,
    document_types_path: &Path,
    subjournal_catalog_path: &Path,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let receivable_accounts = read(Catalogo::CuentasPorCobrar, receivable_accounts_path)?;
    let documents = read(Catalogo::Documentos, documents_path)?;
    let subjournals = read(Catalogo::Subdiarios, subjournals_path)?;
    let settings = read(Catalogo::Parametros, settings_path)?;
    let sales_accounts = read(Catalogo::Ingresos, sales_accounts_path)?;
    let unaffected_accounts = read(Catalogo::Inafectos, unaffected_accounts_path)?;
    let igv_rates = read(Catalogo::TasasIgv, igv_rates_path)?;
    let isc_rates = read(Catalogo::TasasIsc, isc_rates_path)?;
    if settings.len() != 1 {
        return Err("sales settings must contain exactly one row".into());
    }

    let account_settings = plan_de_cuentas::load_account_settings(&fs::read(accounts_path)?)?;
    let annex_keys = anexos::load_keys(&fs::read(annexes_path)?)?;
    let document_names = tipos_documento::load_names(document_types_path, "06")?;
    let subjournal_names = subdiarios::load_names(subjournal_catalog_path)?;
    for (index, row) in receivable_accounts.iter().enumerate() {
        require_account(&account_settings, &row[0], index + 2)?;
    }
    for (index, row) in documents.iter().enumerate() {
        if !document_names.contains_key(&row[0]) {
            return Err(format!(
                "row {}: unknown Table 06 document type {}",
                index + 2,
                row[0]
            )
            .into());
        }
    }
    for (index, row) in subjournals.iter().enumerate() {
        if !subjournal_names.contains_key(&row[0]) {
            return Err(
                format!("row {}: unknown Table 02 subjournal {}", index + 2, row[0]).into(),
            );
        }
    }
    for (catalog, rows) in [
        ("sales accounts", &sales_accounts),
        ("unaffected sales accounts", &unaffected_accounts),
    ] {
        for (index, row) in rows.iter().enumerate() {
            require_account(&account_settings, &row[0], index + 2)
                .map_err(|error| format!("{catalog}: {error}"))?;
        }
    }
    let settings = &settings[0];
    for (label, code) in [
        ("IGV account", settings[0].as_str()),
        ("ISC account", settings[1].as_str()),
        ("other non-base account", settings[2].as_str()),
        ("discount account", settings[3].as_str()),
    ] {
        if !code.is_empty() {
            require_account(&account_settings, code, 2)
                .map_err(|error| format!("sales settings {label}: {error}"))?;
        }
    }
    for (label, code) in [
        ("voided client", settings[4].as_str()),
        ("generic client", settings[5].as_str()),
    ] {
        if !code.is_empty() && !annex_keys.contains(&("C".to_owned(), code.to_owned())) {
            return Err(format!("sales settings: unknown customer {label} {code}").into());
        }
    }
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(["catalog", "rows", "valid"])?;
    for (catalog, count) in [
        ("receivable_accounts", receivable_accounts.len()),
        ("documents", documents.len()),
        ("subjournals", subjournals.len()),
        ("settings", 1),
        ("sales_accounts", sales_accounts.len()),
        ("unaffected_accounts", unaffected_accounts.len()),
        ("igv_rates", igv_rates.len()),
        ("isc_rates", isc_rates.len()),
    ] {
        writer.write_record([catalog, &count.to_string(), "S"])?;
    }
    writer.flush()?;
    Ok(())
}

fn require_account(
    accounts: &HashMap<String, plan_de_cuentas::AccountSettings>,
    code: &str,
    row: usize,
) -> Result<(), Box<dyn Error>> {
    let account = accounts
        .get(code)
        .ok_or_else(|| format!("row {row}: unknown account {code}"))?;
    if account.kind == "X" {
        return Err(format!("row {row}: title account {code} cannot be used here").into());
    }
    Ok(())
}
