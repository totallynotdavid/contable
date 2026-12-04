use crate::vouchers::{column, deleted};
use std::{
    collections::{HashMap, HashSet},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

pub(crate) struct AccountSettings {
    pub(crate) kind: String,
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
    let bank_reconciliation = headers
        .iter()
        .position(|name| name == "bank_reconciliation");
    let mut seen_headers = HashSet::new();
    if headers
        .iter()
        .any(|header| header.is_empty() || !seen_headers.insert(header))
    {
        return Err("account CSV has empty or duplicate columns".into());
    }

    let mut accounts_by_code = HashMap::new();
    for row in reader.records() {
        let row = row?;
        let account = row[code].to_owned();
        if account.is_empty() || row[name].is_empty() {
            return Err("account code and name are required".into());
        }
        let account_type = row[kind].to_owned();
        if !matches!(account_type.as_str(), "A" | "P" | "G" | "V" | "O" | "X") {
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
        let bank_reconciliation = bank_reconciliation
            .map(|index| row[index].to_owned())
            .unwrap_or_default();
        if !matches!(bank_reconciliation.as_str(), "" | "S" | "N") {
            return Err(
                format!("invalid bank reconciliation setting for account {account}").into(),
            );
        }
        let settings = AccountSettings {
            kind: account_type,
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
        if settings.requires_cost_center
            && (!settings.debit_destination.is_empty() || !settings.credit_destination.is_empty())
        {
            return Err(format!(
                "account {account} cannot require a cost center and use fixed destinations"
            )
            .into());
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
    let controls = [
        ("PVNIVEL", "balance_level"),
        ("PVANEXO", "annex_type"),
        ("PVANEXO2", "reference_annex_type"),
        ("PVDOCREF", "requires_document_reference"),
        ("PVFECVEN", "requires_due_date"),
        ("PVDOCRE2", "requires_document_reference_2"),
        ("PMONREF", "reference_currency"),
        ("PVCONBAN", "bank_reconciliation"),
    ];
    let control_columns: Vec<_> = controls
        .iter()
        .map(|(legacy, _)| headers.iter().position(|header| header == *legacy))
        .collect();
    let mapped_columns: HashSet<_> = control_columns.iter().flatten().copied().collect();
    let extra: Vec<_> = headers
        .iter()
        .enumerate()
        .filter(|(i, _)| ![code, name, kind, is_deleted].contains(i) && !mapped_columns.contains(i))
        .collect();
    let mut output_headers = vec!["code".to_owned(), "name".to_owned(), "type".to_owned()];
    output_headers.extend(controls.iter().map(|(_, native)| (*native).to_owned()));
    output_headers.extend(extra.iter().map(|(_, name)| format!("legacy_{name}")));
    let mut writer = csv::Writer::from_writer(out);
    let mut codes = HashSet::new();
    writer.write_record(output_headers)?;
    for row in reader.records() {
        let row = row?;
        if deleted(&row[is_deleted])? {
            continue;
        }
        if row[code].is_empty() || row[name].is_empty() {
            return Err("account code and name are required".into());
        }
        if !codes.insert(row[code].to_owned()) {
            return Err(format!("duplicate account {}", &row[code]).into());
        }
        let mut fields = vec![
            row[code].to_owned(),
            row[name].to_owned(),
            row[kind].to_owned(),
        ];
        fields.extend(
            control_columns
                .iter()
                .map(|index| index.map(|i| row[i].to_owned()).unwrap_or_default()),
        );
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
    if account.is_empty() || account.len() > 8 || !account.bytes().all(|b| b.is_ascii_digit()) {
        return Err("account code must contain one to eight digits".into());
    }
    if description.trim().is_empty() {
        return Err("account name is required".into());
    }
    if !matches!(kind, "A" | "P" | "G" | "V" | "O" | "X") {
        return Err("invalid account type".into());
    }
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let code = column(&headers, "code")?;
    let name = column(&headers, "name")?;
    let typ = column(&headers, "type")?;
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
    if !matches!(kind, "A" | "P" | "G" | "V" | "O" | "X") {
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
