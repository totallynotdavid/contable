use crate::{
    contabilidad::{balance_dimensions::BalanceLevel, moneda::MonedaAsiento},
    vouchers::{column, deleted},
};
use std::{
    collections::{BTreeSet, HashMap, HashSet},
    error::Error,
    path::Path,
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum EstadoCuenta {
    Vigente,
    Anulada,
}

impl EstadoCuenta {
    fn parse(value: &str) -> Result<Self, ()> {
        match value {
            "" | "V" => Ok(Self::Vigente),
            "A" => Ok(Self::Anulada),
            _ => Err(()),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum TipoCuenta {
    A,
    P,
    G,
    V,
    O,
    M,
    X,
}

impl TipoCuenta {
    fn from_code(value: &str) -> Option<Self> {
        match value {
            "A" => Some(Self::A),
            "P" => Some(Self::P),
            "G" => Some(Self::G),
            "V" => Some(Self::V),
            "O" => Some(Self::O),
            "M" => Some(Self::M),
            "X" => Some(Self::X),
            _ => None,
        }
    }

    pub(crate) fn code(self) -> &'static str {
        match self {
            Self::A => "A",
            Self::P => "P",
            Self::G => "G",
            Self::V => "V",
            Self::O => "O",
            Self::M => "M",
            Self::X => "X",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum ModoRegistroCuenta {
    Manual,
    Automatico,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum TipoTasaCuenta {
    Uno,
    Dos,
}

impl TipoTasaCuenta {
    pub(crate) fn table_code(self) -> &'static str {
        match self {
            Self::Uno => "28",
            Self::Dos => "29",
        }
    }
}

#[derive(PartialEq, Eq)]
pub(crate) struct AccountSettings {
    pub(crate) kind: TipoCuenta,
    pub(crate) status: EstadoCuenta,
    pub(crate) requires_cost_center: bool,
    pub(crate) registration_mode: ModoRegistroCuenta,
    pub(crate) debit_destination: String,
    pub(crate) credit_destination: String,
    pub(crate) balance_level: BalanceLevel,
    pub(crate) annex_type: String,
    pub(crate) reference_annex_type: String,
    pub(crate) requires_document_reference: bool,
    pub(crate) requires_due_date: bool,
    pub(crate) requires_document_reference_2: bool,
    pub(crate) reference_currency: Option<MonedaAsiento>,
    pub(crate) bank_reconciliation: bool,
    pub(crate) requires_area: bool,
    pub(crate) inflation_adjustment: bool,
    pub(crate) requires_payment_method: bool,
    pub(crate) tax_rate_type: Option<TipoTasaCuenta>,
}

pub(crate) struct ChartAccountLabel {
    pub(crate) name: String,
    pub(crate) reference_currency: Option<MonedaAsiento>,
}

fn row_is_active(
    row: &csv::StringRecord,
    deleted_column: Option<usize>,
    row_number: usize,
) -> Result<bool, Box<dyn Error>> {
    let Some(column) = deleted_column else {
        return Ok(true);
    };
    deleted(&row[column])
        .map(|is_deleted| !is_deleted)
        .map_err(|error| format!("row {row_number}: {error}").into())
}

fn parse_account_switch(value: &str, setting: &str, account: &str) -> Result<bool, Box<dyn Error>> {
    match value {
        "" | "N" => Ok(false),
        "S" => Ok(true),
        _ => Err(format!("invalid {setting} setting for account {account}").into()),
    }
}

pub(super) fn valid_account_code(account: &str) -> bool {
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
        if !row_is_active(&row, deleted_column, row_number)? {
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
    let deleted_column = headers.iter().position(|header| header == "_deleted");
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
        if !row_is_active(&row, deleted_column, row_number)? {
            continue;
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
    pub(crate) fn requires_annex(&self) -> bool {
        self.balance_level.includes_annex()
    }

    pub(crate) fn validate_fixed_destination_mode(
        &self,
        account: &str,
    ) -> Result<(), Box<dyn Error>> {
        if self.requires_cost_center
            && (!self.debit_destination.is_empty() || !self.credit_destination.is_empty())
        {
            return Err(format!(
                "account {account} cannot require a cost center and configure fixed destinations"
            )
            .into());
        }
        Ok(())
    }

    pub(super) fn has_chart_controls(&self) -> bool {
        self.balance_level != BalanceLevel::Unspecified
            || !self.annex_type.is_empty()
            || !self.reference_annex_type.is_empty()
            || self.requires_document_reference
            || self.requires_due_date
            || self.requires_document_reference_2
            || self.reference_currency.is_some()
            || self.bank_reconciliation
            || self.requires_area
            || self.inflation_adjustment
            || self.requires_payment_method
            || self.tax_rate_type.is_some()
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
    let deleted_column = headers.iter().position(|name| name == "_deleted");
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
        let row_number = index + 2;
        if row.len() != headers.len() {
            return Err(
                format!("row {row_number}: account row has the wrong number of columns").into(),
            );
        }
        if !row_is_active(&row, deleted_column, row_number)? {
            continue;
        }
        let account = row[code].to_owned();
        if account.is_empty() || row[name].is_empty() {
            return Err(format!("row {row_number}: account code and name are required").into());
        }
        if !valid_account_code(&account) {
            return Err(
                format!("row {row_number}: account code must contain one to eight digits").into(),
            );
        }
        let account_type = TipoCuenta::from_code(&row[kind])
            .ok_or_else(|| format!("invalid account type for {account}"))?;
        let balance_level_code = balance_level
            .map(|index| row[index].to_owned())
            .unwrap_or_default();
        let balance_level = BalanceLevel::parse(&balance_level_code)
            .map_err(|_| format!("invalid balance level for account {account}"))?;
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
        let requires_document_reference = parse_account_switch(
            requires_document_reference
                .map(|index| row[index].as_ref())
                .unwrap_or(""),
            "document reference",
            &account,
        )?;
        let requires_due_date = parse_account_switch(
            requires_due_date
                .map(|index| row[index].as_ref())
                .unwrap_or(""),
            "due date",
            &account,
        )?;
        let requires_document_reference_2 = parse_account_switch(
            requires_document_reference_2
                .map(|index| row[index].as_ref())
                .unwrap_or(""),
            "second document reference",
            &account,
        )?;
        let reference_currency = reference_currency
            .map(|index| row[index].as_ref())
            .unwrap_or("");
        let reference_currency = if reference_currency.is_empty() {
            None
        } else {
            Some(
                MonedaAsiento::from_code(reference_currency)
                    .ok_or_else(|| format!("invalid reference currency for account {account}"))?,
            )
        };
        let account_status = status.map(|index| row[index].as_ref()).unwrap_or("V");
        let account_status = EstadoCuenta::parse(account_status)
            .map_err(|_| format!("invalid account status for {account}"))?;
        let registration_mode = match registration_mode
            .map(|index| row[index].as_ref())
            .unwrap_or("")
        {
            "" | "M" => ModoRegistroCuenta::Manual,
            "A" => ModoRegistroCuenta::Automatico,
            _ => return Err(format!("invalid registration mode for account {account}").into()),
        };
        let bank_reconciliation = parse_account_switch(
            bank_reconciliation
                .map(|index| row[index].as_ref())
                .unwrap_or(""),
            "bank reconciliation",
            &account,
        )?;
        let requires_area = parse_account_switch(
            requires_area.map(|index| row[index].as_ref()).unwrap_or(""),
            "area",
            &account,
        )?;
        let inflation_adjustment = parse_account_switch(
            inflation_adjustment
                .map(|index| row[index].as_ref())
                .unwrap_or(""),
            "inflation adjustment",
            &account,
        )?;
        let requires_payment_method = parse_account_switch(
            requires_payment_method
                .map(|index| row[index].as_ref())
                .unwrap_or(""),
            "payment method",
            &account,
        )?;
        let tax_rate_type = match tax_rate_type.map(|index| row[index].as_ref()).unwrap_or("") {
            "" => None,
            "1" => Some(TipoTasaCuenta::Uno),
            "2" => Some(TipoTasaCuenta::Dos),
            _ => return Err(format!("invalid tax rate type for account {account}").into()),
        };
        if (tax_rate_type == Some(TipoTasaCuenta::Uno) && !account.starts_with("422"))
            || (tax_rate_type == Some(TipoTasaCuenta::Dos) && !account.starts_with("401"))
        {
            return Err(format!("tax rate type is not valid for account {account}").into());
        }
        let settings = AccountSettings {
            kind: account_type,
            status: account_status,
            requires_cost_center: match requires_cost_center.map(|i| &row[i]).unwrap_or("") {
                "" | "false" => false,
                "true" => true,
                _ => {
                    return Err(format!("invalid cost center setting for account {account}").into());
                }
            },
            registration_mode,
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
        if settings.kind == crate::contabilidad::plan_de_cuentas::TipoCuenta::X
            && (settings.requires_cost_center
                || settings.registration_mode == ModoRegistroCuenta::Automatico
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
            if target.kind == crate::contabilidad::plan_de_cuentas::TipoCuenta::X {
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
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let mut accounts = HashMap::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let row_number = index + 2;
        if row.len() != headers.len() {
            return Err(
                format!("row {row_number}: account row has the wrong number of columns").into(),
            );
        }
        if !row_is_active(&row, deleted_column, row_number)? {
            continue;
        }
        let account = row[code].to_owned();
        let account_name = row[name].to_owned();
        let currency = reference_currency
            .map(|index| row[index].as_ref())
            .unwrap_or("");
        if account.is_empty() || account_name.trim().is_empty() {
            return Err("account code and name are required".into());
        }
        let currency = if currency.is_empty() {
            None
        } else {
            Some(
                MonedaAsiento::from_code(currency)
                    .ok_or_else(|| format!("invalid reference currency for account {account}"))?,
            )
        };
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
