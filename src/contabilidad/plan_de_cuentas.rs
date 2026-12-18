mod configuracion;

use super::formatos_cuenta;
use crate::vouchers::{column, deleted, journal_row_is_deleted};
use configuracion::valid_account_code;
pub(crate) use configuracion::{
    AccountSettings, ChartAccountLabel, EstadoCuenta, ModoRegistroCuenta, TipoCuenta,
    TipoTasaCuenta, cost_center_enabled, fixed_destinations_for_annex_type, load_account_settings,
    load_active_account_names, load_area_account_codes, load_catalog,
};
use std::{collections::HashSet, error::Error, fs, io::Write, path::Path};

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
            || settings.registration_mode == ModoRegistroCuenta::Automatico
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
    let settings = load_account_settings(&updated)?;
    settings
        .get(account)
        .ok_or("unknown account")?
        .validate_fixed_destination_mode(account)?;
    out.write_all(&updated)?;
    Ok(())
}

pub fn configurar_externa(
    path: &Path,
    external_accounts_path: &Path,
    account: &str,
    external_account: &str,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    if account.is_empty() {
        return Err("account code is required".into());
    }
    let external_account = if external_account.is_empty() {
        ""
    } else {
        let external_accounts = super::ctplex01::load_file(external_accounts_path)?;
        if !external_accounts.contains_key(external_account) {
            return Err(format!("unknown external account {external_account}").into());
        }
        external_account
    };

    let mut reader = csv::Reader::from_path(path)?;
    let source_headers = reader.headers()?.clone();
    let code = column(&source_headers, "code")?;
    let name = column(&source_headers, "name")?;
    let external = source_headers
        .iter()
        .position(|header| header == "legacy_PCTAEXT");
    let mut headers: Vec<_> = source_headers.iter().map(str::to_owned).collect();
    let mut seen_headers = HashSet::new();
    if headers
        .iter()
        .any(|header| header.is_empty() || !seen_headers.insert(header.clone()))
    {
        return Err("account CSV has empty or duplicate columns".into());
    }
    let external = external.unwrap_or_else(|| {
        headers.push("legacy_PCTAEXT".to_owned());
        headers.len() - 1
    });

    let mut found = false;
    let mut codes = HashSet::new();
    let mut rows = Vec::new();
    for (index, record) in reader.records().enumerate() {
        let record = record?;
        let row_number = index + 2;
        if record.len() != source_headers.len() {
            return Err(
                format!("row {row_number}: account row has the wrong number of columns").into(),
            );
        }
        let code_value = record[code].trim();
        if code_value.is_empty() || record[name].trim().is_empty() {
            return Err(format!("row {row_number}: account code and name are required").into());
        }
        if !codes.insert(code_value.to_owned()) {
            return Err(format!("row {row_number}: duplicate account {code_value}").into());
        }
        let mut fields: Vec<_> = record.iter().map(str::to_owned).collect();
        fields.resize(headers.len(), String::new());
        if code_value == account {
            fields[external] = external_account.to_owned();
            found = true;
        }
        rows.push(csv::StringRecord::from(fields));
    }
    if !found {
        return Err(format!("unknown account {account}").into());
    }

    let mut writer = csv::Writer::from_writer(&mut out);
    writer.write_record(headers)?;
    for row in rows {
        writer.write_record(&row)?;
    }
    writer.flush()?;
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
    if settings.kind == crate::contabilidad::plan_de_cuentas::TipoCuenta::X {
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
            Self::Balance => {
                settings.kind == crate::contabilidad::plan_de_cuentas::TipoCuenta::A
                    || settings.kind == crate::contabilidad::plan_de_cuentas::TipoCuenta::P
            }
            Self::Function => settings.kind == crate::contabilidad::plan_de_cuentas::TipoCuenta::G,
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
    let headers = reader.headers()?.clone();
    let index = column(&headers, "account")?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let mut found = false;
    for (row_index, row) in reader.records().enumerate() {
        let row = row?;
        if journal_row_is_deleted(&row, deleted_column, row_index + 2)? {
            continue;
        }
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
