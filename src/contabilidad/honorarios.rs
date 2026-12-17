use super::{anexos, comprobantes, plan_de_cuentas, subdiarios, tipos_documento};
use crate::contabilidad::{
    importes::{cents, money},
    moneda::MonedaAsiento,
};
use std::{
    collections::{BTreeMap, HashMap},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

const HEADERS: [&str; 3] = ["section", "code", "value"];
pub(crate) const VOUCHER_DESCRIPTION: &str = "voucher_description";
const LIST_HEADERS: [&str; 5] = [
    "section",
    "code",
    "description",
    "value",
    "value_description",
];
pub(crate) const RECEIPT_HEADERS: [&str; 20] = [
    "date",
    "voucher",
    "currency",
    "payable_account",
    "provider",
    "document_number",
    "document_date",
    "expense_account",
    "gross",
    "withholding",
    "cost_center",
    "area",
    "due_date",
    "payment_method",
    "annex",
    "reference_annex",
    "document_reference_2_type",
    "document_reference_2_number",
    "document_reference_2_date",
    "memo",
];
const CONVERSION_HEADERS: [&str; 4] = [
    "conversion_type",
    "rate_date",
    "rate_selection",
    "custom_rate",
];

pub(crate) type Settings = BTreeMap<(String, String), String>;

fn valid_section(section: &str) -> bool {
    matches!(
        section,
        "cuenta-honorario"
            | "tipo-documento"
            | "subdiario"
            | "parametros"
            | "cuenta-gasto"
            | "cuenta-pension"
    )
}

fn validate_row(section: &str, code: &str, value: &str) -> Result<(), Box<dyn Error>> {
    if !valid_section(section) || code.is_empty() || code.trim() != code {
        return Err("invalid honorarios section or code".into());
    }
    match section {
        "cuenta-honorario" if !matches!(value, "" | "MN" | "US") => {
            Err("honorario account value must be empty, MN, or US".into())
        }
        "tipo-documento" if code != "RH" || !value.is_empty() => {
            Err("honorarios document type must be RH with an empty value".into())
        }
        "subdiario" | "cuenta-gasto" if !value.is_empty() => {
            Err(format!("{section} value must be empty").into())
        }
        "cuenta-pension"
            if !matches!(
                code,
                "afp-aporte" | "afp-comision" | "afp-prima" | "onp-aporte"
            ) || value.is_empty() =>
        {
            Err("invalid honorarios pension account".into())
        }
        "parametros" => validate_parameter(code, value),
        _ => Ok(()),
    }
}

pub(crate) fn validate_parameter(code: &str, value: &str) -> Result<(), Box<dyn Error>> {
    let valid = match code {
        "retencion-renta" => !value.is_empty(),
        "retencion-solidaridad" => true,
        "tasa-retencion-renta" => cents(value).is_ok_and(|rate| (0..=10_000).contains(&rate)),
        "limite-retencion-renta" | "rmv" | "tope-prima-seguro" => {
            cents(value).is_ok_and(|amount| amount >= 0)
        }
        "fecha-regimen-pension" | "fecha-limite-afiliacion" => comprobantes::valid_date(value),
        "anexo-pension" => {
            value.len() == 1 && value.bytes().all(|byte| byte.is_ascii_alphanumeric())
        }
        _ => false,
    };
    if valid {
        Ok(())
    } else {
        Err(format!("invalid honorarios parameter {code}").into())
    }
}

pub(crate) fn parse(data: &[u8]) -> Result<Settings, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    if reader.headers()?.iter().ne(HEADERS) {
        return Err(format!("honorarios columns must be {}", HEADERS.join(",")).into());
    }
    let mut settings = Settings::new();
    for (index, record) in reader.records().enumerate() {
        let record = record?;
        let row = index + 2;
        if record.len() != HEADERS.len() {
            return Err(format!("row {row}: expected three honorarios fields").into());
        }
        let section = record[0].to_owned();
        let code = record[1].to_owned();
        let value = record[2].to_owned();
        validate_row(&section, &code, &value).map_err(|error| format!("row {row}: {error}"))?;
        if section == "cuenta-honorario" && value.is_empty() {
            return Err(format!("row {row}: honorario account currency is required").into());
        }
        if settings
            .insert((section.clone(), code.clone()), value)
            .is_some()
        {
            return Err(format!("row {row}: duplicate honorarios setting {section}/{code}").into());
        }
    }
    for singleton in ["tipo-documento", "subdiario"] {
        if settings
            .keys()
            .filter(|(section, _)| section == singleton)
            .count()
            > 1
        {
            return Err(format!("honorarios settings allow one {singleton} entry").into());
        }
    }
    Ok(settings)
}

fn write(settings: &Settings, out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(HEADERS)?;
    for ((section, code), value) in settings {
        writer.write_record([section, code, value])?;
    }
    writer.flush()?;
    Ok(())
}

pub fn inicializar(out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(HEADERS)?;
    writer.flush()?;
    Ok(())
}

fn validate_catalog_reference(
    section: &str,
    code: &str,
    value: &str,
    accounts: &HashMap<String, plan_de_cuentas::ChartAccountLabel>,
    account_settings: &HashMap<String, plan_de_cuentas::AccountSettings>,
    documents: &BTreeMap<String, String>,
    journals: &BTreeMap<String, String>,
) -> Result<String, Box<dyn Error>> {
    validate_row(section, code, value)?;
    match section {
        "cuenta-honorario" => {
            let account = accounts
                .get(code)
                .ok_or_else(|| format!("unknown honorario account {code}"))?;
            let currency = if value.is_empty() {
                account.reference_currency
            } else {
                MonedaAsiento::from_code(value)
            }
            .ok_or_else(|| {
                format!("account {code} needs a chart reference currency or explicit MN/US value")
            })?;
            if account
                .reference_currency
                .is_some_and(|chart_currency| chart_currency != currency)
            {
                return Err(format!(
                    "currency for honorario account {code} differs from the chart"
                )
                .into());
            }
            Ok(currency.code().to_owned())
        }
        "cuenta-gasto" => {
            if !accounts.contains_key(code) {
                return Err(format!("unknown honorarios expense account {code}").into());
            }
            Ok(String::new())
        }
        "cuenta-pension" => {
            let account = account_settings
                .get(code)
                .ok_or_else(|| format!("unknown pension account {code}"))?;
            if account.kind != crate::contabilidad::plan_de_cuentas::TipoCuenta::P
                || account.requires_document_reference != "S"
                || account.annex_type.is_empty()
            {
                return Err(format!(
                    "pension account {code} must be a payable account with an annex and document reference"
                )
                .into());
            }
            Ok(String::new())
        }
        "tipo-documento" => {
            if !documents.contains_key(code) {
                return Err(format!("document type {code} is missing from Table 06").into());
            }
            Ok(String::new())
        }
        "subdiario" => {
            if !journals.contains_key(code) {
                return Err(format!("unknown honorarios subjournal {code}").into());
            }
            Ok(String::new())
        }
        "parametros" if matches!(code, "retencion-renta" | "retencion-solidaridad") => {
            if !value.is_empty() && !accounts.contains_key(value) {
                return Err(format!("unknown withholding account {value}").into());
            }
            Ok(value.to_owned())
        }
        "parametros" => Ok(value.to_owned()),
        _ => Err("invalid honorarios section".into()),
    }
}

pub fn configurar(
    path: &Path,
    accounts_path: &Path,
    document_types_path: &Path,
    subjournals_path: &Path,
    section: &str,
    code: &str,
    value: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let value = if value == "-" { "" } else { value };
    let accounts = plan_de_cuentas::load_catalog(accounts_path)?;
    let account_settings = plan_de_cuentas::load_account_settings(&fs::read(accounts_path)?)?;
    let documents = tipos_documento::load_names(document_types_path, "06")?;
    let journals = subdiarios::load_names(subjournals_path)?;
    let value = validate_catalog_reference(
        section,
        code,
        value,
        &accounts,
        &account_settings,
        &documents,
        &journals,
    )?;
    let mut settings = parse(&fs::read(path)?)?;

    if section == "subdiario" {
        settings.retain(|(existing_section, _), _| existing_section != section);
    }
    if section == "tipo-documento" {
        settings.retain(|(existing_section, _), _| existing_section != section);
    }
    settings.insert((section.to_owned(), code.to_owned()), value);
    write(&settings, out)
}

pub fn eliminar(
    path: &Path,
    section: &str,
    code: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    if !valid_section(section) || code.is_empty() {
        return Err("invalid honorarios section or code".into());
    }
    let mut settings = parse(&fs::read(path)?)?;
    if settings
        .remove(&(section.to_owned(), code.to_owned()))
        .is_none()
    {
        return Err(format!("honorarios setting {section}/{code} does not exist").into());
    }
    write(&settings, out)
}

pub fn listar(
    path: &Path,
    accounts_path: &Path,
    document_types_path: &Path,
    subjournals_path: &Path,
    query: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let settings = parse(&fs::read(path)?)?;
    let accounts = plan_de_cuentas::load_catalog(accounts_path)?;
    let documents = tipos_documento::load_names(document_types_path, "06")?;
    let journals = subdiarios::load_names(subjournals_path)?;
    let query = query.to_lowercase();
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(LIST_HEADERS)?;
    for ((section, code), value) in settings {
        let (description, display_value, value_description) = match section.as_str() {
            "cuenta-honorario" | "cuenta-gasto" => (
                accounts
                    .get(&code)
                    .map(|account| account.name.as_str())
                    .unwrap_or("[missing account]"),
                value.as_str(),
                "",
            ),
            "tipo-documento" => (
                documents
                    .get(&code)
                    .map(String::as_str)
                    .unwrap_or("[missing document type]"),
                value.as_str(),
                "",
            ),
            "subdiario" => (
                journals
                    .get(&code)
                    .map(String::as_str)
                    .unwrap_or("[missing subjournal]"),
                value.as_str(),
                "",
            ),
            "cuenta-pension" => (
                "Cuenta contable de pensiones",
                value.as_str(),
                accounts
                    .get(&value)
                    .map(|account| account.name.as_str())
                    .unwrap_or("[missing account]"),
            ),
            "parametros" => {
                let label = match code.as_str() {
                    "retencion-renta" => "Cuenta para retención de renta",
                    "retencion-solidaridad" => "Cuenta para retención de solidaridad (en desuso)",
                    "tasa-retencion-renta" => "Tasa de retención de renta",
                    "limite-retencion-renta" => "Límite de retención de renta",
                    "rmv" => "Remuneración mínima vital",
                    "tope-prima-seguro" => "Tope de prima de seguro",
                    "fecha-regimen-pension" => "Inicio de retención de pensiones",
                    "fecha-limite-afiliacion" => "Fecha límite de afiliación",
                    "anexo-pension" => "Tipo de anexo para pensiones",
                    _ => "[unknown parameter]",
                };
                (
                    label,
                    value.as_str(),
                    if matches!(code.as_str(), "retencion-renta" | "retencion-solidaridad")
                        && !value.is_empty()
                    {
                        accounts
                            .get(&value)
                            .map(|account| account.name.as_str())
                            .unwrap_or("[missing account]")
                    } else {
                        ""
                    },
                )
            }
            _ => return Err("invalid honorarios section".into()),
        };
        if !query.is_empty()
            && ![
                section.as_str(),
                code.as_str(),
                description,
                display_value,
                value_description,
            ]
            .iter()
            .any(|field| field.to_lowercase().contains(&query))
        {
            continue;
        }
        writer.write_record([
            section.as_str(),
            code.as_str(),
            description,
            display_value,
            value_description,
        ])?;
    }
    writer.flush()?;
    Ok(())
}

pub(crate) fn setting<'a>(settings: &'a Settings, section: &str, code: &str) -> Option<&'a str> {
    settings
        .get(&(section.to_owned(), code.to_owned()))
        .map(String::as_str)
}

fn single_setting<'a>(settings: &'a Settings, section: &str) -> Result<&'a str, Box<dyn Error>> {
    let mut values = settings
        .iter()
        .filter(|((setting_section, _), _)| setting_section == section)
        .map(|((_, code), _)| code.as_str());
    let value = values
        .next()
        .ok_or_else(|| format!("honorarios {section} setting is required"))?;
    if values.next().is_some() {
        return Err(format!("honorarios settings allow one {section} entry").into());
    }
    Ok(value)
}

fn set_required(
    row: &mut [String],
    columns: &HashMap<String, usize>,
    name: &str,
    value: &str,
) -> Result<(), Box<dyn Error>> {
    let index = columns
        .get(name)
        .ok_or_else(|| format!("journal is missing {name} column"))?;
    row[*index] = value.to_owned();
    Ok(())
}

fn set_enabled(
    row: &mut [String],
    columns: &HashMap<String, usize>,
    name: &str,
    value: &str,
) -> Result<(), Box<dyn Error>> {
    if value.is_empty() {
        return Err(format!("{name} is required by the selected account").into());
    }
    set_required(row, columns, name, value)
}

fn receipt_schema_matches(headers: &csv::StringRecord) -> bool {
    let base = RECEIPT_HEADERS.to_vec();
    let mut description = base.clone();
    description.push(VOUCHER_DESCRIPTION);
    let mut conversion = base.clone();
    conversion.extend(CONVERSION_HEADERS);
    let mut description_conversion = description.clone();
    description_conversion.extend(CONVERSION_HEADERS);
    [base, description, conversion, description_conversion]
        .iter()
        .any(|schema| headers.iter().eq(schema.iter().copied()))
}

fn receipt_rows(
    headers: &csv::StringRecord,
    receipt: &csv::StringRecord,
) -> Result<HashMap<String, String>, Box<dyn Error>> {
    let normalize = |value: &str| {
        if value == "-" {
            String::new()
        } else {
            value.to_owned()
        }
    };
    let mut values: HashMap<String, String> = RECEIPT_HEADERS
        .iter()
        .zip(receipt.iter())
        .map(|(header, value)| ((*header).to_owned(), normalize(value)))
        .collect();
    for field in [VOUCHER_DESCRIPTION].into_iter().chain(CONVERSION_HEADERS) {
        let value = headers
            .iter()
            .position(|header| header == field)
            .and_then(|index| receipt.get(index))
            .map(normalize)
            .unwrap_or_default();
        values.insert(field.to_owned(), value);
    }
    Ok(values)
}

pub(crate) fn resolve_memos(
    receipt: &mut HashMap<String, String>,
    provider_names: &BTreeMap<String, String>,
) -> Result<(), Box<dyn Error>> {
    let automatic = {
        let provider = &receipt["provider"];
        let name = provider_names
            .get(provider)
            .ok_or("provider must exist in the H annex type")?;
        let document_number = &receipt["document_number"];
        if document_number.is_empty() {
            return Err(
                "honorarios document number is required to generate the default memo".into(),
            );
        }
        format!("{name}, RH{document_number}")
    };
    let detail_memo = if receipt["memo"].trim().is_empty() {
        automatic.clone()
    } else {
        receipt["memo"].clone()
    };
    let description = if receipt[VOUCHER_DESCRIPTION].trim().is_empty() {
        automatic
    } else {
        receipt[VOUCHER_DESCRIPTION].clone()
    };
    for (label, value) in [
        ("honorarios memo", &detail_memo),
        ("honorarios voucher description", &description),
    ] {
        if value.chars().count() > 30 || value.chars().any(char::is_control) {
            return Err(
                format!("{label} must be at most 30 characters and contain no controls").into(),
            );
        }
    }
    receipt.insert("memo".to_owned(), detail_memo);
    receipt.insert(VOUCHER_DESCRIPTION.to_owned(), description);
    Ok(())
}

pub(crate) fn make_line(
    columns: &HashMap<String, usize>,
    headers_len: usize,
    receipt: &HashMap<String, String>,
    account_code: &str,
    side: &str,
    amount: i128,
    subjournal: &str,
    accounts: &HashMap<String, plan_de_cuentas::AccountSettings>,
    annex_keys: &std::collections::HashSet<(String, String)>,
    document_types: &BTreeMap<String, String>,
) -> Result<Vec<String>, Box<dyn Error>> {
    let settings = accounts
        .get(account_code)
        .ok_or_else(|| format!("unknown honorarios account {account_code}"))?;
    if settings.kind == crate::contabilidad::plan_de_cuentas::TipoCuenta::X {
        return Err(format!("title account {account_code} cannot receive entries").into());
    }
    if settings.registration_mode == plan_de_cuentas::ModoRegistroCuenta::Automatico {
        return Err(
            format!("account {account_code} is automatic and cannot be entered manually").into(),
        );
    }
    if settings.bank_reconciliation == "S" {
        return Err(format!(
            "bank-reconciliation account {account_code} is not supported for honorarios"
        )
        .into());
    }

    let mut row = vec![String::new(); headers_len];
    let amount = money(amount);
    for (field, value) in [
        ("date", receipt["date"].as_str()),
        ("subjournal", subjournal),
        ("voucher", receipt["voucher"].as_str()),
        ("currency", receipt["currency"].as_str()),
        ("account", account_code),
        ("side", side),
        ("amount", amount.as_str()),
        ("memo", receipt["memo"].as_str()),
    ] {
        set_required(&mut row, columns, field, value)?;
    }

    let annex = if settings.annex_type.is_empty() {
        ""
    } else if settings.annex_type == "H" {
        receipt["provider"].as_str()
    } else {
        receipt["annex"].as_str()
    };
    if !settings.annex_type.is_empty() {
        if annex.is_empty()
            || !annex_keys.contains(&(settings.annex_type.clone(), annex.to_owned()))
        {
            return Err(format!(
                "account {account_code} needs an annex of type {}",
                settings.annex_type
            )
            .into());
        }
        set_required(&mut row, columns, "annex", annex)?;
    }

    let reference_annex = if settings.reference_annex_type.is_empty() {
        ""
    } else if settings.reference_annex_type == "H" {
        receipt["provider"].as_str()
    } else {
        receipt["reference_annex"].as_str()
    };
    if !settings.reference_annex_type.is_empty() {
        if reference_annex.is_empty()
            || !annex_keys.contains(&(
                settings.reference_annex_type.clone(),
                reference_annex.to_owned(),
            ))
        {
            return Err(format!(
                "account {account_code} needs a reference annex of type {}",
                settings.reference_annex_type
            )
            .into());
        }
        set_required(&mut row, columns, "reference_annex", reference_annex)?;
    }

    if settings.requires_cost_center {
        set_enabled(&mut row, columns, "cost_center", &receipt["cost_center"])?;
    }
    if settings.requires_area == "S" {
        set_enabled(&mut row, columns, "area", &receipt["area"])?;
    }
    if settings.requires_document_reference == "S" {
        if receipt["document_number"].is_empty()
            || !comprobantes::valid_date(&receipt["document_date"])
        {
            return Err("honorarios document number and valid issue date are required".into());
        }
        if !document_types.contains_key("RH") {
            return Err("document type RH is missing from Table 06".into());
        }
        set_required(&mut row, columns, "document_type", "RH")?;
        set_required(
            &mut row,
            columns,
            "document_number",
            &receipt["document_number"],
        )?;
        set_required(
            &mut row,
            columns,
            "document_date",
            &receipt["document_date"],
        )?;
    }
    if settings.requires_due_date == "S" {
        if !comprobantes::valid_date(&receipt["due_date"]) {
            return Err("a valid due_date is required by the selected account".into());
        }
        set_required(&mut row, columns, "due_date", &receipt["due_date"])?;
    }
    if settings.requires_document_reference_2 == "S" {
        let doc_type = &receipt["document_reference_2_type"];
        let doc_number = &receipt["document_reference_2_number"];
        let doc_date = &receipt["document_reference_2_date"];
        if !document_types.contains_key(doc_type)
            || doc_number.is_empty()
            || !comprobantes::valid_date(doc_date)
        {
            return Err("the selected account needs a valid second document reference".into());
        }
        for (field, value) in [
            ("document_reference_2_type", doc_type.as_str()),
            ("document_reference_2_number", doc_number.as_str()),
            ("document_reference_2_date", doc_date.as_str()),
        ] {
            set_required(&mut row, columns, field, value)?;
        }
    }
    if settings.requires_payment_method == "S" {
        comprobantes::validate_payment_method_value(
            account_code,
            true,
            Some(receipt["payment_method"].as_str()),
        )?;
        set_required(
            &mut row,
            columns,
            "payment_method",
            &receipt["payment_method"],
        )?;
    }
    Ok(row)
}

pub fn generar_con_conversion(
    settings_path: &Path,
    accounts_path: &Path,
    annexes_path: &Path,
    document_types_path: &Path,
    subjournals_path: &Path,
    journal_path: &Path,
    receipt_path: &Path,
    exchange_rates_path: Option<&Path>,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let settings = parse(&fs::read(settings_path)?)?;
    let accounts_data = fs::read(accounts_path)?;
    let accounts = plan_de_cuentas::load_account_settings(&accounts_data)?;
    let subjournals = subdiarios::load_names(subjournals_path)?;
    let document_types = tipos_documento::load_names(document_types_path, "06")?;
    let annex_data = fs::read(annexes_path)?;
    let annex_keys = anexos::load_keys(&annex_data)?;
    let provider_names = anexos::load_names(&annex_data, "H")?;
    let mut receipt_reader = csv::Reader::from_path(receipt_path)?;
    let receipt_headers = receipt_reader.headers()?.clone();
    if !receipt_schema_matches(&receipt_headers) {
        return Err("honorarios receipt columns do not match a supported schema".into());
    }
    let receipt_row = receipt_reader
        .records()
        .next()
        .ok_or("honorarios receipt has no rows")??;
    if receipt_reader.records().next().is_some() {
        return Err("honorarios receipt must contain exactly one row".into());
    }
    let mut receipt = receipt_rows(&receipt_headers, &receipt_row)?;
    let date = &receipt["date"];
    let voucher = &receipt["voucher"];
    let currency = receipt["currency"].clone();
    if !comprobantes::valid_date(date)
        || voucher.is_empty()
        || !matches!(currency.as_str(), "MN" | "US")
    {
        return Err("invalid honorarios voucher date, number, or currency".into());
    }
    if receipt["document_number"].is_empty() || !comprobantes::valid_date(&receipt["document_date"])
    {
        return Err("receipt needs a valid document number and issue date".into());
    }
    if !annex_keys.contains(&("H".to_owned(), receipt["provider"].clone())) {
        return Err("provider must exist in the H annex type".into());
    }
    resolve_memos(&mut receipt, &provider_names)?;
    let conversion = comprobantes::conversion::seleccionar(
        &receipt["conversion_type"],
        &receipt["rate_date"],
        &receipt["rate_selection"],
        &receipt["custom_rate"],
        exchange_rates_path,
    )?;
    let subjournal = single_setting(&settings, "subdiario")?;
    if !subjournals.contains_key(subjournal) {
        return Err(format!("unknown honorarios subjournal {subjournal}").into());
    }
    if !settings.contains_key(&("tipo-documento".to_owned(), "RH".to_owned()))
        || !document_types.contains_key("RH")
    {
        return Err("configure document type RH from Table 06 before generating a receipt".into());
    }
    let payable_account = &receipt["payable_account"];
    let payable_currency = setting(&settings, "cuenta-honorario", payable_account)
        .ok_or_else(|| format!("honorario account {payable_account} is not configured"))?;
    if payable_currency != currency.as_str() {
        return Err(
            format!("receipt currency must match payable account {payable_account}").into(),
        );
    }
    let expense_account = &receipt["expense_account"];
    if !settings.contains_key(&("cuenta-gasto".to_owned(), expense_account.clone())) {
        return Err(format!("expense account {expense_account} is not configured").into());
    }
    let gross = cents(&receipt["gross"])?;
    let withholding = if receipt["withholding"].is_empty() {
        0
    } else {
        cents(&receipt["withholding"])?
    };
    if gross <= 0 || withholding < 0 || withholding > gross {
        return Err("gross must be positive and withholding must be between zero and gross".into());
    }
    let tax_account = setting(&settings, "parametros", "retencion-renta");
    if withholding > 0 && tax_account.is_none() {
        return Err("configure retencion-renta before recording a withholding".into());
    }
    for (account, expected_type) in [
        (payable_account.as_str(), "P"),
        (expense_account.as_str(), "G"),
    ] {
        if accounts.get(account).map(|settings| settings.kind.code()) != Some(expected_type) {
            return Err(
                format!("honorarios account {account} must have type {expected_type}").into(),
            );
        }
    }
    let payable_settings = accounts
        .get(payable_account.as_str())
        .ok_or_else(|| format!("unknown payable account {payable_account}"))?;
    if payable_settings.annex_type != "H" && payable_settings.reference_annex_type != "H" {
        return Err(
            "payable account must store the provider as an H annex or reference annex".into(),
        );
    }
    if let Some(tax_account) = tax_account {
        if accounts
            .get(tax_account)
            .map(|settings| settings.kind.code())
            != Some("P")
        {
            return Err(format!("withholding account {tax_account} must have type P").into());
        }
    }

    let mut journal_reader = csv::Reader::from_path(journal_path)?;
    let journal_headers = journal_reader.headers()?.clone();
    let mut columns = HashMap::new();
    for (index, header) in journal_headers.iter().enumerate() {
        if header.is_empty() || columns.insert(header.to_owned(), index).is_some() {
            return Err("journal has empty or duplicate columns".into());
        }
    }
    for header in [
        "date",
        "subjournal",
        "voucher",
        "currency",
        "account",
        "side",
        "amount",
        "memo",
    ] {
        if !columns.contains_key(header) {
            return Err(format!("journal is missing {header} column").into());
        }
    }
    if columns.contains_key(VOUCHER_DESCRIPTION) {
        return Err(
            format!("{VOUCHER_DESCRIPTION} is reserved for voucher header metadata").into(),
        );
    }

    let mut writer = csv::Writer::from_writer(Vec::new());
    let output_columns: Vec<_> = journal_headers
        .iter()
        .enumerate()
        .filter_map(|(index, header)| {
            (conversion.is_none() || header != "currency").then_some(index)
        })
        .collect();
    let mut voucher_headers = csv::StringRecord::new();
    for index in &output_columns {
        voucher_headers.push_field(&journal_headers[*index]);
    }
    voucher_headers.push_field(VOUCHER_DESCRIPTION);
    writer.write_record(&voucher_headers)?;
    let mut lines = vec![(expense_account.as_str(), "D", gross)];
    if withholding > 0 {
        lines.push((tax_account.unwrap(), "H", withholding));
    }
    let payable = gross - withholding;
    if payable > 0 {
        lines.push((payable_account.as_str(), "H", payable));
    }
    for (index, (account_code, side, amount)) in lines.iter().enumerate() {
        let mut row = make_line(
            &columns,
            journal_headers.len(),
            &receipt,
            account_code,
            side,
            *amount,
            subjournal,
            &accounts,
            &annex_keys,
            &document_types,
        )?;
        if columns.contains_key("sequence") {
            set_required(
                row.as_mut_slice(),
                &columns,
                "sequence",
                &(index + 1).to_string(),
            )?;
        }
        writer.write_record(
            output_columns
                .iter()
                .map(|index| row[*index].as_str())
                .chain(std::iter::once(receipt[VOUCHER_DESCRIPTION].as_str())),
        )?;
    }
    writer.flush()?;
    let voucher = writer.into_inner()?;
    let output = if let Some(conversion) = conversion {
        comprobantes::conversion::convertir_bytes(&voucher, &currency, conversion)?
    } else {
        voucher
    };
    out.write_all(&output)?;
    Ok(())
}
