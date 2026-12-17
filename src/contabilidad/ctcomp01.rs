use crate::contabilidad::importes::{cents, money};
use crate::contabilidad::{
    anexos, ctutil50, plan_de_cuentas, subdiarios, tipo_cambio, tipos_documento,
};
use crate::vouchers::{column, deleted};
use std::{
    collections::{HashMap, HashSet},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

pub const FORMATO81_COLUMNAS: [&str; 9] = [
    "BASCOL1", "BASCOL2", "BASCOL3", "ISC", "OTROST", "CPAGOND", "DETRAC", "RETIR15", "ICBPER",
];
const FORMATO81_DEFAULTS: [&str; 9] = ["S", "S", "S", "S", "S", "S", "S", "N", "N"];

#[derive(Clone, Copy)]
enum Catalogo {
    Cuentas,
    Documentos,
    Subdiarios,
    SubdiariosContado,
    CuentasContado,
    DocumentosContado,
    Parametros,
    Inafectos,
    OtrosImpuestos,
    Formato81,
}

impl Catalogo {
    fn parse(value: &str) -> Result<Self, Box<dyn Error>> {
        match value {
            "cuentas" => Ok(Self::Cuentas),
            "documentos" => Ok(Self::Documentos),
            "subdiarios" => Ok(Self::Subdiarios),
            "subdiarios-contado" => Ok(Self::SubdiariosContado),
            "cuentas-contado" => Ok(Self::CuentasContado),
            "documentos-contado" => Ok(Self::DocumentosContado),
            "parametros" => Ok(Self::Parametros),
            "gastos-inafectos" => Ok(Self::Inafectos),
            "otros-impuestos" => Ok(Self::OtrosImpuestos),
            "formato-8-1" => Ok(Self::Formato81),
            _ => Err("catalog must be cuentas, documentos, subdiarios, subdiarios-contado, cuentas-contado, documentos-contado, parametros, gastos-inafectos, otros-impuestos, or formato-8-1".into()),
        }
    }

    fn headers(self) -> &'static [&'static str] {
        match self {
            Self::Cuentas => &["account", "currency"],
            Self::Documentos => &["document_type", "side", "requires_due_date"],
            Self::Subdiarios => &[
                "subjournal",
                "purchase_column",
                "pdb_destination",
                "external_purchase",
            ],
            Self::SubdiariosContado => &["subjournal"],
            Self::CuentasContado => &["account"],
            Self::DocumentosContado => &["document_type"],
            Self::Parametros => &[
                "generic_supplier",
                "isc_account",
                "igv_account",
                "igv_rate",
                "cash_igv_account",
                "reference_annex",
                "perception_account",
                "detraction_account",
                "detraction_document",
                "detraction_minimum",
                "detraction_side",
                "reference_annex_type",
            ],
            Self::Inafectos | Self::OtrosImpuestos => &["account"],
            Self::Formato81 => &[
                "BASCOL1", "BASCOL2", "BASCOL3", "ISC", "OTROST", "CPAGOND", "DETRAC", "RETIR15",
                "ICBPER",
            ],
        }
    }

    fn key(self) -> Option<usize> {
        match self {
            Self::Parametros => None,
            Self::Formato81 => None,
            _ => Some(0),
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Cuentas => "purchase accounts",
            Self::Documentos => "purchase document types",
            Self::Subdiarios => "purchase subjournals",
            Self::SubdiariosContado => "cash-purchase subjournals",
            Self::CuentasContado => "cash-purchase accounts",
            Self::DocumentosContado => "cash-purchase document types",
            Self::Parametros => "purchase settings",
            Self::Inafectos => "unaffected expense accounts",
            Self::OtrosImpuestos => "other-tax accounts",
            Self::Formato81 => "Format 8.1 columns",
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
        Catalogo::Cuentas => {
            validate_account_code(&fields[0], row)?;
            if !matches!(fields[1].as_str(), "MN" | "US") {
                return Err(format!("row {row}: currency must be MN or US").into());
            }
        }
        Catalogo::Documentos => {
            required(0, "document type")?;
            if !matches!(fields[1].as_str(), "D" | "H") {
                return Err(format!("row {row}: side must be D or H").into());
            }
            if !matches!(fields[2].as_str(), "S" | "N") {
                return Err(format!("row {row}: requires_due_date must be S or N").into());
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
            required(1, "purchase column")?;
            if !matches!(fields[3].as_str(), "S" | "N") {
                return Err(format!("row {row}: external_purchase must be S or N").into());
            }
        }
        Catalogo::SubdiariosContado => {
            required(0, "subjournal")?;
            if fields[0].len() > 2 || !fields[0].bytes().all(|byte| byte.is_ascii_alphanumeric()) {
                return Err(format!(
                    "row {row}: subjournal must contain one or two letters or digits"
                )
                .into());
            }
        }
        Catalogo::CuentasContado => validate_account_code(&fields[0], row)?,
        Catalogo::DocumentosContado => required(0, "document type")?,
        Catalogo::Parametros => {
            required(0, "generic supplier")?;
            required(2, "IGV account")?;
            required(3, "IGV rate")?;
            let rate = tipo_cambio::rate_units(&fields[3])?;
            if rate > 100 * tipo_cambio::RATE_SCALE {
                return Err(format!("row {row}: IGV rate cannot exceed 100").into());
            }
            let detraction_account = fields[7].trim();
            let detraction_document = fields[8].trim();
            let detraction_minimum = fields[9].trim();
            let detraction_side = fields[10].trim();
            let reference_annex_type = fields[11].trim();
            if !reference_annex_type.is_empty() && reference_annex_type != "P" {
                return Err(
                    format!("row {row}: reference_annex_type must be P when supplied").into(),
                );
            }
            if detraction_account.is_empty() {
                if !detraction_document.is_empty()
                    || !detraction_side.is_empty()
                    || (!detraction_minimum.is_empty() && cents(detraction_minimum)? != 0)
                {
                    return Err(format!(
                        "row {row}: detraction account is required when detraction settings are supplied"
                    )
                    .into());
                }
            } else {
                validate_account_code(detraction_account, row)?;
                if detraction_document.is_empty()
                    || detraction_document.len() > 2
                    || !detraction_document
                        .bytes()
                        .all(|byte| byte.is_ascii_alphanumeric())
                {
                    return Err(format!(
                        "row {row}: detraction document must be one or two letters or digits"
                    )
                    .into());
                }
                required(9, "detraction minimum")?;
                if cents(detraction_minimum)? < 0 {
                    return Err(format!("row {row}: detraction minimum cannot be negative").into());
                }
                if !matches!(detraction_side, "D" | "H") {
                    return Err(format!("row {row}: detraction side must be D or H").into());
                }
            }
        }
        Catalogo::Inafectos | Catalogo::OtrosImpuestos => {
            validate_account_code(&fields[0], row)?;
        }
        Catalogo::Formato81 => {
            for (index, field) in fields.iter().enumerate() {
                if !matches!(field.as_str(), "S" | "N") {
                    return Err(
                        format!("row {row}: {} must be S or N", kind.headers()[index]).into(),
                    );
                }
            }
            if fields[..3].iter().all(|field| field == "N") {
                return Err(format!(
                    "row {row}: at least one of BASCOL1, BASCOL2, or BASCOL3 must be S"
                )
                .into());
            }
        }
    }
    Ok(())
}

fn validate_account_code(value: &str, row: usize) -> Result<(), Box<dyn Error>> {
    if value.is_empty() || value.len() > 8 || !value.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(format!("row {row}: account must contain one to eight digits").into());
    }
    Ok(())
}

fn read(kind: Catalogo, path: &Path) -> Result<Vec<Vec<String>>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let legacy_parameters = matches!(kind, Catalogo::Parametros)
        && headers.iter().eq([
            "generic_supplier",
            "isc_account",
            "igv_account",
            "igv_rate",
            "cash_igv_account",
            "reference_annex",
            "perception_account",
        ]);
    let legacy_detraction_settings = matches!(kind, Catalogo::Parametros)
        && headers.iter().eq([
            "generic_supplier",
            "isc_account",
            "igv_account",
            "igv_rate",
            "cash_igv_account",
            "reference_annex",
            "perception_account",
            "detraction_account",
            "detraction_document",
            "detraction_minimum",
        ]);
    let legacy_current_settings = matches!(kind, Catalogo::Parametros)
        && headers.iter().eq([
            "generic_supplier",
            "isc_account",
            "igv_account",
            "igv_rate",
            "cash_igv_account",
            "reference_annex",
            "perception_account",
            "detraction_account",
            "detraction_document",
            "detraction_minimum",
            "detraction_side",
        ]);
    if !legacy_parameters
        && !legacy_detraction_settings
        && !legacy_current_settings
        && headers.iter().ne(kind.headers().iter().copied())
    {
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
        let row = record?;
        let mut fields: Vec<_> = row.iter().map(str::to_owned).collect();
        if legacy_parameters {
            fields.extend([
                String::new(),
                String::new(),
                "0.00".to_owned(),
                String::new(),
                String::new(),
            ]);
        } else if legacy_detraction_settings {
            fields.push(if fields[7].trim().is_empty() {
                String::new()
            } else {
                "H".to_owned()
            });
            fields.push(String::new());
        } else if legacy_current_settings {
            fields.push(String::new());
        }
        validate_row(kind, &fields, index + 2).map_err(|error| error.to_string())?;
        if let Some(key) = kind.key().map(|column| fields[column].clone()) {
            if !keys.insert(key.clone()) {
                return Err(format!("row {}: duplicate key {key}", index + 2).into());
            }
        }
        rows.push(fields);
    }
    if matches!(kind, Catalogo::Parametros | Catalogo::Formato81) && rows.len() > 1 {
        return Err(format!("{} CSV must have at most one row", kind.name()).into());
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
    let kind = Catalogo::parse(catalog)?;
    if matches!(kind, Catalogo::Formato81) {
        let defaults = FORMATO81_DEFAULTS.map(str::to_owned);
        return write(kind, &[defaults.to_vec()], out);
    }
    write(kind, &[], out)
}

pub fn leer_formato81(path: &Path) -> Result<[bool; 9], Box<dyn Error>> {
    let rows = read(Catalogo::Formato81, path)?;
    let row = rows.first().ok_or("Format 8.1 settings CSV has no row")?;
    Ok(std::array::from_fn(|index| row[index] == "S"))
}

pub fn listar(
    catalog: &str,
    path: &Path,
    query: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let kind = Catalogo::parse(catalog)?;
    let rows = read(kind, path)?;
    let query = query.to_lowercase();
    let rows: Vec<_> = rows
        .into_iter()
        .filter(|row| {
            query.is_empty()
                || row
                    .iter()
                    .any(|field| field.to_lowercase().contains(&query))
        })
        .collect();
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
    } else {
        return Err(format!("{} uses its configure command", kind.name()).into());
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
    let key_column = kind
        .key()
        .ok_or_else(|| format!("{} uses its configure command", kind.name()))?;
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
    let key_column = kind
        .key()
        .ok_or_else(|| format!("{} cannot be deleted", kind.name()))?;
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
    let mut fields = fields.to_vec();
    if fields.len() == 7 {
        fields.extend([
            String::new(),
            String::new(),
            "0.00".to_owned(),
            String::new(),
            String::new(),
        ]);
    } else if fields.len() == 10 {
        fields.push(if fields[7].trim().is_empty() {
            String::new()
        } else {
            "H".to_owned()
        });
        fields.push(String::new());
    } else if fields.len() == 11 {
        fields.push(String::new());
    }
    validate_row(kind, &fields, 2)?;
    let mut rows = read(kind, path)?;
    rows.clear();
    rows.push(fields);
    write(kind, &rows, out)
}

pub fn configurar_formato81(
    path: &Path,
    fields: &[String],
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let kind = Catalogo::Formato81;
    validate_row(kind, fields, 2)?;
    read(kind, path)?;
    write(kind, &[fields.to_vec()], out)
}

pub fn importar_detraccion(
    settings_path: &Path,
    general_table_path: &Path,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut settings = read(Catalogo::Parametros, settings_path)?;
    if settings.len() != 1 {
        return Err("purchase settings must contain exactly one row".into());
    }

    let imported = read_table53_detraction(general_table_path)?;
    settings[0][7] = imported.account;
    settings[0][8] = imported.document;
    settings[0][9] = imported.minimum;
    settings[0][10] = imported.side;
    validate_row(Catalogo::Parametros, &settings[0], 2)?;
    write(Catalogo::Parametros, &settings, out)
}

pub fn importar_igv_contado(
    settings_path: &Path,
    general_table_path: &Path,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut settings = read(Catalogo::Parametros, settings_path)?;
    if settings.len() != 1 {
        return Err("purchase settings must contain exactly one row".into());
    }

    let account = read_table59_cash_igv(general_table_path)?;
    validate_account_code(&account, 2)?;
    settings[0][4] = account;
    validate_row(Catalogo::Parametros, &settings[0], 2)?;
    write(Catalogo::Parametros, &settings, out)
}

pub fn importar_cuentas_igv_isc(
    settings_path: &Path,
    general_table_path: &Path,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut settings = read(Catalogo::Parametros, settings_path)?;
    if settings.len() != 1 {
        return Err("purchase settings must contain exactly one row".into());
    }

    let igv = read_general_table_account(general_table_path, "53", "IGV")?;
    let isc =
        read_optional_general_table_account(general_table_path, "53", "ISC")?.unwrap_or_default();
    validate_account_code(&igv, 2)?;
    if !isc.is_empty() {
        validate_account_code(&isc, 2)?;
    }
    settings[0][1] = isc;
    settings[0][2] = igv;
    validate_row(Catalogo::Parametros, &settings[0], 2)?;
    write(Catalogo::Parametros, &settings, out)
}

pub fn importar_proveedor_tasa_igv(
    settings_path: &Path,
    general_table_path: &Path,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut settings = read(Catalogo::Parametros, settings_path)?;
    if settings.len() != 1 {
        return Err("purchase settings must contain exactly one row".into());
    }

    let generic_supplier = read_general_table_description(general_table_path, "53", "XGEN")?
        .split_whitespace()
        .next()
        .ok_or("Table 53 XGEN has no generic supplier code")?
        .to_owned();
    let igv_rate = read_general_table_description(general_table_path, "53", "TIGV")?
        .trim()
        .to_owned();
    settings[0][0] = generic_supplier;
    settings[0][3] = igv_rate;
    validate_row(Catalogo::Parametros, &settings[0], 2)?;
    write(Catalogo::Parametros, &settings, out)
}

pub fn importar_percepcion(
    settings_path: &Path,
    general_table_path: &Path,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut settings = read(Catalogo::Parametros, settings_path)?;
    if settings.len() != 1 {
        return Err("purchase settings must contain exactly one row".into());
    }

    let account = read_general_table_account(general_table_path, "P1", "CTAPCO")?;
    validate_account_code(&account, 2)?;
    settings[0][6] = account;
    validate_row(Catalogo::Parametros, &settings[0], 2)?;
    write(Catalogo::Parametros, &settings, out)
}

pub fn importar_anexo_referencia(
    settings_path: &Path,
    general_table_path: &Path,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut settings = read(Catalogo::Parametros, settings_path)?;
    if settings.len() != 1 {
        return Err("purchase settings must contain exactly one row".into());
    }

    let annex_type = read_general_table_description(general_table_path, "59", "ANEC")?
        .split_whitespace()
        .next()
        .ok_or("Table 59 ANEC has no reference annex type")?
        .to_owned();
    settings[0][11] = annex_type;
    validate_row(Catalogo::Parametros, &settings[0], 2)?;
    write(Catalogo::Parametros, &settings, out)
}

pub fn aplicar_equivalencias(
    settings_path: &Path,
    updates_path: &Path,
    equivalences_path: &Path,
    source_accounts_path: &Path,
    target_accounts_path: &Path,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut settings = read(Catalogo::Parametros, settings_path)?;
    if settings.len() != 1 {
        return Err("purchase settings must contain exactly one row".into());
    }

    let updates = ctutil50::load_validated_updates(
        updates_path,
        equivalences_path,
        source_accounts_path,
        target_accounts_path,
        &["purchases_53", "cash_purchases_59"],
    )?;
    let mut updated_fields = HashSet::new();
    for update in updates {
        let line = update.line;
        if update.record_key != "settings" {
            return Err(
                format!("row {line}: purchase settings record_key must be settings").into(),
            );
        }
        let field_index = match update.field.as_str() {
            "isc_account" => 1,
            "igv_account" => 2,
            "cash_igv_account" => 4,
            "perception_account" => 6,
            "detraction_account" => 7,
            field => {
                return Err(
                    format!("row {line}: unsupported purchase account field {field}").into(),
                );
            }
        };
        if !updated_fields.insert(field_index) {
            return Err(format!("row {line}: duplicate purchase setting field").into());
        }
        if settings[0][field_index] != update.source_account {
            return Err(format!(
                "row {line}: source_account does not match the current {} value",
                update.field
            )
            .into());
        }
        settings[0][field_index] = update.target_account;
    }

    validate_row(Catalogo::Parametros, &settings[0], 2)?;
    write(Catalogo::Parametros, &settings, out)
}

struct DetractionSettings {
    account: String,
    document: String,
    minimum: String,
    side: String,
}

fn read_table59_cash_igv(path: &Path) -> Result<String, Box<dyn Error>> {
    read_general_table_account(path, "59", "CTAIGV")
}

fn read_general_table_account(
    path: &Path,
    table_code: &str,
    key_code: &str,
) -> Result<String, Box<dyn Error>> {
    read_optional_general_table_account(path, table_code, key_code)?
        .ok_or_else(|| format!("Table {table_code} is missing {key_code}").into())
}

fn read_optional_general_table_account(
    path: &Path,
    table_code: &str,
    key_code: &str,
) -> Result<Option<String>, Box<dyn Error>> {
    Ok(
        read_optional_general_table_description(path, table_code, key_code)?.map(|description| {
            description
                .chars()
                .take(8)
                .collect::<String>()
                .trim()
                .to_owned()
        }),
    )
}

fn read_general_table_description(
    path: &Path,
    table_code: &str,
    key_code: &str,
) -> Result<String, Box<dyn Error>> {
    read_optional_general_table_description(path, table_code, key_code)?
        .ok_or_else(|| format!("Table {table_code} is missing {key_code}").into())
}

fn read_optional_general_table_description(
    path: &Path,
    table_code: &str,
    key_code: &str,
) -> Result<Option<String>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let mut seen_headers = HashSet::new();
    if headers
        .iter()
        .any(|header| header.is_empty() || !seen_headers.insert(header))
    {
        return Err("general-table CSV has empty or duplicate columns".into());
    }
    let table = column(&headers, "TCOD")?;
    let key = column(&headers, "TCLAVE")?;
    let description = column(&headers, "TDESCRI")?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let mut value = None;
    for (index, record) in reader.records().enumerate() {
        let record = record?;
        let row = index + 2;
        if record.len() != headers.len() {
            return Err(
                format!("row {row}: general-table row has the wrong number of columns").into(),
            );
        }
        if let Some(deleted_index) = deleted_column {
            if deleted(&record[deleted_index])? {
                continue;
            }
        }
        if record[table].trim() != table_code || record[key].trim() != key_code {
            continue;
        }
        if value.is_some() {
            return Err(
                format!("row {row}: duplicate active Table {table_code} key {key_code}").into(),
            );
        }
        value = Some(record[description].to_owned());
    }
    Ok(value)
}

fn read_table53_detraction(path: &Path) -> Result<DetractionSettings, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let mut seen_headers = HashSet::new();
    if headers
        .iter()
        .any(|header| header.is_empty() || !seen_headers.insert(header))
    {
        return Err("general-table CSV has empty or duplicate columns".into());
    }
    let table = column(&headers, "TCOD")?;
    let key = column(&headers, "TCLAVE")?;
    let description = column(&headers, "TDESCRI")?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let mut values = HashMap::new();
    for (index, record) in reader.records().enumerate() {
        let record = record?;
        let row = index + 2;
        if record.len() != headers.len() {
            return Err(
                format!("row {row}: general-table row has the wrong number of columns").into(),
            );
        }
        if let Some(deleted_index) = deleted_column {
            if deleted(&record[deleted_index])? {
                continue;
            }
        }
        if record[table].trim() != "53" {
            continue;
        }
        let code = record[key].trim();
        if !matches!(code, "DETCTA" | "DETDOC" | "DET4UIT") {
            continue;
        }
        if values
            .insert(code.to_owned(), record[description].to_owned())
            .is_some()
        {
            return Err(format!("row {row}: duplicate active Table 53 key {code}").into());
        }
    }

    let account = values
        .get("DETCTA")
        .ok_or("Table 53 is missing DETCTA")?
        .chars()
        .take(8)
        .collect::<String>()
        .trim()
        .to_owned();
    let document_description = values.get("DETDOC").ok_or("Table 53 is missing DETDOC")?;
    let document_chars: Vec<_> = document_description.chars().collect();
    let document = document_chars
        .iter()
        .take(2)
        .copied()
        .collect::<String>()
        .trim()
        .to_owned();
    let side = document_chars
        .get(9)
        .ok_or("Table 53 DETDOC must contain a D or H side in character 10")?;
    if !matches!(side, 'D' | 'H') {
        return Err("Table 53 DETDOC side in character 10 must be D or H".into());
    }
    let minimum = values
        .get("DET4UIT")
        .ok_or("Table 53 is missing DET4UIT")?
        .chars()
        .take(6)
        .collect::<String>();
    let minimum = if minimum.trim().is_empty() {
        "0.00".to_owned()
    } else {
        money(cents(minimum.trim())?)
    };

    Ok(DetractionSettings {
        account,
        document,
        minimum,
        side: side.to_string(),
    })
}

pub fn validar(
    purchase_accounts: &Path,
    purchase_documents: &Path,
    purchase_subjournals: &Path,
    settings: &Path,
    unaffected_accounts: &Path,
    other_tax_accounts: &Path,
    accounts: &Path,
    annexes_path: &Path,
    document_types: &Path,
    subjournal_catalog: &Path,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validar_con_subdiarios_contado(
        purchase_accounts,
        purchase_documents,
        purchase_subjournals,
        settings,
        unaffected_accounts,
        other_tax_accounts,
        accounts,
        annexes_path,
        document_types,
        subjournal_catalog,
        None,
        out,
    )
}

pub fn validar_con_subdiarios_contado(
    purchase_accounts: &Path,
    purchase_documents: &Path,
    purchase_subjournals: &Path,
    settings: &Path,
    unaffected_accounts: &Path,
    other_tax_accounts: &Path,
    accounts: &Path,
    annexes_path: &Path,
    document_types: &Path,
    subjournal_catalog: &Path,
    cash_purchase_subjournals_path: Option<&Path>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validar_con_catalogos_contado(
        purchase_accounts,
        purchase_documents,
        purchase_subjournals,
        settings,
        unaffected_accounts,
        other_tax_accounts,
        accounts,
        annexes_path,
        document_types,
        subjournal_catalog,
        cash_purchase_subjournals_path,
        None,
        None,
        out,
    )
}

pub fn validar_con_catalogos_contado(
    purchase_accounts: &Path,
    purchase_documents: &Path,
    purchase_subjournals: &Path,
    settings: &Path,
    unaffected_accounts: &Path,
    other_tax_accounts: &Path,
    accounts: &Path,
    annexes_path: &Path,
    document_types: &Path,
    subjournal_catalog: &Path,
    cash_purchase_subjournals_path: Option<&Path>,
    cash_purchase_accounts_path: Option<&Path>,
    cash_purchase_document_types_path: Option<&Path>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let purchase_accounts = read(Catalogo::Cuentas, purchase_accounts)?;
    let purchase_documents = read(Catalogo::Documentos, purchase_documents)?;
    let purchase_subjournals = read(Catalogo::Subdiarios, purchase_subjournals)?;
    let settings = read(Catalogo::Parametros, settings)?;
    let unaffected_accounts = read(Catalogo::Inafectos, unaffected_accounts)?;
    let other_tax_accounts = read(Catalogo::OtrosImpuestos, other_tax_accounts)?;
    let cash_purchase_subjournals = cash_purchase_subjournals_path
        .map(|path| read(Catalogo::SubdiariosContado, path))
        .transpose()?;
    let cash_purchase_accounts = cash_purchase_accounts_path
        .map(|path| read(Catalogo::CuentasContado, path))
        .transpose()?;
    let cash_purchase_document_types = cash_purchase_document_types_path
        .map(|path| read(Catalogo::DocumentosContado, path))
        .transpose()?;
    if settings.len() != 1 {
        return Err("purchase settings must contain exactly one row".into());
    }

    let account_bytes = fs::read(accounts)?;
    let account_settings = plan_de_cuentas::load_account_settings(&account_bytes)?;
    let annex_keys = anexos::load_keys(&fs::read(annexes_path)?)?;
    let document_names = tipos_documento::load_names(document_types, "06")?;
    let subjournal_names = subdiarios::load_names(subjournal_catalog)?;
    for (index, row) in purchase_accounts.iter().enumerate() {
        require_account(&account_settings, &row[0], index + 2)?;
    }
    for (index, row) in purchase_documents.iter().enumerate() {
        if !document_names.contains_key(&row[0]) {
            return Err(format!(
                "row {}: unknown Table 06 document type {}",
                index + 2,
                row[0]
            )
            .into());
        }
    }
    if let Some(rows) = &cash_purchase_document_types {
        for (index, row) in rows.iter().enumerate() {
            if !document_names.contains_key(&row[0]) {
                return Err(format!(
                    "row {}: unknown cash-purchase Table 06 document type {}",
                    index + 2,
                    row[0]
                )
                .into());
            }
        }
    }
    for (index, row) in purchase_subjournals.iter().enumerate() {
        if !subjournal_names.contains_key(&row[0]) {
            return Err(
                format!("row {}: unknown Table 02 subjournal {}", index + 2, row[0]).into(),
            );
        }
    }
    if let Some(rows) = &cash_purchase_subjournals {
        for (index, row) in rows.iter().enumerate() {
            if !subjournal_names.contains_key(&row[0]) {
                return Err(format!(
                    "row {}: unknown cash-purchase Table 02 subjournal {}",
                    index + 2,
                    row[0]
                )
                .into());
            }
        }
    }
    if let Some(rows) = &cash_purchase_accounts {
        for (index, row) in rows.iter().enumerate() {
            require_account(&account_settings, &row[0], index + 2)
                .map_err(|error| format!("cash-purchase accounts: {error}"))?;
        }
    }
    let settings = &settings[0];
    for (label, code) in [
        ("ISC account", settings[1].as_str()),
        ("IGV account", settings[2].as_str()),
        ("cash-purchase IGV account", settings[4].as_str()),
        ("perception account", settings[6].as_str()),
        ("detraction account", settings[7].as_str()),
    ] {
        if !code.is_empty() {
            let account = account_settings
                .get(code)
                .ok_or_else(|| format!("purchase settings: unknown {label} {code}"))?;
            if account.kind == crate::contabilidad::plan_de_cuentas::TipoCuenta::X {
                return Err(format!(
                    "purchase settings: title account {code} cannot be used as {label}"
                )
                .into());
            }
        }
    }
    if !settings[7].is_empty() && !document_names.contains_key(&settings[8]) {
        return Err(format!(
            "purchase settings: detraction document {} is missing from Table 06",
            settings[8]
        )
        .into());
    }
    let reference_annex_type = if settings[11].is_empty() {
        "P"
    } else {
        settings[11].as_str()
    };
    if !settings[0].is_empty() && !annex_keys.contains(&("P".to_owned(), settings[0].clone())) {
        return Err(format!("unknown provider generic supplier {}", settings[0]).into());
    }
    if !settings[5].is_empty()
        && !annex_keys.contains(&(reference_annex_type.to_owned(), settings[5].clone()))
    {
        return Err(format!(
            "unknown reference annex {} in annex type {reference_annex_type}",
            settings[5]
        )
        .into());
    }
    for (catalog, rows) in [
        ("unaffected expense accounts", &unaffected_accounts),
        ("other-tax accounts", &other_tax_accounts),
    ] {
        for (index, row) in rows.iter().enumerate() {
            require_account(&account_settings, &row[0], index + 2)
                .map_err(|error| format!("{catalog}: {error}"))?;
        }
    }

    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(["catalog", "rows", "valid"])?;
    for (catalog, count) in [
        ("purchase_accounts", purchase_accounts.len()),
        ("purchase_documents", purchase_documents.len()),
        ("purchase_subjournals", purchase_subjournals.len()),
        ("settings", 1),
        ("unaffected_accounts", unaffected_accounts.len()),
        ("other_tax_accounts", other_tax_accounts.len()),
    ] {
        writer.write_record([catalog, &count.to_string(), "S"])?;
    }
    if let Some(rows) = &cash_purchase_subjournals {
        writer.write_record(["cash_purchase_subjournals", &rows.len().to_string(), "S"])?;
    }
    if let Some(rows) = &cash_purchase_accounts {
        writer.write_record(["cash_purchase_accounts", &rows.len().to_string(), "S"])?;
    }
    if let Some(rows) = &cash_purchase_document_types {
        writer.write_record(["cash_purchase_document_types", &rows.len().to_string(), "S"])?;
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
    if account.kind == crate::contabilidad::plan_de_cuentas::TipoCuenta::X {
        return Err(format!("row {row}: title account {code} cannot be used here").into());
    }
    Ok(())
}
