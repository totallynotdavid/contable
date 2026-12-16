use super::formatos_cuenta;
use crate::vouchers::{column, deleted};
use std::{
    collections::{BTreeSet, HashMap, HashSet},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

#[derive(PartialEq, Eq)]
pub(crate) struct AccountSettings {
    pub(crate) kind: String,
    pub(crate) status: String,
    pub(crate) requires_cost_center: bool,
    pub(crate) registration_mode: String,
    pub(crate) debit_destination: String,
    pub(crate) credit_destination: String,
    pub(crate) balance_level: String,
    pub(crate) annex_type: String,
    pub(crate) reference_annex_type: String,
    pub(crate) requires_document_reference: String,
    pub(crate) requires_due_date: String,
    pub(crate) requires_document_reference_2: String,
    pub(crate) reference_currency: String,
    pub(crate) bank_reconciliation: String,
    pub(crate) requires_area: String,
    pub(crate) inflation_adjustment: String,
    pub(crate) requires_payment_method: String,
    pub(crate) tax_rate_type: String,
}

pub(crate) struct ChartAccountLabel {
    pub(crate) name: String,
    pub(crate) reference_currency: String,
}

fn valid_account_code(account: &str) -> bool {
    !account.is_empty() && account.len() <= 8 && account.bytes().all(|byte| byte.is_ascii_digit())
}

pub(crate) fn load_active_account_names(
    data: &[u8],
) -> Result<HashMap<String, String>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let code = column(&headers, "code")?;
    let name = column(&headers, "name")?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let mut names = HashMap::new();
    for (index, record) in reader.records().enumerate() {
        let row = record?;
        let row_number = index + 2;
        if row.len() != headers.len() {
            return Err(
                format!("row {row_number}: account row has the wrong number of columns").into(),
            );
        }
        if let Some(column) = deleted_column
            && deleted(&row[column])?
        {
            continue;
        }
        let account = row[code].trim();
        let account_name = row[name].trim();
        if account.is_empty() || account_name.is_empty() {
            return Err(format!("account row {row_number} has no code or name").into());
        }
        if names
            .insert(account.to_owned(), account_name.to_owned())
            .is_some()
        {
            return Err(format!("duplicate account {account}").into());
        }
    }
    Ok(names)
}

pub(crate) fn cost_center_enabled(value: &str, account: &str) -> Result<bool, Box<dyn Error>> {
    match value.trim() {
        "" | "false" | "N" => Ok(false),
        "true" | "S" => Ok(true),
        _ => Err(format!("invalid cost center setting for account {account}").into()),
    }
}

pub(crate) fn load_area_account_codes(
    accounts: &[u8],
) -> Result<Option<HashSet<String>>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(accounts);
    let headers = reader.headers()?.clone();
    let mut seen_headers = HashSet::new();
    if headers
        .iter()
        .any(|header| header.is_empty() || !seen_headers.insert(header))
    {
        return Err("account CSV has empty or duplicate columns".into());
    }
    let code = column(&headers, "code")?;
    let Some(requires_area) = headers.iter().position(|header| header == "requires_area") else {
        return Ok(None);
    };
    let mut seen = HashSet::new();
    let mut selected = HashSet::new();
    for (index, record) in reader.records().enumerate() {
        let row = record?;
        let row_number = index + 2;
        if row.len() != headers.len() {
            return Err(
                format!("row {row_number}: account row has the wrong number of columns").into(),
            );
        }
        let account = row[code].to_owned();
        if account.is_empty() {
            return Err(format!("row {row_number}: account code is required").into());
        }
        if !seen.insert(account.clone()) {
            return Err(format!("row {row_number}: duplicate account {account}").into());
        }
        match row[requires_area].trim() {
            "S" => {
                selected.insert(account);
            }
            "" | "N" => {}
            _ => {
                return Err(format!(
                    "row {row_number}: invalid area setting for account {account}"
                )
                .into());
            }
        }
    }
    Ok(Some(selected))
}

impl AccountSettings {
    fn has_chart_controls(&self) -> bool {
        !self.balance_level.is_empty()
            || !self.annex_type.is_empty()
            || !self.reference_annex_type.is_empty()
            || self.requires_document_reference == "S"
            || self.requires_due_date == "S"
            || self.requires_document_reference_2 == "S"
            || !self.reference_currency.is_empty()
            || self.bank_reconciliation == "S"
            || self.requires_area == "S"
            || self.inflation_adjustment == "S"
            || self.requires_payment_method == "S"
            || !self.tax_rate_type.is_empty()
    }
}

pub(crate) fn load_account_settings(
    accounts: &[u8],
) -> Result<HashMap<String, AccountSettings>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(accounts);
    let headers = reader.headers()?.clone();
    let code = column(&headers, "code")?;
    let name = column(&headers, "name")?;
    let kind = column(&headers, "type")?;
    let requires_cost_center = headers
        .iter()
        .position(|name| name == "requires_cost_center");
    let registration_mode = headers.iter().position(|name| name == "registration_mode");
    let debit_destination = headers.iter().position(|name| name == "debit_destination");
    let credit_destination = headers.iter().position(|name| name == "credit_destination");
    let balance_level = headers.iter().position(|name| name == "balance_level");
    let annex_type = headers.iter().position(|name| name == "annex_type");
    let reference_annex_type = headers
        .iter()
        .position(|name| name == "reference_annex_type");
    let requires_document_reference = headers
        .iter()
        .position(|name| name == "requires_document_reference");
    let requires_due_date = headers.iter().position(|name| name == "requires_due_date");
    let requires_document_reference_2 = headers
        .iter()
        .position(|name| name == "requires_document_reference_2");
    let reference_currency = headers.iter().position(|name| name == "reference_currency");
    let status = headers.iter().position(|name| name == "status");
    let bank_reconciliation = headers
        .iter()
        .position(|name| name == "bank_reconciliation");
    let requires_area = headers.iter().position(|name| name == "requires_area");
    let inflation_adjustment = headers
        .iter()
        .position(|name| name == "inflation_adjustment");
    let requires_payment_method = headers
        .iter()
        .position(|name| name == "requires_payment_method");
    let tax_rate_type = headers.iter().position(|name| name == "tax_rate_type");
    let mut seen_headers = HashSet::new();
    if headers
        .iter()
        .any(|header| header.is_empty() || !seen_headers.insert(header))
    {
        return Err("account CSV has empty or duplicate columns".into());
    }

    let mut accounts_by_code = HashMap::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let account = row[code].to_owned();
        if account.is_empty() || row[name].is_empty() {
            return Err("account code and name are required".into());
        }
        if !valid_account_code(&account) {
            return Err(format!(
                "row {}: account code must contain one to eight digits",
                index + 2
            )
            .into());
        }
        let account_type = row[kind].to_owned();
        if !matches!(
            account_type.as_str(),
            "A" | "P" | "G" | "V" | "O" | "M" | "X"
        ) {
            return Err(format!("invalid account type for {account}").into());
        }
        let balance_level = balance_level
            .map(|index| row[index].to_owned())
            .unwrap_or_default();
        if !matches!(balance_level.as_str(), "" | "1" | "2" | "3") {
            return Err(format!("invalid balance level for account {account}").into());
        }
        let annex_type = annex_type
            .map(|index| row[index].to_owned())
            .unwrap_or_default();
        let reference_annex_type = reference_annex_type
            .map(|index| row[index].to_owned())
            .unwrap_or_default();
        for (label, value) in [
            ("annex type", annex_type.as_str()),
            ("reference annex type", reference_annex_type.as_str()),
        ] {
            if !value.is_empty()
                && (value.len() != 1 || !value.bytes().all(|byte| byte.is_ascii_alphanumeric()))
            {
                return Err(format!("invalid {label} for account {account}").into());
            }
        }
        let requires_document_reference = requires_document_reference
            .map(|index| row[index].to_owned())
            .unwrap_or_default();
        let requires_due_date = requires_due_date
            .map(|index| row[index].to_owned())
            .unwrap_or_default();
        let requires_document_reference_2 = requires_document_reference_2
            .map(|index| row[index].to_owned())
            .unwrap_or_default();
        for (label, value) in [
            ("document reference", requires_document_reference.as_str()),
            ("due date", requires_due_date.as_str()),
            (
                "second document reference",
                requires_document_reference_2.as_str(),
            ),
        ] {
            if !matches!(value, "" | "S" | "N") {
                return Err(format!("invalid {label} setting for account {account}").into());
            }
        }
        let reference_currency = reference_currency
            .map(|index| row[index].to_owned())
            .unwrap_or_default();
        if !matches!(reference_currency.as_str(), "" | "MN" | "US") {
            return Err(format!("invalid reference currency for account {account}").into());
        }
        let account_status = status.map(|index| row[index].as_ref()).unwrap_or("V");
        if !matches!(account_status, "" | "A" | "V") {
            return Err(format!("invalid account status for {account}").into());
        }
        let bank_reconciliation = bank_reconciliation
            .map(|index| row[index].to_owned())
            .unwrap_or_default();
        if !matches!(bank_reconciliation.as_str(), "" | "S" | "N") {
            return Err(
                format!("invalid bank reconciliation setting for account {account}").into(),
            );
        }
        let requires_area = requires_area
            .map(|index| row[index].to_owned())
            .unwrap_or_default();
        if !matches!(requires_area.as_str(), "" | "S" | "N") {
            return Err(format!("invalid area setting for account {account}").into());
        }
        let inflation_adjustment = inflation_adjustment
            .map(|index| row[index].to_owned())
            .unwrap_or_default();
        if !matches!(inflation_adjustment.as_str(), "" | "S" | "N") {
            return Err(
                format!("invalid inflation adjustment setting for account {account}").into(),
            );
        }
        let requires_payment_method = requires_payment_method
            .map(|index| row[index].to_owned())
            .unwrap_or_default();
        if !matches!(requires_payment_method.as_str(), "" | "S" | "N") {
            return Err(format!("invalid payment method setting for account {account}").into());
        }
        let tax_rate_type = tax_rate_type
            .map(|index| row[index].to_owned())
            .unwrap_or_default();
        if !matches!(tax_rate_type.as_str(), "" | "1" | "2") {
            return Err(format!("invalid tax rate type for account {account}").into());
        }
        if (tax_rate_type == "1" && !account.starts_with("422"))
            || (tax_rate_type == "2" && !account.starts_with("401"))
        {
            return Err(format!("tax rate type is not valid for account {account}").into());
        }
        let settings = AccountSettings {
            kind: account_type,
            status: account_status.to_owned(),
            requires_cost_center: match requires_cost_center.map(|i| &row[i]).unwrap_or("") {
                "" | "false" => false,
                "true" => true,
                _ => {
                    return Err(format!("invalid cost center setting for account {account}").into());
                }
            },
            registration_mode: match registration_mode.map(|i| &row[i]).unwrap_or("") {
                "" | "M" => "M".to_owned(),
                "A" => "A".to_owned(),
                _ => return Err(format!("invalid registration mode for account {account}").into()),
            },
            debit_destination: debit_destination
                .map(|i| row[i].to_owned())
                .unwrap_or_default(),
            credit_destination: credit_destination
                .map(|i| row[i].to_owned())
                .unwrap_or_default(),
            balance_level,
            annex_type,
            reference_annex_type,
            requires_document_reference,
            requires_due_date,
            requires_document_reference_2,
            reference_currency,
            bank_reconciliation,
            requires_area,
            inflation_adjustment,
            requires_payment_method,
            tax_rate_type,
        };
        if accounts_by_code.insert(account.clone(), settings).is_some() {
            return Err(format!("duplicate account {account}").into());
        }
    }

    for (account, settings) in &accounts_by_code {
        if settings.kind == "X"
            && (settings.requires_cost_center
                || settings.registration_mode == "A"
                || !settings.debit_destination.is_empty()
                || !settings.credit_destination.is_empty()
                || settings.has_chart_controls())
        {
            return Err(format!("title account {account} cannot have posting settings").into());
        }
        for destination in [&settings.debit_destination, &settings.credit_destination] {
            if destination.is_empty() {
                continue;
            }
            if destination == account {
                return Err(format!("account {account} cannot be its own destination").into());
            }
            let target = accounts_by_code.get(destination).ok_or_else(|| {
                format!("account {account} has unknown destination {destination}")
            })?;
            if target.kind == "X" {
                return Err(
                    format!("account {account} has title destination {destination}").into(),
                );
            }
        }
    }
    Ok(accounts_by_code)
}

pub(crate) fn fixed_destinations_for_annex_type(
    accounts: &[u8],
    annex_type: &str,
) -> Result<BTreeSet<String>, Box<dyn Error>> {
    let headers = csv::Reader::from_reader(accounts).headers()?.clone();
    for required in ["annex_type", "debit_destination", "credit_destination"] {
        if !headers.iter().any(|header| header == required) {
            return Err(format!("account CSV needs {required} for CTANAC05").into());
        }
    }

    let settings = load_account_settings(accounts)?;
    let mut destinations = BTreeSet::new();
    for (source, source_settings) in &settings {
        if source_settings.annex_type != annex_type {
            continue;
        }
        for destination in [
            &source_settings.debit_destination,
            &source_settings.credit_destination,
        ] {
            if destination.is_empty() {
                continue;
            }
            let target = settings
                .get(destination)
                .ok_or_else(|| format!("account {source} has unknown destination {destination}"))?;
            if target.annex_type != annex_type {
                return Err(format!(
                    "account {source} destination {destination} must use annex type {annex_type}"
                )
                .into());
            }
            destinations.insert(destination.clone());
        }
    }
    Ok(destinations)
}

pub fn import_accounts(path: &Path, out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let code = column(&headers, "PCUENTA")?;
    let name = column(&headers, "PDESCRI")?;
    let kind = column(&headers, "PVTIPCTA")?;
    let is_deleted = column(&headers, "_deleted")?;
    let mut seen = HashSet::new();
    for header in &headers {
        if header.is_empty() || !seen.insert(header) {
            return Err("empty or duplicate legacy column".into());
        }
    }
    let cost_center = headers.iter().position(|header| header == "PVCENCOS");
    let controls: Vec<_> = [
        ("PVREGCTA", "registration_mode"),
        ("PCTACAR", "debit_destination"),
        ("PCTAABO", "credit_destination"),
        ("PESTADO", "status"),
        ("PVNIVEL", "balance_level"),
        ("PVANEXO", "annex_type"),
        ("PVANEXO2", "reference_annex_type"),
        ("PVDOCREF", "requires_document_reference"),
        ("PVFECVEN", "requires_due_date"),
        ("PVDOCRE2", "requires_document_reference_2"),
        ("PMONREF", "reference_currency"),
        ("PVCONBAN", "bank_reconciliation"),
        ("PVAREA", "requires_area"),
        ("PVCTAAJU", "inflation_adjustment"),
        ("PFORBAL", "balance_sheet_format"),
        ("PFORGYP", "income_function_format"),
        ("PFORGNA", "income_nature_format"),
        ("PFORRE1", "cost_format"),
        ("PFOR01", "alternate_income_expenses_format"),
        ("PFOR02", "alternate_costs_format"),
        ("PFOR03", "alternate_balance_sheet_format"),
        ("PFOR04", "alternate_income_function_format"),
        ("PFOR05", "alternate_income_nature_format"),
        ("PTASA", "tax_rate_type"),
        ("PVMEDPAG", "requires_payment_method"),
        ("PVGLODET", "goods_services_type"),
    ]
    .into_iter()
    .filter(|(legacy, _)| *legacy != "PESTADO" || headers.iter().any(|header| header == "PESTADO"))
    .collect();
    let control_columns: Vec<_> = controls
        .iter()
        .map(|(legacy, _)| headers.iter().position(|header| header == *legacy))
        .collect();
    let mut mapped_columns: HashSet<_> = control_columns.iter().flatten().copied().collect();
    mapped_columns.extend(cost_center);
    let extra: Vec<_> = headers
        .iter()
        .enumerate()
        .filter(|(i, _)| ![code, name, kind, is_deleted].contains(i) && !mapped_columns.contains(i))
        .collect();
    let mut output_headers = vec![
        "code".to_owned(),
        "name".to_owned(),
        "type".to_owned(),
        "requires_cost_center".to_owned(),
    ];
    output_headers.extend(controls.iter().map(|(_, native)| (*native).to_owned()));
    output_headers.extend(extra.iter().map(|(_, name)| format!("legacy_{name}")));
    let mut writer = csv::Writer::from_writer(out);
    let mut codes = HashSet::new();
    writer.write_record(output_headers)?;
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        if deleted(&row[is_deleted])? {
            continue;
        }
        if row[code].is_empty() || row[name].is_empty() {
            return Err("account code and name are required".into());
        }
        if !valid_account_code(&row[code]) {
            return Err(format!(
                "row {}: account code must contain one to eight digits",
                index + 2
            )
            .into());
        }
        if !codes.insert(row[code].to_owned()) {
            return Err(format!("duplicate account {}", &row[code]).into());
        }
        let mut fields = vec![
            row[code].to_owned(),
            row[name].to_owned(),
            row[kind].to_owned(),
            match cost_center
                .map(|index| row[index].trim())
                .unwrap_or_default()
            {
                "" => String::new(),
                "S" => "true".to_owned(),
                "N" => "false".to_owned(),
                value => {
                    return Err(format!(
                        "invalid cost center setting {value} for account {}",
                        &row[code]
                    )
                    .into());
                }
            },
        ];
        for ((_, native), index) in controls.iter().zip(&control_columns) {
            let value = index.map(|i| row[i].trim_end()).unwrap_or_default();
            if *native == "status" && !matches!(value, "" | "A" | "V") {
                return Err(format!("invalid account status {value} for {}", &row[code]).into());
            }
            fields.push(if *native == "tax_rate_type" && value == "0" {
                String::new()
            } else {
                value.to_owned()
            });
        }
        fields.extend(extra.iter().map(|(i, _)| row[*i].to_owned()));
        writer.write_record(fields)?;
    }
    writer.flush()?;
    Ok(())
}

pub fn consultar(path: &Path, query: &str, out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let code = column(&headers, "code")?;
    let name = column(&headers, "name")?;
    let mut codes = HashSet::new();
    let mut accounts = Vec::new();
    let query = query.to_lowercase();
    for row in reader.records() {
        let row = row?;
        if row[code].is_empty() || row[name].is_empty() {
            return Err("account code and name are required".into());
        }
        if !codes.insert(row[code].to_owned()) {
            return Err(format!("duplicate account {}", &row[code]).into());
        }
        if query.is_empty()
            || row[code].to_lowercase().contains(&query)
            || row[name].to_lowercase().contains(&query)
        {
            accounts.push((row[code].to_owned(), row[name].to_owned()));
        }
    }
    accounts.sort();
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(["code", "name"])?;
    for (code, name) in accounts {
        writer.write_record([code, name])?;
    }
    writer.flush()?;
    Ok(())
}

pub(crate) fn load_catalog(
    path: &Path,
) -> Result<HashMap<String, ChartAccountLabel>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let mut seen_headers = HashSet::new();
    if headers
        .iter()
        .any(|header| header.is_empty() || !seen_headers.insert(header))
    {
        return Err("account CSV has empty or duplicate columns".into());
    }
    let code = column(&headers, "code")?;
    let name = column(&headers, "name")?;
    let reference_currency = headers
        .iter()
        .position(|header| header == "reference_currency");
    let mut accounts = HashMap::new();
    for row in reader.records() {
        let row = row?;
        let account = row[code].to_owned();
        let account_name = row[name].to_owned();
        let currency = reference_currency
            .map(|index| row[index].to_owned())
            .unwrap_or_default();
        if account.is_empty() || account_name.trim().is_empty() {
            return Err("account code and name are required".into());
        }
        if !matches!(currency.as_str(), "" | "MN" | "US") {
            return Err(format!("invalid reference currency for account {account}").into());
        }
        if accounts
            .insert(
                account.clone(),
                ChartAccountLabel {
                    name: account_name,
                    reference_currency: currency,
                },
            )
            .is_some()
        {
            return Err(format!("duplicate account {account}").into());
        }
    }
    Ok(accounts)
}

pub fn agregar(
    path: &Path,
    account: &str,
    description: &str,
    kind: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    if !valid_account_code(account) {
        return Err("account code must contain one to eight digits".into());
    }
    if description.trim().is_empty() {
        return Err("account name is required".into());
    }
    if !matches!(kind, "A" | "P" | "G" | "V" | "O" | "M" | "X") {
        return Err("invalid account type".into());
    }
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let code = column(&headers, "code")?;
    let name = column(&headers, "name")?;
    let typ = column(&headers, "type")?;
    let status = headers.iter().position(|header| header == "status");
    let mut rows = Vec::new();
    let mut codes = HashSet::new();
    for row in reader.records() {
        let row = row?;
        if row[code].is_empty() || row[name].is_empty() {
            return Err("account code and name are required".into());
        }
        if !codes.insert(row[code].to_owned()) {
            return Err(format!("duplicate account {}", &row[code]).into());
        }
        rows.push(row);
    }
    if codes.contains(account) {
        return Err(format!("duplicate account {account}").into());
    }
    let mut new_row = vec![""; headers.len()];
    new_row[code] = account;
    new_row[name] = description;
    new_row[typ] = kind;
    if let Some(status) = status {
        new_row[status] = "V";
    }
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(&headers)?;
    for row in rows {
        writer.write_record(&row)?;
    }
    writer.write_record(new_row)?;
    writer.flush()?;
    Ok(())
}

pub fn modificar(
    path: &Path,
    journal: &Path,
    account: &str,
    description: &str,
    kind: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    if description.trim().is_empty() {
        return Err("account name is required".into());
    }
    if !matches!(kind, "A" | "P" | "G" | "V" | "O" | "M" | "X") {
        return Err("invalid account type".into());
    }
    if kind == "X" {
        let account_data = fs::read(path)?;
        let chart = load_account_settings(&account_data)?;
        let settings = chart.get(account).ok_or("unknown account")?;
        let has_posting_settings = settings.requires_cost_center
            || settings.registration_mode == "A"
            || !settings.debit_destination.is_empty()
            || !settings.credit_destination.is_empty()
            || settings.has_chart_controls();
        if has_posting_settings
            || referenced(journal, account)?
            || referenced_destination(path, account)?
        {
            return Err(
                "referenced account or account with posting settings cannot become a title".into(),
            );
        }
    }
    change(path, account, Some((description, kind)), out)
}

pub fn configurar(
    path: &Path,
    account: &str,
    requires_cost_center: &str,
    registration_mode: &str,
    debit_destination: &str,
    credit_destination: &str,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    if account.is_empty() {
        return Err("account code is required".into());
    }
    if !matches!(requires_cost_center, "true" | "false") {
        return Err("cost center setting must be true or false".into());
    }
    if !matches!(registration_mode, "M" | "A") {
        return Err("registration mode must be M or A".into());
    }
    let debit_destination = destination(debit_destination);
    let credit_destination = destination(credit_destination);
    let requires_cost_center = requires_cost_center == "true";
    let mut reader = csv::Reader::from_path(path)?;
    let source_headers = reader.headers()?.clone();
    let code = column(&source_headers, "code")?;
    let name = column(&source_headers, "name")?;
    let kind = column(&source_headers, "type")?;
    let mut headers: Vec<String> = source_headers.iter().map(str::to_owned).collect();
    let mut seen_headers = HashSet::new();
    if headers
        .iter()
        .any(|header| header.is_empty() || !seen_headers.insert(header.clone()))
    {
        return Err("account CSV has empty or duplicate columns".into());
    }
    for setting in [
        "requires_cost_center",
        "registration_mode",
        "debit_destination",
        "credit_destination",
    ] {
        if !headers.iter().any(|header| header == setting) {
            headers.push(setting.to_owned());
        }
    }
    let setting_columns: Vec<_> = [
        "requires_cost_center",
        "registration_mode",
        "debit_destination",
        "credit_destination",
    ]
    .iter()
    .map(|field| headers.iter().position(|header| header == field).unwrap())
    .collect();
    let mut rows = Vec::new();
    let mut found = false;
    for row in reader.records() {
        let row = row?;
        let mut fields: Vec<_> = row.iter().map(str::to_owned).collect();
        fields.resize(headers.len(), String::new());
        if fields[code].is_empty() || fields[name].is_empty() {
            return Err("account code and name are required".into());
        }
        if fields[code] == account {
            if fields[kind] == "X" {
                return Err("title account cannot have posting settings".into());
            }
            found = true;
            fields[setting_columns[0]] = requires_cost_center.to_string();
            fields[setting_columns[1]] = registration_mode.to_owned();
            fields[setting_columns[2]] = debit_destination.to_owned();
            fields[setting_columns[3]] = credit_destination.to_owned();
        }
        rows.push(csv::StringRecord::from(fields));
    }
    if !found {
        return Err(format!("unknown account {account}").into());
    }
    let mut updated = Vec::new();
    {
        let mut writer = csv::Writer::from_writer(&mut updated);
        writer.write_record(headers)?;
        for row in rows {
            writer.write_record(&row)?;
        }
        writer.flush()?;
    }
    load_account_settings(&updated)?;
    out.write_all(&updated)?;
    Ok(())
}

pub fn configurar_estado(
    path: &Path,
    account: &str,
    status: &str,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    if !matches!(status, "A" | "V") {
        return Err("account status must be A or V".into());
    }
    let data = fs::read(path)?;
    let mut reader = csv::Reader::from_reader(data.as_slice());
    let source_headers = reader.headers()?.clone();
    let code = column(&source_headers, "code")?;
    let name = column(&source_headers, "name")?;
    let mut headers: Vec<_> = source_headers.iter().map(str::to_owned).collect();
    let mut seen_headers = HashSet::new();
    if headers
        .iter()
        .any(|header| header.is_empty() || !seen_headers.insert(header.clone()))
    {
        return Err("account CSV has empty or duplicate columns".into());
    }
    if !headers.iter().any(|header| header == "status") {
        headers.push("status".to_owned());
    }
    let status_column = headers
        .iter()
        .position(|header| header == "status")
        .expect("status column was added or already exists");
    let mut found = false;
    let mut codes = HashSet::new();
    let mut rows = Vec::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let mut fields: Vec<_> = row.iter().map(str::to_owned).collect();
        fields.resize(headers.len(), String::new());
        if fields[code].is_empty() || fields[name].is_empty() {
            return Err(format!("account row {} has no code or name", index + 2).into());
        }
        if !codes.insert(fields[code].clone()) {
            return Err(format!("duplicate account {}", fields[code]).into());
        }
        if fields[code] == account {
            fields[status_column] = status.to_owned();
            found = true;
        }
        rows.push(csv::StringRecord::from(fields));
    }
    if !found {
        return Err(format!("unknown account {account}").into());
    }
    let mut updated = Vec::new();
    {
        let mut writer = csv::Writer::from_writer(&mut updated);
        writer.write_record(headers)?;
        for row in rows {
            writer.write_record(&row)?;
        }
        writer.flush()?;
    }
    load_account_settings(&updated)?;
    out.write_all(&updated)?;
    Ok(())
}

pub fn configurar_control(
    path: &Path,
    types: &Path,
    account: &str,
    balance_level: &str,
    annex_type: &str,
    reference_annex_type: &str,
    document_reference: &str,
    due_date: &str,
    document_reference_2: &str,
    reference_currency: &str,
    bank_reconciliation: &str,
    requires_area: &str,
    inflation_adjustment: &str,
    requires_payment_method: &str,
    tax_rate_type: &str,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let balance_level = destination(balance_level);
    let annex_type = destination(annex_type);
    let reference_annex_type = destination(reference_annex_type);
    let reference_currency = destination(reference_currency);
    if !matches!(balance_level, "" | "1" | "2" | "3") {
        return Err("balance level must be 1, 2, 3, or -".into());
    }
    for (label, value) in [
        ("annex type", annex_type),
        ("reference annex type", reference_annex_type),
    ] {
        if !value.is_empty()
            && (value.len() != 1 || !value.bytes().all(|byte| byte.is_ascii_alphanumeric()))
        {
            return Err(format!("{label} must be one ASCII letter or digit, or -").into());
        }
        if !value.is_empty() && !super::anexos::contains_type(types, value)? {
            return Err(format!("unknown annex type {value}").into());
        }
    }
    for (label, value) in [
        ("document reference", document_reference),
        ("due date", due_date),
        ("second document reference", document_reference_2),
    ] {
        if !matches!(value, "S" | "N") {
            return Err(format!("{label} must be S or N").into());
        }
    }
    if !matches!(reference_currency, "" | "MN" | "US") {
        return Err("reference currency must be MN, US, or -".into());
    }
    if !matches!(bank_reconciliation, "S" | "N") {
        return Err("bank reconciliation must be S or N".into());
    }
    if !matches!(requires_area, "S" | "N") {
        return Err("area setting must be S or N".into());
    }
    if !matches!(inflation_adjustment, "S" | "N") {
        return Err("inflation adjustment setting must be S or N".into());
    }
    if !matches!(requires_payment_method, "S" | "N") {
        return Err("payment method setting must be S or N".into());
    }
    let tax_rate_type = destination(tax_rate_type);
    if !matches!(tax_rate_type, "" | "1" | "2") {
        return Err("tax rate type must be 1, 2, or -".into());
    }
    if (tax_rate_type == "1" && !account.starts_with("422"))
        || (tax_rate_type == "2" && !account.starts_with("401"))
    {
        return Err("tax rate type must match account 422XXX or 401XXX".into());
    }
    if matches!(balance_level, "2" | "3") && annex_type.is_empty() {
        return Err("balance levels 2 and 3 require an annex type".into());
    }
    if balance_level == "3" && document_reference != "S" {
        return Err("balance level 3 requires document reference S".into());
    }

    let account_data = fs::read(path)?;
    let chart = load_account_settings(&account_data)?;
    let settings = chart.get(account).ok_or("unknown account")?;
    if settings.kind == "X" {
        return Err("title account cannot have posting settings".into());
    }
    let mut reader = csv::Reader::from_reader(account_data.as_slice());
    let source_headers = reader.headers()?.clone();
    let code = column(&source_headers, "code")?;
    let name = column(&source_headers, "name")?;
    let headers = [
        "balance_level",
        "annex_type",
        "reference_annex_type",
        "requires_document_reference",
        "requires_due_date",
        "requires_document_reference_2",
        "reference_currency",
        "bank_reconciliation",
        "requires_area",
        "inflation_adjustment",
        "requires_payment_method",
        "tax_rate_type",
    ];
    let mut output_headers: Vec<_> = source_headers.iter().map(str::to_owned).collect();
    let mut seen_headers = HashSet::new();
    if output_headers
        .iter()
        .any(|header| header.is_empty() || !seen_headers.insert(header.clone()))
    {
        return Err("account CSV has empty or duplicate columns".into());
    }
    for setting in headers {
        if !output_headers.iter().any(|header| header == setting) {
            output_headers.push(setting.to_owned());
        }
    }
    let setting_columns: Vec<_> = headers
        .iter()
        .map(|field| {
            output_headers
                .iter()
                .position(|header| header == field)
                .unwrap()
        })
        .collect();
    let mut found = false;
    let mut rows = Vec::new();
    for row in reader.records() {
        let row = row?;
        let mut fields: Vec<_> = row.iter().map(str::to_owned).collect();
        fields.resize(output_headers.len(), String::new());
        if fields[code].is_empty() || fields[name].is_empty() {
            return Err("account code and name are required".into());
        }
        if fields[code] == account {
            found = true;
            for (index, value) in [
                balance_level,
                annex_type,
                reference_annex_type,
                document_reference,
                due_date,
                document_reference_2,
                reference_currency,
                bank_reconciliation,
                requires_area,
                inflation_adjustment,
                requires_payment_method,
                tax_rate_type,
            ]
            .into_iter()
            .enumerate()
            {
                fields[setting_columns[index]] = value.to_owned();
            }
        }
        rows.push(csv::StringRecord::from(fields));
    }
    if !found {
        return Err(format!("unknown account {account}").into());
    }
    let mut updated = Vec::new();
    {
        let mut writer = csv::Writer::from_writer(&mut updated);
        writer.write_record(output_headers)?;
        for row in rows {
            writer.write_record(&row)?;
        }
        writer.flush()?;
    }
    load_account_settings(&updated)?;
    out.write_all(&updated)?;
    Ok(())
}

pub fn configurar_formatos(
    path: &Path,
    formats_path: &Path,
    account: &str,
    balance_sheet: &str,
    income_function: &str,
    income_nature: &str,
    cost: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let assignments = [
        FormatAssignment {
            column: "balance_sheet_format",
            label: "balance sheet",
            table: "10",
            value: balance_sheet,
            eligibility: FormatEligibility::Balance,
        },
        FormatAssignment {
            column: "income_function_format",
            label: "income by function",
            table: "11",
            value: income_function,
            eligibility: FormatEligibility::Function,
        },
        FormatAssignment {
            column: "income_nature_format",
            label: "income by nature",
            table: "13",
            value: income_nature,
            eligibility: FormatEligibility::Nature,
        },
        FormatAssignment {
            column: "cost_format",
            label: "cost",
            table: "12",
            value: cost,
            eligibility: FormatEligibility::CostCenter,
        },
    ];
    configurar_campos_formato(path, formats_path, account, &assignments, out)
}

pub fn configurar_formatos_alternos(
    path: &Path,
    formats_path: &Path,
    account: &str,
    income_expenses: &str,
    costs: &str,
    balance_sheet: &str,
    income_function: &str,
    income_nature: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let assignments = [
        FormatAssignment {
            column: "alternate_income_expenses_format",
            label: "alternate income and expenses",
            table: "71",
            value: income_expenses,
            eligibility: FormatEligibility::Any,
        },
        FormatAssignment {
            column: "alternate_costs_format",
            label: "alternate costs",
            table: "72",
            value: costs,
            eligibility: FormatEligibility::Any,
        },
        FormatAssignment {
            column: "alternate_balance_sheet_format",
            label: "alternate balance sheet",
            table: "20",
            value: balance_sheet,
            eligibility: FormatEligibility::Balance,
        },
        FormatAssignment {
            column: "alternate_income_function_format",
            label: "alternate income by function",
            table: "21",
            value: income_function,
            eligibility: FormatEligibility::Function,
        },
        FormatAssignment {
            column: "alternate_income_nature_format",
            label: "alternate income by nature",
            table: "23",
            value: income_nature,
            eligibility: FormatEligibility::Nature,
        },
    ];
    configurar_campos_formato(path, formats_path, account, &assignments, out)
}

#[derive(Clone, Copy)]
enum FormatEligibility {
    Any,
    Balance,
    Function,
    Nature,
    CostCenter,
}

impl FormatEligibility {
    fn accepts(self, account: &str, settings: &AccountSettings) -> bool {
        match self {
            Self::Any => true,
            Self::Balance => settings.kind == "A" || settings.kind == "P",
            Self::Function => settings.kind == "G",
            Self::Nature => account
                .as_bytes()
                .first()
                .is_some_and(|digit| (b'6'..=b'9').contains(digit)),
            Self::CostCenter => settings.requires_cost_center,
        }
    }
}

struct FormatAssignment<'a> {
    column: &'static str,
    label: &'static str,
    table: &'static str,
    value: &'a str,
    eligibility: FormatEligibility,
}

fn configurar_campos_formato(
    path: &Path,
    formats_path: &Path,
    account: &str,
    assignments: &[FormatAssignment<'_>],
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let account_data = fs::read(path)?;
    let chart = load_account_settings(&account_data)?;
    let settings = chart.get(account).ok_or("unknown account")?;
    let format_keys = formatos_cuenta::keys(&fs::read(formats_path)?)?;
    for assignment in assignments {
        let value = destination(assignment.value);
        if value.is_empty() {
            continue;
        }
        if !assignment.eligibility.accepts(account, settings) {
            return Err(format!(
                "{} format is not valid for account {account}",
                assignment.label
            )
            .into());
        }
        if !format_keys.contains(&(assignment.table.to_owned(), value.to_owned())) {
            return Err(format!(
                "unknown {} format {value} in table {}",
                assignment.label, assignment.table
            )
            .into());
        }
    }

    let mut reader = csv::Reader::from_reader(account_data.as_slice());
    let source_headers = reader.headers()?.clone();
    let code = column(&source_headers, "code")?;
    let name = column(&source_headers, "name")?;
    let mut headers: Vec<_> = source_headers.iter().map(str::to_owned).collect();
    let mut seen_headers = HashSet::new();
    if headers
        .iter()
        .any(|header| header.is_empty() || !seen_headers.insert(header.clone()))
    {
        return Err("account CSV has empty or duplicate columns".into());
    }
    for assignment in assignments {
        if !headers.iter().any(|header| header == assignment.column) {
            headers.push(assignment.column.to_owned());
        }
    }
    let field_columns: Vec<_> = assignments
        .iter()
        .map(|assignment| {
            headers
                .iter()
                .position(|header| header == assignment.column)
                .unwrap()
        })
        .collect();
    let mut found = false;
    let mut rows = Vec::new();
    for row in reader.records() {
        let row = row?;
        let mut record: Vec<_> = row.iter().map(str::to_owned).collect();
        record.resize(headers.len(), String::new());
        if record[code].is_empty() || record[name].is_empty() {
            return Err("account code and name are required".into());
        }
        if record[code] == account {
            found = true;
            for (index, assignment) in assignments.iter().enumerate() {
                record[field_columns[index]] = destination(assignment.value).to_owned();
            }
        }
        rows.push(csv::StringRecord::from(record));
    }
    if !found {
        return Err(format!("unknown account {account}").into());
    }
    let mut updated = Vec::new();
    {
        let mut writer = csv::Writer::from_writer(&mut updated);
        writer.write_record(headers)?;
        for row in rows {
            writer.write_record(&row)?;
        }
        writer.flush()?;
    }
    load_account_settings(&updated)?;
    out.write_all(&updated)?;
    Ok(())
}

pub fn eliminar(
    path: &Path,
    journal: &Path,
    account: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    if referenced(journal, account)? || referenced_destination(path, account)? {
        return Err("referenced account cannot be deleted".into());
    }
    change(path, account, None, out)
}

fn referenced(path: &Path, account: &str) -> Result<bool, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let index = column(reader.headers()?, "account")?;
    let mut found = false;
    for row in reader.records() {
        let row = row?;
        found |= &row[index] == account;
    }
    Ok(found)
}

fn referenced_destination(path: &Path, account: &str) -> Result<bool, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let debit = headers.iter().position(|name| name == "debit_destination");
    let credit = headers.iter().position(|name| name == "credit_destination");
    for row in reader.records() {
        let row = row?;
        if debit.is_some_and(|index| &row[index] == account)
            || credit.is_some_and(|index| &row[index] == account)
        {
            return Ok(true);
        }
    }
    Ok(false)
}

fn destination(value: &str) -> &str {
    if value == "-" { "" } else { value }
}

fn change(
    path: &Path,
    account: &str,
    replacement: Option<(&str, &str)>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let code = column(&headers, "code")?;
    let name = column(&headers, "name")?;
    let kind = column(&headers, "type")?;
    let mut codes = HashSet::new();
    let mut found = false;
    let mut rows = Vec::new();
    for row in reader.records() {
        let row = row?;
        if row[code].is_empty() || row[name].is_empty() {
            return Err("account code and name are required".into());
        }
        if !codes.insert(row[code].to_owned()) {
            return Err(format!("duplicate account {}", &row[code]).into());
        }
        if &row[code] == account {
            found = true;
            if let Some((new_name, new_kind)) = replacement {
                let mut fields: Vec<_> = row.iter().map(str::to_owned).collect();
                fields[name] = new_name.to_owned();
                fields[kind] = new_kind.to_owned();
                rows.push(csv::StringRecord::from(fields));
            }
        } else {
            rows.push(row);
        }
    }
    if !found {
        return Err(format!("unknown account {account}").into());
    }
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(&headers)?;
    for row in rows {
        writer.write_record(&row)?;
    }
    writer.flush()?;
    Ok(())
}
