use crate::{
    contabilidad::importes::{cents, money},
    contabilidad::{comprobantes, consolidacion, periodos, plan_de_cuentas},
    vouchers::{column, deleted},
};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

const PARAMETER_HEADERS: [&str; 3] = ["key", "value", "description"];
pub(crate) const CANDIDATE_HEADERS: [&str; 18] = [
    "subjournal",
    "account",
    "account_name",
    "balance_level",
    "annex_type",
    "annex",
    "reference_annex",
    "document_type",
    "document_number",
    "document_date",
    "due_date",
    "document_reference_2_type",
    "document_reference_2_number",
    "document_reference_2_date",
    "original_currency",
    "original_balance",
    "other_currency",
    "other_balance",
];

#[derive(Clone)]
pub(crate) struct Parameter {
    pub(crate) value: String,
    description: String,
}

pub(crate) type Parameters = BTreeMap<String, Parameter>;

pub(crate) struct ExchangeRegularizationEquivalenceUpdate {
    pub(crate) line: usize,
    pub(crate) record_key: String,
    pub(crate) field: String,
    pub(crate) source_account: String,
    pub(crate) target_account: String,
}

#[derive(Clone, Eq, Ord, PartialEq, PartialOrd)]
struct CandidateKey {
    account: String,
    balance_level: String,
    annex_type: String,
    annex: String,
    reference_annex: String,
    document_type: String,
    document_number: String,
    document_date: String,
    due_date: String,
    reference_2_type: String,
    reference_2_number: String,
    reference_2_date: String,
}

#[derive(Clone)]
pub(crate) struct RegularizedAccount {
    balance_level: String,
    annex_type: String,
    reference_currency: String,
}

pub fn importar(path: &Path, out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let mut unique_headers = HashSet::new();
    if headers
        .iter()
        .any(|header| header.is_empty() || !unique_headers.insert(header))
    {
        return Err("empty or duplicate legacy column".into());
    }
    let is_deleted = column(&headers, "_deleted")?;
    let table = column(&headers, "TCOD")?;
    let key = column(&headers, "TCLAVE")?;
    let description = column(&headers, "TDESCRI")?;
    let mut parameters = Parameters::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        if deleted(&row[is_deleted])? || row.get(table) != Some("55") {
            continue;
        }
        let row_number = index + 2;
        let code = row[key].trim().to_owned();
        let raw = row[description].as_ref();
        let (value, description) = parse_legacy_parameter(&code, raw)
            .map_err(|error| format!("row {row_number}: {error}"))?;
        let parameter = Parameter { value, description };
        validate_parameter(&code, &parameter)
            .map_err(|error| format!("row {row_number}: {error}"))?;
        if parameters.insert(code.clone(), parameter).is_some() {
            return Err(format!("row {row_number}: duplicate table 55 key {code}").into());
        }
    }
    write_parameters(&parameters, out)
}

pub fn crear(out: impl Write) -> Result<(), Box<dyn Error>> {
    write_parameters(&Parameters::new(), out)
}

pub fn listar(path: &Path, out: impl Write) -> Result<(), Box<dyn Error>> {
    write_parameters(&parse_parameters(&fs::read(path)?)?, out)
}

pub fn consultar(path: &Path, key: &str, out: impl Write) -> Result<(), Box<dyn Error>> {
    let parameters = parse_parameters(&fs::read(path)?)?;
    let parameter = parameters
        .get(key)
        .ok_or_else(|| format!("table 55 parameter {key} not found"))?;
    write_parameters(
        &Parameters::from([(key.to_owned(), parameter.clone())]),
        out,
    )
}

pub fn agregar(
    path: &Path,
    key: &str,
    value: &str,
    description: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut parameters = parse_parameters(&fs::read(path)?)?;
    let parameter = Parameter {
        value: value.trim().to_owned(),
        description: description.trim().to_owned(),
    };
    validate_parameter(key, &parameter)?;
    if parameters.contains_key(key) {
        return Err(format!("table 55 parameter {key} already exists").into());
    }
    parameters.insert(key.to_owned(), parameter);
    write_parameters(&parameters, out)
}

pub fn modificar(
    path: &Path,
    key: &str,
    value: &str,
    description: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut parameters = parse_parameters(&fs::read(path)?)?;
    if !parameters.contains_key(key) {
        return Err(format!("table 55 parameter {key} not found").into());
    }
    let parameter = Parameter {
        value: value.trim().to_owned(),
        description: description.trim().to_owned(),
    };
    validate_parameter(key, &parameter)?;
    parameters.insert(key.to_owned(), parameter);
    write_parameters(&parameters, out)
}

pub fn eliminar(path: &Path, key: &str, out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut parameters = parse_parameters(&fs::read(path)?)?;
    if parameters.remove(key).is_none() {
        return Err(format!("table 55 parameter {key} not found").into());
    }
    write_parameters(&parameters, out)
}

pub(crate) fn aplicar_equivalencias(
    parameters_path: &Path,
    source_accounts_path: &Path,
    target_accounts_path: &Path,
    updates: &[ExchangeRegularizationEquivalenceUpdate],
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut parameters = parse_parameters(&fs::read(parameters_path)?)?;
    let source_accounts = plan_de_cuentas::load_account_settings(&fs::read(source_accounts_path)?)?;
    configured_accounts(&parameters, &source_accounts)?;

    for update in updates {
        if update.field != "value" {
            return Err(format!(
                "row {}: unsupported Table 55 account field {}",
                update.line, update.field
            )
            .into());
        }
        if update.record_key == "SUB" {
            return Err(format!(
                "row {}: Table 55 SUB is not an account setting",
                update.line
            )
            .into());
        }
        let parameter = parameters.get_mut(&update.record_key).ok_or_else(|| {
            format!(
                "row {}: unknown Table 55 account setting {}",
                update.line, update.record_key
            )
        })?;
        if parameter.value != update.source_account {
            return Err(format!(
                "row {}: source_account does not match Table 55 key {}",
                update.line, update.record_key
            )
            .into());
        }
        parameter.value = update.target_account.clone();
        validate_parameter(&update.record_key, parameter)
            .map_err(|error| format!("row {}: {error}", update.line))?;
    }

    let target_accounts = plan_de_cuentas::load_account_settings(&fs::read(target_accounts_path)?)?;
    configured_accounts(&parameters, &target_accounts)?;
    write_parameters(&parameters, out)
}

fn parse_legacy_parameter(key: &str, raw: &str) -> Result<(String, String), Box<dyn Error>> {
    if key == "SUB" {
        let mut fields = raw.splitn(2, char::is_whitespace);
        let value = fields.next().unwrap_or_default().trim().to_owned();
        let description = fields.next().unwrap_or_default().trim().to_owned();
        return Ok((value, description));
    }
    let characters: Vec<_> = raw.chars().collect();
    let value = characters
        .iter()
        .take(8)
        .collect::<String>()
        .trim()
        .to_owned();
    let description = characters
        .iter()
        .skip(12)
        .collect::<String>()
        .trim()
        .to_owned();
    Ok((value, description))
}

fn valid_parameter_key(key: &str) -> bool {
    matches!(key, "SUB" | "XGA" | "XGP")
        || (key.len() == 5
            && key.starts_with("CTA")
            && key[3..].bytes().all(|byte| byte.is_ascii_digit())
            && &key[3..] != "00")
}

fn validate_parameter(key: &str, parameter: &Parameter) -> Result<(), Box<dyn Error>> {
    if !valid_parameter_key(key) {
        return Err(format!("invalid table 55 key {key}").into());
    }
    if parameter.description.trim().is_empty() {
        return Err(format!("table 55 key {key} requires a description").into());
    }
    match key {
        "SUB" if parameter.value == "55" => Ok(()),
        "SUB" => Err("table 55 SUB value must be subjournal 55".into()),
        _ if !valid_account(&parameter.value) => {
            Err(format!("table 55 key {key} must contain a 1 to 8 digit account").into())
        }
        _ => Ok(()),
    }
}

fn valid_account(value: &str) -> bool {
    !value.is_empty() && value.len() <= 8 && value.bytes().all(|byte| byte.is_ascii_digit())
}

pub(crate) fn parse_parameters(data: &[u8]) -> Result<Parameters, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    if reader.headers()?.iter().ne(PARAMETER_HEADERS) {
        return Err(format!(
            "difference-change parameter columns must be {}",
            PARAMETER_HEADERS.join(",")
        )
        .into());
    }
    let mut parameters = Parameters::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        if row.len() != PARAMETER_HEADERS.len() {
            return Err(format!(
                "row {}: expected three difference-change parameter fields",
                index + 2
            )
            .into());
        }
        let parameter = Parameter {
            value: row[1].trim().to_owned(),
            description: row[2].trim().to_owned(),
        };
        validate_parameter(&row[0], &parameter)
            .map_err(|error| format!("row {}: {error}", index + 2))?;
        if parameters.insert(row[0].to_owned(), parameter).is_some() {
            return Err(format!("row {}: duplicate table 55 key", index + 2).into());
        }
    }
    Ok(parameters)
}

fn write_parameters(parameters: &Parameters, out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(PARAMETER_HEADERS)?;
    for (key, parameter) in parameters {
        writer.write_record([key, &parameter.value, &parameter.description])?;
    }
    writer.flush()?;
    Ok(())
}

pub fn generar_diferencia(
    periods: &Path,
    states: &Path,
    journal: &Path,
    accounts: &Path,
    rates: &Path,
    parameters: &Path,
    month: &str,
    cost_centers: Option<&Path>,
    annexes: Option<&Path>,
    document_types: Option<&Path>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    if month.len() != 7 || !comprobantes::valid_date(&format!("{month}-01")) {
        return Err("month must be YYYY-MM".into());
    }
    periodos::validar_consolidado(periods, month)?;
    consolidacion::verificar_meses_hasta(
        periods,
        states,
        journal,
        accounts,
        rates,
        month,
        cost_centers,
        annexes,
        document_types,
    )?;

    let parameter_data = fs::read(parameters)?;
    let parameters = parse_parameters(&parameter_data)?;
    let account_data = fs::read(accounts)?;
    let account_settings = plan_de_cuentas::load_account_settings(&account_data)?;
    let account_names = account_names(&account_data)?;
    let accounts_to_regularize = configured_accounts(&parameters, &account_settings)?;
    let journal_data = fs::read(journal)?;
    let mut reader = csv::Reader::from_reader(journal_data.as_slice());
    let headers = reader.headers()?.clone();
    let date = column(&headers, "date")?;
    let account = column(&headers, "account")?;
    let currency = column(&headers, "currency")?;
    let side = column(&headers, "side")?;
    let amount = column(&headers, "amount")?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let annex = headers.iter().position(|header| header == "annex");
    let reference_annex = headers
        .iter()
        .position(|header| header == "reference_annex");
    let document_type = headers.iter().position(|header| header == "document_type");
    let document_number = headers
        .iter()
        .position(|header| header == "document_number");
    let document_date = headers.iter().position(|header| header == "document_date");
    let due_date = headers.iter().position(|header| header == "due_date");
    let reference_2_type = headers
        .iter()
        .position(|header| header == "document_reference_2_type");
    let reference_2_number = headers
        .iter()
        .position(|header| header == "document_reference_2_number");
    let reference_2_date = headers
        .iter()
        .position(|header| header == "document_reference_2_date");
    let mut balances = BTreeMap::<CandidateKey, [i128; 2]>::new();

    for (index, row) in reader.records().enumerate() {
        let row = row?;
        if crate::vouchers::journal_row_is_deleted(&row, deleted_column, index + 2)? {
            continue;
        }
        if &row[date][..7] > month {
            continue;
        }
        let account_code = &row[account];
        let Some(settings) = accounts_to_regularize.get(account_code) else {
            continue;
        };
        let currency_index = match &row[currency] {
            "MN" => 0,
            "US" => 1,
            value => {
                return Err(format!(
                    "unsupported currency {value} on configured account {account_code}"
                )
                .into());
            }
        };
        let signed = match &row[side] {
            "D" | "+" => cents(&row[amount])?,
            "H" | "-" => cents(&row[amount])?
                .checked_neg()
                .ok_or("difference-change balance overflow")?,
            _ => return Err("invalid debit/credit side".into()),
        };
        let key = candidate_key(
            account_code,
            settings,
            &row,
            annex,
            reference_annex,
            document_type,
            document_number,
            document_date,
            due_date,
            reference_2_type,
            reference_2_number,
            reference_2_date,
        );
        let balance = &mut balances.entry(key).or_default()[currency_index];
        *balance = balance
            .checked_add(signed)
            .ok_or("difference-change balance overflow")?;
    }

    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(CANDIDATE_HEADERS)?;
    for (key, amount) in balances {
        let settings = &accounts_to_regularize[&key.account];
        let original_index = if settings.reference_currency == "MN" {
            0
        } else {
            1
        };
        let other_index = 1 - original_index;
        if amount[original_index] != 0 || amount[other_index] == 0 {
            continue;
        }
        let other_currency = if original_index == 0 { "US" } else { "MN" };
        let account_name = &account_names[&key.account];
        writer.write_record([
            "55",
            key.account.as_str(),
            account_name,
            key.balance_level.as_str(),
            key.annex_type.as_str(),
            key.annex.as_str(),
            key.reference_annex.as_str(),
            key.document_type.as_str(),
            key.document_number.as_str(),
            key.document_date.as_str(),
            key.due_date.as_str(),
            key.reference_2_type.as_str(),
            key.reference_2_number.as_str(),
            key.reference_2_date.as_str(),
            settings.reference_currency.as_str(),
            &money(amount[original_index]),
            other_currency,
            &money(amount[other_index]),
        ])?;
    }
    writer.flush()?;
    Ok(())
}

pub(crate) fn configured_accounts(
    parameters: &Parameters,
    settings: &HashMap<String, plan_de_cuentas::AccountSettings>,
) -> Result<HashMap<String, RegularizedAccount>, Box<dyn Error>> {
    for key in ["SUB", "XGA", "XGP"] {
        if !parameters.contains_key(key) {
            return Err(format!("table 55 is missing required key {key}").into());
        }
    }
    if !parameters.keys().any(|key| key.starts_with("CTA")) {
        return Err("table 55 must configure at least one CTA account".into());
    }
    let mut accounts = HashMap::new();
    let mut seen = HashSet::new();
    for (key, parameter) in parameters {
        if key == "SUB" {
            continue;
        }
        let account = settings
            .get(&parameter.value)
            .ok_or_else(|| format!("table 55 references unknown account {}", parameter.value))?;
        if account.kind == "X" {
            return Err(format!("table 55 account {} is a title account", parameter.value).into());
        }
        if key.starts_with("CTA") {
            if !matches!(account.balance_level.as_str(), "1" | "2" | "3") {
                return Err(format!(
                    "table 55 account {} requires balance level 1, 2, or 3",
                    parameter.value
                )
                .into());
            }
            if matches!(account.balance_level.as_str(), "2" | "3") && account.annex_type.is_empty()
            {
                return Err(format!(
                    "table 55 account {} with balance level {} requires an annex type",
                    parameter.value, account.balance_level
                )
                .into());
            }
            if account.balance_level == "3" && account.requires_document_reference != "S" {
                return Err(format!(
                    "table 55 account {} with balance level 3 requires document reference S",
                    parameter.value
                )
                .into());
            }
            if !matches!(account.reference_currency.as_str(), "MN" | "US") {
                return Err(format!(
                    "table 55 account {} requires reference currency MN or US",
                    parameter.value
                )
                .into());
            }
            if !seen.insert(parameter.value.clone()) {
                return Err(format!(
                    "table 55 contains account {} more than once",
                    parameter.value
                )
                .into());
            }
            accounts.insert(
                parameter.value.clone(),
                RegularizedAccount {
                    balance_level: account.balance_level.clone(),
                    annex_type: account.annex_type.clone(),
                    reference_currency: account.reference_currency.clone(),
                },
            );
        } else if !matches!(key.as_str(), "XGA" | "XGP") {
            return Err(format!("invalid table 55 key {key}").into());
        }
    }
    Ok(accounts)
}

fn candidate_key(
    account: &str,
    settings: &RegularizedAccount,
    row: &csv::StringRecord,
    annex: Option<usize>,
    reference_annex: Option<usize>,
    document_type: Option<usize>,
    document_number: Option<usize>,
    document_date: Option<usize>,
    due_date: Option<usize>,
    reference_2_type: Option<usize>,
    reference_2_number: Option<usize>,
    reference_2_date: Option<usize>,
) -> CandidateKey {
    let level = settings.balance_level.as_str();
    let level_two = matches!(level, "2" | "3");
    let level_three = level == "3";
    CandidateKey {
        account: account.to_owned(),
        balance_level: level.to_owned(),
        annex_type: settings.annex_type.clone(),
        annex: if level_two {
            value(row, annex)
        } else {
            String::new()
        },
        reference_annex: if level_three {
            value(row, reference_annex)
        } else {
            String::new()
        },
        document_type: if level_three {
            value(row, document_type)
        } else {
            String::new()
        },
        document_number: if level_three {
            value(row, document_number)
        } else {
            String::new()
        },
        document_date: if level_three {
            value(row, document_date)
        } else {
            String::new()
        },
        due_date: if level_three {
            value(row, due_date)
        } else {
            String::new()
        },
        reference_2_type: if level_three {
            value(row, reference_2_type)
        } else {
            String::new()
        },
        reference_2_number: if level_three {
            value(row, reference_2_number)
        } else {
            String::new()
        },
        reference_2_date: if level_three {
            value(row, reference_2_date)
        } else {
            String::new()
        },
    }
}

fn value(row: &csv::StringRecord, column: Option<usize>) -> String {
    column
        .and_then(|index| row.get(index))
        .unwrap_or_default()
        .to_owned()
}

fn account_names(data: &[u8]) -> Result<HashMap<String, String>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let code = column(&headers, "code")?;
    let name = column(&headers, "name")?;
    let mut names = HashMap::new();
    for row in reader.records() {
        let row = row?;
        if names
            .insert(row[code].to_owned(), row[name].to_owned())
            .is_some()
        {
            return Err(format!("duplicate account {}", &row[code]).into());
        }
    }
    Ok(names)
}
