use crate::{
    contabilidad::importes::{cents, money},
    contabilidad::{
        comprobantes, consolidacion, periodos, plan_de_cuentas, subdiarios, tipo_cambio,
    },
    vouchers::{column, deleted},
};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    error::Error,
    ffi::OsString,
    fs,
    io::Write,
    path::Path,
};

const PARAMETER_HEADERS: [&str; 4] = ["key", "value", "rate_type", "description"];
pub const CONFIGURATION_USAGE: &str = "contable asientos-fasb52 crear | importar CTG.csv | listar PARAMETERS.csv | consultar PARAMETERS.csv KEY | agregar PARAMETERS.csv KEY VALUE RATE_TYPE DESCRIPTION | modificar PARAMETERS.csv KEY VALUE RATE_TYPE DESCRIPTION | eliminar PARAMETERS.csv KEY";
const CANDIDATE_HEADERS: [&str; 24] = [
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
    "reference_currency",
    "reference_balance",
    "other_currency",
    "current_balance",
    "rate_type",
    "closing_rate",
    "target_balance",
    "adjustment",
    "gain_account",
    "loss_account",
];
#[derive(Clone)]
struct Parameter {
    value: String,
    rate_type: String,
    description: String,
}

type Parameters = BTreeMap<String, Parameter>;

pub(crate) struct Fasb52EquivalenceUpdate {
    pub(crate) line: usize,
    pub(crate) record_key: String,
    pub(crate) field: String,
    pub(crate) source_account: String,
    pub(crate) target_account: String,
}

#[derive(Clone)]
struct FasbAccount {
    balance_level: String,
    annex_type: String,
    reference_currency: String,
    rate_type: String,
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
    reference_currency: String,
    rate_type: String,
}

#[derive(Clone)]
struct Rate {
    buy: i128,
    sell: i128,
    buy_text: String,
    sell_text: String,
}

struct Fasb52Posting {
    candidate: Option<csv::StringRecord>,
    account: String,
    side: String,
    amount: i128,
}

#[derive(Default)]
struct Fasb52CurrencyPostings {
    source: Vec<Fasb52Posting>,
    counter: BTreeMap<(String, String), i128>,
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
        if deleted(&row[is_deleted])? || row.get(table) != Some("58") {
            continue;
        }
        let code = row[key].trim().to_owned();
        let parameter = parse_legacy_parameter(&code, &row[description])
            .map_err(|error| format!("row {}: {error}", index + 2))?;
        validate_parameter(&code, &parameter)
            .map_err(|error| format!("row {}: {error}", index + 2))?;
        if parameters.insert(code.clone(), parameter).is_some() {
            return Err(format!("row {}: duplicate table 58 key {code}", index + 2).into());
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
        .ok_or_else(|| format!("table 58 parameter {key} not found"))?;
    write_parameters(
        &Parameters::from([(key.to_owned(), parameter.clone())]),
        out,
    )
}

pub fn agregar(
    path: &Path,
    key: &str,
    value: &str,
    rate_type: &str,
    description: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut parameters = parse_parameters(&fs::read(path)?)?;
    let parameter = Parameter {
        value: value.trim().to_owned(),
        rate_type: rate_type.trim().to_owned(),
        description: description.trim().to_owned(),
    };
    validate_parameter(key, &parameter)?;
    if parameters.contains_key(key) {
        return Err(format!("table 58 parameter {key} already exists").into());
    }
    parameters.insert(key.to_owned(), parameter);
    write_parameters(&parameters, out)
}

pub fn modificar(
    path: &Path,
    key: &str,
    value: &str,
    rate_type: &str,
    description: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut parameters = parse_parameters(&fs::read(path)?)?;
    if !parameters.contains_key(key) {
        return Err(format!("table 58 parameter {key} not found").into());
    }
    let parameter = Parameter {
        value: value.trim().to_owned(),
        rate_type: rate_type.trim().to_owned(),
        description: description.trim().to_owned(),
    };
    validate_parameter(key, &parameter)?;
    parameters.insert(key.to_owned(), parameter);
    write_parameters(&parameters, out)
}

pub fn eliminar(path: &Path, key: &str, out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut parameters = parse_parameters(&fs::read(path)?)?;
    if parameters.remove(key).is_none() {
        return Err(format!("table 58 parameter {key} not found").into());
    }
    write_parameters(&parameters, out)
}

pub fn run_configuration(args: &[OsString], usage: &str) -> Result<(), Box<dyn Error>> {
    let text = |index: usize| args[index].to_string_lossy();
    match args
        .get(2)
        .map(|value| value.to_string_lossy().into_owned())
        .as_deref()
    {
        Some("crear") if args.len() == 3 => crear(std::io::stdout().lock()),
        Some("listar") if args.len() == 4 => listar(Path::new(&args[3]), std::io::stdout().lock()),
        Some("consultar") if args.len() == 5 => {
            consultar(Path::new(&args[3]), &text(4), std::io::stdout().lock())
        }
        Some("agregar") if args.len() == 8 => agregar(
            Path::new(&args[3]),
            &text(4),
            &text(5),
            &text(6),
            &text(7),
            std::io::stdout().lock(),
        ),
        Some("modificar") if args.len() == 8 => modificar(
            Path::new(&args[3]),
            &text(4),
            &text(5),
            &text(6),
            &text(7),
            std::io::stdout().lock(),
        ),
        Some("eliminar") if args.len() == 5 => {
            eliminar(Path::new(&args[3]), &text(4), std::io::stdout().lock())
        }
        Some("importar") if args.len() == 4 => {
            importar(Path::new(&args[3]), std::io::stdout().lock())
        }
        _ => Err(usage.into()),
    }
}

pub(crate) fn aplicar_equivalencias(
    parameters_path: &Path,
    source_accounts_path: &Path,
    target_accounts_path: &Path,
    updates: &[Fasb52EquivalenceUpdate],
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut parameters = parse_parameters(&fs::read(parameters_path)?)?;
    let source_accounts = plan_de_cuentas::load_account_settings(&fs::read(source_accounts_path)?)?;
    configured_accounts(&parameters, &source_accounts)?;

    for update in updates {
        if update.field != "value" {
            return Err(format!(
                "row {}: unsupported Table 58 account field {}",
                update.line, update.field
            )
            .into());
        }
        if matches!(update.record_key.as_str(), "SUB" | "XMON") {
            return Err(format!(
                "row {}: Table 58 {} is not an account setting",
                update.line, update.record_key
            )
            .into());
        }
        let parameter = parameters.get_mut(&update.record_key).ok_or_else(|| {
            format!(
                "row {}: unknown Table 58 account setting {}",
                update.line, update.record_key
            )
        })?;
        if parameter.value != update.source_account {
            return Err(format!(
                "row {}: source_account does not match Table 58 key {}",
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

fn parse_legacy_parameter(key: &str, raw: &str) -> Result<Parameter, Box<dyn Error>> {
    if key == "SUB" {
        let (value, description) = split_value(raw);
        return Ok(Parameter {
            value,
            rate_type: String::new(),
            description,
        });
    }
    if key == "XMON" {
        return Ok(Parameter {
            value: raw.split_whitespace().next().unwrap_or_default().to_owned(),
            rate_type: String::new(),
            description: String::new(),
        });
    }
    let characters: Vec<_> = raw.chars().collect();
    Ok(Parameter {
        value: characters
            .iter()
            .take(8)
            .collect::<String>()
            .trim()
            .to_owned(),
        rate_type: characters
            .get(9)
            .copied()
            .unwrap_or(' ')
            .to_string()
            .trim()
            .to_owned(),
        description: characters
            .iter()
            .skip(18)
            .collect::<String>()
            .trim()
            .to_owned(),
    })
}

fn split_value(raw: &str) -> (String, String) {
    let mut fields = raw.splitn(2, char::is_whitespace);
    (
        fields.next().unwrap_or_default().trim().to_owned(),
        fields.next().unwrap_or_default().trim().to_owned(),
    )
}

fn valid_parameter_key(key: &str) -> bool {
    matches!(key, "SUB" | "XGA" | "XGP" | "XMON")
        || (key.len() == 5
            && key.starts_with("CTA")
            && key[3..].bytes().all(|byte| byte.is_ascii_digit())
            && &key[3..] != "00")
}

fn validate_parameter(key: &str, parameter: &Parameter) -> Result<(), Box<dyn Error>> {
    if !valid_parameter_key(key) {
        return Err(format!("invalid table 58 key {key}").into());
    }
    match key {
        "SUB" if parameter.value != "56" => {
            return Err("table 58 SUB value must be subjournal 56".into());
        }
        "XMON" if parameter.value != "UZ" => {
            return Err("table 58 XMON value must be UZ".into());
        }
        "SUB" | "XMON" => {
            if !parameter.rate_type.is_empty() {
                return Err(format!("table 58 key {key} cannot have a rate type").into());
            }
        }
        _ => {
            if !valid_account(&parameter.value) {
                return Err(
                    format!("table 58 key {key} must contain a 1 to 8 digit account").into(),
                );
            }
            if !matches!(parameter.rate_type.as_str(), "M" | "V") {
                return Err(format!("table 58 key {key} rate type must be M or V").into());
            }
            if parameter.description.trim().is_empty() {
                return Err(format!("table 58 key {key} requires a description").into());
            }
        }
    }
    Ok(())
}

fn valid_account(value: &str) -> bool {
    !value.is_empty() && value.len() <= 8 && value.bytes().all(|byte| byte.is_ascii_digit())
}

fn parse_parameters(data: &[u8]) -> Result<Parameters, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    if reader.headers()?.iter().ne(PARAMETER_HEADERS) {
        return Err(format!(
            "FASB52 parameter columns must be {}",
            PARAMETER_HEADERS.join(",")
        )
        .into());
    }
    let mut parameters = Parameters::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        if row.len() != PARAMETER_HEADERS.len() {
            return Err(format!("row {}: expected four FASB52 parameter fields", index + 2).into());
        }
        let parameter = Parameter {
            value: row[1].trim().to_owned(),
            rate_type: row[2].trim().to_owned(),
            description: row[3].trim().to_owned(),
        };
        validate_parameter(&row[0], &parameter)
            .map_err(|error| format!("row {}: {error}", index + 2))?;
        if parameters.insert(row[0].to_owned(), parameter).is_some() {
            return Err(format!("row {}: duplicate table 58 key", index + 2).into());
        }
    }
    Ok(parameters)
}

fn write_parameters(parameters: &Parameters, out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(PARAMETER_HEADERS)?;
    for (key, parameter) in parameters {
        writer.write_record([
            key,
            &parameter.value,
            &parameter.rate_type,
            &parameter.description,
        ])?;
    }
    writer.flush()?;
    Ok(())
}

pub fn calcular(
    periods: &Path,
    states: &Path,
    journal: &Path,
    accounts: &Path,
    rates: &Path,
    parameters: &Path,
    month: &str,
    annexes: Option<&Path>,
    document_types: Option<&Path>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    if month.len() != 7 || !comprobantes::valid_date(&format!("{month}-01")) {
        return Err("month must be YYYY-MM".into());
    }
    periodos::validar_consolidado(periods, month)?;
    periodos::validar_abierto(periods, month)?;
    consolidacion::verificar_meses_hasta(
        periods,
        states,
        journal,
        accounts,
        rates,
        month,
        None,
        annexes,
        document_types,
    )?;
    let cutoff = month_end(month)?;
    consolidacion::verificar_vouchers_hasta_fecha(
        states,
        journal,
        accounts,
        &cutoff,
        None,
        annexes,
        document_types,
    )?;

    let parameters = parse_parameters(&fs::read(parameters)?)?;
    let account_data = fs::read(accounts)?;
    let account_settings = plan_de_cuentas::load_account_settings(&account_data)?;
    let account_names = account_names(&account_data)?;
    let configured = configured_accounts(&parameters, &account_settings)?;
    let closing_rate = closing_rate(rates, &cutoff)?;
    let annex_currencies = annexes
        .map(load_annex_currencies)
        .transpose()?
        .unwrap_or_default();
    if configured
        .values()
        .any(|account| matches!(account.balance_level.as_str(), "2" | "3"))
        && annexes.is_none()
    {
        return Err("annexes are required for level 2 and 3 FASB52 accounts".into());
    }
    if configured
        .values()
        .any(|account| account.balance_level == "3")
        && document_types.is_none()
    {
        return Err("document types are required for level 3 FASB52 accounts".into());
    }
    let balances = calculate_balances(
        journal,
        &configured,
        &annex_currencies,
        annexes.is_some(),
        &cutoff,
    )?;
    let gain_account = &parameters["XGA"].value;
    let loss_account = &parameters["XGP"].value;
    write_candidates(
        &balances,
        &account_names,
        &closing_rate,
        gain_account,
        loss_account,
        out,
    )
}

pub fn generar_asiento(
    periods: &Path,
    states: &Path,
    journal: &Path,
    accounts: &Path,
    rates: &Path,
    parameters: &Path,
    subjournals: &Path,
    month: &str,
    annexes: Option<&Path>,
    document_types: Option<&Path>,
    output_dir: &Path,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut candidate_data = Vec::new();
    calcular(
        periods,
        states,
        journal,
        accounts,
        rates,
        parameters,
        month,
        annexes,
        document_types,
        &mut candidate_data,
    )?;

    let parameters = parse_parameters(&fs::read(parameters)?)?;
    let account_data = fs::read(accounts)?;
    let account_settings = plan_de_cuentas::load_account_settings(&account_data)?;
    let configured = configured_accounts(&parameters, &account_settings)?;
    let subjournal_names = subdiarios::load_names(subjournals)?;
    let subjournal = &parameters["SUB"].value;
    if !subjournal_names.contains_key(subjournal) {
        return Err(format!("subjournal {subjournal} is missing from Table 02").into());
    }
    let gain_account = &parameters["XGA"].value;
    let loss_account = &parameters["XGP"].value;
    validate_fasb52_counter_account(&account_settings, gain_account)?;
    validate_fasb52_counter_account(&account_settings, loss_account)?;
    if gain_account == loss_account {
        return Err("FASB52 gain and loss accounts must be different".into());
    }

    let posting_date = month_end(month)?;
    let month_digits = &month[5..7];
    let usd_voucher = format!("{month_digits}0001");
    let mn_voucher = format!("{month_digits}0002");
    validate_fasb52_voucher_numbers(journal, month, &usd_voucher, &mn_voucher)?;

    let postings =
        collect_fasb52_postings(&candidate_data, &parameters, &account_settings, &configured)?;
    if postings.is_empty() {
        return Err("no FASB52 adjustment candidates".into());
    }

    let journal_data = fs::read(journal)?;
    let mut journal_reader = csv::Reader::from_reader(journal_data.as_slice());
    let journal_headers = journal_reader.headers()?.clone();
    comprobantes::unique_columns(&journal_headers, "journal")?;
    if journal_headers.iter().any(|header| {
        matches!(
            header,
            "mn_amount" | "us_amount" | "voucher_description" | "voucher_conversion"
        )
    }) {
        return Err("journal has reserved FASB52 voucher-template columns".into());
    }
    let mut output_headers = Vec::new();
    for header in &journal_headers {
        match header.as_ref() {
            "currency" => {}
            "amount" => {
                output_headers.push("mn_amount".to_owned());
                output_headers.push("us_amount".to_owned());
            }
            _ => output_headers.push(header.to_owned()),
        }
    }
    output_headers.push("voucher_description".to_owned());

    let mut files = Vec::new();
    let mut manifest = csv::Writer::from_writer(Vec::new());
    manifest.write_record(["currency", "voucher", "file", "detail_lines"])?;
    for currency in ["US", "MN"] {
        let Some(currency_postings) = postings.get(currency) else {
            continue;
        };
        let voucher = if currency == "US" {
            &usd_voucher
        } else {
            &mn_voucher
        };
        let mut output = csv::Writer::from_writer(Vec::new());
        output.write_record(&output_headers)?;
        let mut sequence = 0usize;
        for line in &currency_postings.source {
            sequence += 1;
            write_fasb52_posting_row(
                &mut output,
                &output_headers,
                &CANDIDATE_HEADERS,
                line.candidate.as_ref(),
                &posting_date,
                subjournal,
                voucher,
                &line.account,
                &line.side,
                line.amount,
                currency,
                sequence,
            )?;
        }
        for ((account, side), amount) in &currency_postings.counter {
            sequence += 1;
            write_fasb52_posting_row(
                &mut output,
                &output_headers,
                &CANDIDATE_HEADERS,
                None,
                &posting_date,
                subjournal,
                voucher,
                account,
                side,
                *amount,
                currency,
                sequence,
            )?;
        }
        output.flush()?;
        let file = format!("fasb52-{month}-{currency}.csv");
        files.push((OsString::from(&file), output.into_inner()?));
        manifest.write_record([currency, voucher, &file, &sequence.to_string()])?;
    }
    manifest.flush()?;
    write_fasb52_directory(output_dir, &files)?;
    out.write_all(&manifest.into_inner()?)?;
    Ok(())
}

fn collect_fasb52_postings(
    candidate_data: &[u8],
    parameters: &Parameters,
    account_settings: &HashMap<String, plan_de_cuentas::AccountSettings>,
    configured: &HashMap<String, FasbAccount>,
) -> Result<BTreeMap<String, Fasb52CurrencyPostings>, Box<dyn Error>> {
    let gain_account = &parameters["XGA"].value;
    let loss_account = &parameters["XGP"].value;
    let mut reader = csv::Reader::from_reader(candidate_data);
    let headers = reader.headers()?.clone();
    if headers.iter().ne(CANDIDATE_HEADERS) {
        return Err("internal FASB52 candidate columns do not match the posting format".into());
    }
    let column_indexes = Fasb52CandidateColumns::new(&headers)?;
    let mut postings = BTreeMap::<String, Fasb52CurrencyPostings>::new();
    for (index, record) in reader.records().enumerate() {
        let row = record?;
        let row_number = index + 2;
        if row.len() != headers.len() {
            return Err(
                format!("candidate row {row_number} has the wrong number of fields").into(),
            );
        }
        let account = row[column_indexes.account].to_owned();
        let account_config = configured
            .get(&account)
            .ok_or_else(|| format!("candidate account {account} is not configured in Table 58"))?;
        let settings = account_settings.get(&account).ok_or_else(|| {
            format!("candidate row {row_number} references unknown account {account}")
        })?;
        if row[column_indexes.balance_level] != settings.balance_level
            || row[column_indexes.annex_type] != settings.annex_type
            || row[column_indexes.rate_type] != account_config.rate_type
            || row[column_indexes.gain_account] != *gain_account
            || row[column_indexes.loss_account] != *loss_account
        {
            return Err(format!(
                "candidate row {row_number} no longer matches its FASB52 settings"
            )
            .into());
        }
        if account == gain_account.as_str() || account == loss_account.as_str() {
            return Err(format!(
                "candidate account {account} is also a FASB52 gain or loss account"
            )
            .into());
        }
        let reference_currency = &row[column_indexes.reference_currency];
        let currency = &row[column_indexes.other_currency];
        if !matches!(reference_currency, "MN" | "US")
            || !matches!(currency, "MN" | "US")
            || reference_currency == currency
        {
            return Err(format!("candidate row {row_number} has invalid currencies").into());
        }
        let reference_balance = cents(&row[column_indexes.reference_balance])?;
        let current_balance = cents(&row[column_indexes.current_balance])?;
        let target_balance = cents(&row[column_indexes.target_balance])?;
        let adjustment = cents(&row[column_indexes.adjustment])?;
        if reference_balance == 0
            || adjustment == 0
            || target_balance.checked_sub(current_balance) != Some(adjustment)
        {
            return Err(format!("candidate row {row_number} has inconsistent balances").into());
        }
        validate_fasb52_source_account(settings, &account, &row, &column_indexes)?;

        let is_gain = match settings.kind.as_str() {
            "A" => adjustment.signum() == reference_balance.signum(),
            "P" => adjustment.signum() != reference_balance.signum(),
            value => {
                return Err(
                    format!("FASB52 account {account} must be type A or P; found {value}").into(),
                );
            }
        };
        let counter_account = if is_gain { gain_account } else { loss_account };
        let side = if adjustment > 0 { "D" } else { "H" };
        let counter_side = if side == "D" { "H" } else { "D" };
        let amount = adjustment
            .checked_abs()
            .ok_or("FASB52 posting amount overflow")?;
        let currency_postings = postings.entry(currency.to_owned()).or_default();
        currency_postings.source.push(Fasb52Posting {
            candidate: Some(row),
            account,
            side: side.to_owned(),
            amount,
        });
        let total = currency_postings
            .counter
            .entry((counter_account.to_owned(), counter_side.to_owned()))
            .or_default();
        *total = total
            .checked_add(amount)
            .ok_or("FASB52 posting total overflow")?;
    }
    Ok(postings)
}

struct Fasb52CandidateColumns {
    account: usize,
    balance_level: usize,
    annex_type: usize,
    annex: usize,
    reference_annex: usize,
    document_type: usize,
    document_number: usize,
    document_date: usize,
    due_date: usize,
    reference_2_type: usize,
    reference_2_number: usize,
    reference_2_date: usize,
    reference_currency: usize,
    reference_balance: usize,
    other_currency: usize,
    current_balance: usize,
    rate_type: usize,
    target_balance: usize,
    adjustment: usize,
    gain_account: usize,
    loss_account: usize,
}

impl Fasb52CandidateColumns {
    fn new(headers: &csv::StringRecord) -> Result<Self, Box<dyn Error>> {
        Ok(Self {
            account: column(headers, "account")?,
            balance_level: column(headers, "balance_level")?,
            annex_type: column(headers, "annex_type")?,
            annex: column(headers, "annex")?,
            reference_annex: column(headers, "reference_annex")?,
            document_type: column(headers, "document_type")?,
            document_number: column(headers, "document_number")?,
            document_date: column(headers, "document_date")?,
            due_date: column(headers, "due_date")?,
            reference_2_type: column(headers, "document_reference_2_type")?,
            reference_2_number: column(headers, "document_reference_2_number")?,
            reference_2_date: column(headers, "document_reference_2_date")?,
            reference_currency: column(headers, "reference_currency")?,
            reference_balance: column(headers, "reference_balance")?,
            other_currency: column(headers, "other_currency")?,
            current_balance: column(headers, "current_balance")?,
            rate_type: column(headers, "rate_type")?,
            target_balance: column(headers, "target_balance")?,
            adjustment: column(headers, "adjustment")?,
            gain_account: column(headers, "gain_account")?,
            loss_account: column(headers, "loss_account")?,
        })
    }
}

fn validate_fasb52_voucher_numbers(
    journal: &Path,
    month: &str,
    usd_voucher: &str,
    mn_voucher: &str,
) -> Result<(), Box<dyn Error>> {
    let data = fs::read(journal)?;
    let mut reader = csv::Reader::from_reader(data.as_slice());
    let headers = reader.headers()?.clone();
    let date = column(&headers, "date")?;
    let subjournal = column(&headers, "subjournal")?;
    let voucher = column(&headers, "voucher")?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        if row.len() != headers.len() {
            return Err(format!("journal row {} has the wrong number of fields", index + 2).into());
        }
        if let Some(column) = deleted_column
            && deleted(&row[column])?
        {
            continue;
        }
        if row.get(date).and_then(|value| value.get(..7)) == Some(month)
            && row.get(subjournal) == Some("56")
            && [usd_voucher, mn_voucher].contains(&row.get(voucher).unwrap_or_default())
        {
            return Err(
                format!("FASB52 voucher {} already exists in {month}", &row[voucher]).into(),
            );
        }
    }
    Ok(())
}

fn validate_fasb52_counter_account(
    accounts: &HashMap<String, plan_de_cuentas::AccountSettings>,
    account: &str,
) -> Result<(), Box<dyn Error>> {
    let settings = accounts
        .get(account)
        .ok_or_else(|| format!("FASB52 counter-account {account} does not exist"))?;
    if settings.kind == "X"
        || settings.requires_cost_center
        || settings.requires_area == "S"
        || !settings.annex_type.is_empty()
        || !settings.reference_annex_type.is_empty()
        || settings.requires_document_reference == "S"
        || settings.requires_due_date == "S"
        || settings.requires_document_reference_2 == "S"
        || settings.requires_payment_method == "S"
        || !settings.tax_rate_type.is_empty()
        || settings.registration_mode == "A"
        || !matches!(settings.balance_level.as_str(), "" | "1")
    {
        return Err(format!(
            "FASB52 counter-account {account} requires detail fields this workflow does not provide"
        )
        .into());
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn validate_fasb52_source_account(
    settings: &plan_de_cuentas::AccountSettings,
    account: &str,
    row: &csv::StringRecord,
    columns: &Fasb52CandidateColumns,
) -> Result<(), Box<dyn Error>> {
    if settings.requires_cost_center || settings.requires_area == "S" {
        return Err(format!(
            "FASB52 account {account} requires a cost center or area not retained by the candidate"
        )
        .into());
    }
    if settings.requires_payment_method == "S" || !settings.tax_rate_type.is_empty() {
        return Err(format!(
            "FASB52 account {account} requires payment or tax fields not retained by the candidate"
        )
        .into());
    }
    if settings.registration_mode == "A" {
        return Err(
            format!("FASB52 account {account} is configured for automatic registration").into(),
        );
    }
    if !settings.annex_type.is_empty() && row[columns.annex].is_empty() {
        return Err(format!("FASB52 account {account} requires an annex").into());
    }
    if !settings.reference_annex_type.is_empty() && row[columns.reference_annex].is_empty() {
        return Err(format!("FASB52 account {account} requires a reference annex").into());
    }
    if settings.requires_document_reference == "S"
        && (row[columns.document_type].is_empty()
            || row[columns.document_number].is_empty()
            || row[columns.document_date].is_empty()
            || !comprobantes::valid_date(&row[columns.document_date]))
    {
        return Err(format!("FASB52 account {account} requires a valid document reference").into());
    }
    if settings.requires_due_date == "S"
        && (row[columns.due_date].is_empty() || !comprobantes::valid_date(&row[columns.due_date]))
    {
        return Err(format!("FASB52 account {account} requires a valid due date").into());
    }
    if settings.requires_document_reference_2 == "S"
        && (row[columns.reference_2_type].is_empty()
            || row[columns.reference_2_number].is_empty()
            || row[columns.reference_2_date].is_empty()
            || !comprobantes::valid_date(&row[columns.reference_2_date]))
    {
        return Err(
            format!("FASB52 account {account} requires a valid second document reference").into(),
        );
    }
    Ok(())
}

fn write_fasb52_posting_row<W: Write>(
    writer: &mut csv::Writer<W>,
    output_headers: &[String],
    candidate_headers: &[&str],
    candidate: Option<&csv::StringRecord>,
    date: &str,
    subjournal: &str,
    voucher: &str,
    account: &str,
    side: &str,
    amount: i128,
    currency: &str,
    sequence: usize,
) -> Result<(), Box<dyn Error>> {
    let candidate_value = |name: &str| {
        candidate
            .and_then(|row| {
                candidate_headers
                    .iter()
                    .position(|header| *header == name)
                    .and_then(|index| row.get(index))
            })
            .unwrap_or_default()
    };
    let mut row = Vec::with_capacity(output_headers.len());
    for header in output_headers {
        row.push(match header.as_str() {
            "date" => date.to_owned(),
            "subjournal" => subjournal.to_owned(),
            "voucher" => voucher.to_owned(),
            "_deleted" => "false".to_owned(),
            "account" => account.to_owned(),
            "side" => side.to_owned(),
            "mn_amount" if currency == "MN" => money(amount),
            "us_amount" if currency == "US" => money(amount),
            "mn_amount" | "us_amount" => String::new(),
            "memo" => "Ajuste diferencia de cambio FASB52".to_owned(),
            "sequence" => sequence.to_string(),
            "voucher_description" => "Ajuste diferencia de cambio FASB52".to_owned(),
            _ => candidate_value(header).to_owned(),
        });
    }
    writer.write_record(row)?;
    Ok(())
}

fn write_fasb52_directory(
    output_dir: &Path,
    files: &[(OsString, Vec<u8>)],
) -> Result<(), Box<dyn Error>> {
    match fs::symlink_metadata(output_dir) {
        Ok(_) => return Err(format!("output path {} already exists", output_dir.display()).into()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => return Err(error.into()),
    }
    let parent = output_dir
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    if !parent.is_dir() {
        return Err(format!("output parent {} is not a directory", parent.display()).into());
    }
    let name = output_dir
        .file_name()
        .ok_or_else(|| format!("{} has no directory name", output_dir.display()))?
        .to_string_lossy();
    let staging = parent.join(format!(".{name}.fasb52-{}.tmp", std::process::id()));
    fs::create_dir(&staging)?;
    let write_result = (|| -> Result<(), Box<dyn Error>> {
        for (file_name, data) in files {
            fs::write(staging.join(file_name), data)?;
        }
        Ok(())
    })();
    if let Err(error) = write_result {
        let _ = fs::remove_dir_all(&staging);
        return Err(error);
    }
    if let Err(error) = fs::rename(&staging, output_dir) {
        let _ = fs::remove_dir_all(&staging);
        return Err(error.into());
    }
    Ok(())
}

fn configured_accounts(
    parameters: &Parameters,
    settings: &HashMap<String, plan_de_cuentas::AccountSettings>,
) -> Result<HashMap<String, FasbAccount>, Box<dyn Error>> {
    for key in ["SUB", "XGA", "XGP", "XMON"] {
        if !parameters.contains_key(key) {
            return Err(format!("table 58 is missing required key {key}").into());
        }
    }
    if parameters["SUB"].value != "56" || parameters["XMON"].value != "UZ" {
        return Err("table 58 requires subjournal 56 and currency UZ".into());
    }
    if !parameters.keys().any(|key| key.starts_with("CTA")) {
        return Err("table 58 must configure at least one CTA account".into());
    }
    let mut configured = HashMap::new();
    let mut seen = HashSet::new();
    for (key, parameter) in parameters {
        if key == "SUB" || key == "XMON" {
            continue;
        }
        let account = settings
            .get(&parameter.value)
            .ok_or_else(|| format!("table 58 references unknown account {}", parameter.value))?;
        if account.kind == "X" {
            return Err(format!("table 58 account {} is a title account", parameter.value).into());
        }
        if !key.starts_with("CTA") {
            if !matches!(key.as_str(), "XGA" | "XGP") {
                return Err(format!("invalid table 58 key {key}").into());
            }
            continue;
        }
        if !matches!(account.balance_level.as_str(), "1" | "2" | "3") {
            return Err(format!(
                "table 58 account {} requires balance level 1, 2, or 3",
                parameter.value
            )
            .into());
        }
        if matches!(account.balance_level.as_str(), "2" | "3") && account.annex_type.is_empty() {
            return Err(format!(
                "table 58 account {} with balance level {} requires an annex type",
                parameter.value, account.balance_level
            )
            .into());
        }
        if account.balance_level == "3" && account.requires_document_reference != "S" {
            return Err(format!(
                "table 58 account {} with balance level 3 requires document reference S",
                parameter.value
            )
            .into());
        }
        let bank_reference = account.reference_currency.is_empty()
            && account.balance_level == "2"
            && account.annex_type == "0"
            && parameter.value.starts_with("104");
        if !matches!(account.reference_currency.as_str(), "MN" | "US") && !bank_reference {
            return Err(format!(
                "table 58 account {} requires reference currency MN or US",
                parameter.value
            )
            .into());
        }
        if !seen.insert(parameter.value.clone()) {
            return Err(format!(
                "table 58 contains account {} more than once",
                parameter.value
            )
            .into());
        }
        configured.insert(
            parameter.value.clone(),
            FasbAccount {
                balance_level: account.balance_level.clone(),
                annex_type: account.annex_type.clone(),
                reference_currency: account.reference_currency.clone(),
                rate_type: parameter.rate_type.clone(),
            },
        );
    }
    for key in ["XGA", "XGP"] {
        let account = &parameters[key].value;
        if !settings.contains_key(account) {
            return Err(format!("table 58 references unknown account {account}").into());
        }
    }
    Ok(configured)
}

fn calculate_balances(
    journal: &Path,
    configured: &HashMap<String, FasbAccount>,
    annex_currencies: &HashMap<(String, String), String>,
    annexes_provided: bool,
    cutoff: &str,
) -> Result<BTreeMap<CandidateKey, [i128; 2]>, Box<dyn Error>> {
    let data = fs::read(journal)?;
    let mut reader = csv::Reader::from_reader(data.as_slice());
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
    if configured
        .values()
        .any(|settings| matches!(settings.balance_level.as_str(), "2" | "3"))
        && annex.is_none()
    {
        return Err("journal requires an annex column for level 2 and 3 FASB52 accounts".into());
    }
    if configured
        .values()
        .any(|settings| settings.balance_level == "3")
        && [document_type, document_number, document_date]
            .iter()
            .any(Option::is_none)
    {
        return Err("journal requires document columns for level 3 FASB52 accounts".into());
    }
    let mut balances = BTreeMap::<CandidateKey, [i128; 2]>::new();
    for (index, record) in reader.records().enumerate() {
        let row = record?;
        if row.len() != headers.len() {
            return Err(format!("journal row {} has the wrong number of fields", index + 2).into());
        }
        if let Some(column) = deleted_column
            && deleted(&row[column])?
        {
            continue;
        }
        if !comprobantes::valid_date(&row[date]) {
            return Err(format!("journal row {} has an invalid date", index + 2).into());
        }
        if &row[date][..10] > cutoff {
            continue;
        }
        let account_code = &row[account];
        let Some(settings) = configured.get(account_code) else {
            continue;
        };
        let row_annex = value(&row, annex);
        let reference_currency = if !settings.reference_currency.is_empty() {
            settings.reference_currency.clone()
        } else {
            if !annexes_provided {
                return Err(format!(
                    "table 58 bank account {account_code} requires annexes to resolve reference currency"
                )
                .into());
            }
            annex_currencies
                .get(&(settings.annex_type.clone(), row_annex.clone()))
                .cloned()
                .ok_or_else(|| {
                    format!("missing currency for annex {row_annex} on account {account_code}")
                })?
        };
        if !matches!(reference_currency.as_str(), "MN" | "US") {
            return Err(format!("invalid reference currency on account {account_code}").into());
        }
        let currency_index = match &row[currency] {
            "MN" => 0,
            "US" => 1,
            value => return Err(format!("unsupported currency {value}").into()),
        };
        let signed = match &row[side] {
            "D" | "+" => cents(&row[amount])?,
            "H" | "-" => cents(&row[amount])?
                .checked_neg()
                .ok_or("FASB52 balance overflow")?,
            _ => return Err("invalid debit/credit side".into()),
        };
        let key = candidate_key(
            account_code,
            settings,
            &reference_currency,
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
            .ok_or("FASB52 balance overflow")?;
    }
    Ok(balances)
}

fn candidate_key(
    account: &str,
    settings: &FasbAccount,
    reference_currency: &str,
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
        reference_currency: reference_currency.to_owned(),
        rate_type: settings.rate_type.clone(),
    }
}

fn write_candidates(
    balances: &BTreeMap<CandidateKey, [i128; 2]>,
    account_names: &HashMap<String, String>,
    rate: &Rate,
    gain_account: &str,
    loss_account: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(CANDIDATE_HEADERS)?;
    for (key, amounts) in balances {
        let reference_index = if key.reference_currency == "MN" { 0 } else { 1 };
        let other_index = 1 - reference_index;
        let reference_balance = amounts[reference_index];
        if reference_balance == 0 {
            continue;
        }
        let (rate_units, rate_text) = if key.rate_type == "M" {
            (rate.buy, rate.buy_text.as_str())
        } else {
            (rate.sell, rate.sell_text.as_str())
        };
        let target_balance = if reference_index == 0 {
            divide_rounded(reference_balance, tipo_cambio::RATE_SCALE, rate_units)?
        } else {
            divide_rounded(reference_balance, rate_units, tipo_cambio::RATE_SCALE)?
        };
        let adjustment = target_balance
            .checked_sub(amounts[other_index])
            .ok_or("FASB52 adjustment overflow")?;
        if adjustment == 0 {
            continue;
        }
        let other_currency = if reference_index == 0 { "US" } else { "MN" };
        writer.write_record([
            "56",
            key.account.as_str(),
            account_names[&key.account].as_str(),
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
            key.reference_currency.as_str(),
            &money(reference_balance),
            other_currency,
            &money(amounts[other_index]),
            key.rate_type.as_str(),
            rate_text,
            &money(target_balance),
            &money(adjustment),
            gain_account,
            loss_account,
        ])?;
    }
    writer.flush()?;
    Ok(())
}

fn divide_rounded(
    numerator: i128,
    multiplier: i128,
    denominator: i128,
) -> Result<i128, Box<dyn Error>> {
    if denominator <= 0 {
        return Err("closing rate must be positive".into());
    }
    let scaled = numerator
        .checked_mul(multiplier)
        .ok_or("FASB52 conversion overflow")?;
    let quotient = scaled / denominator;
    let remainder = scaled % denominator;
    if remainder
        .checked_abs()
        .and_then(|value| value.checked_mul(2))
        .ok_or("FASB52 rounding overflow")?
        >= denominator
    {
        quotient
            .checked_add(scaled.signum())
            .ok_or_else(|| "FASB52 rounding overflow".into())
    } else {
        Ok(quotient)
    }
}

fn closing_rate(path: &Path, cutoff: &str) -> Result<Rate, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    if headers.len() != 4 {
        return Err("exchange rate CSV must have exactly four columns".into());
    }
    let date = column(&headers, "date")?;
    let currency = column(&headers, "currency")?;
    let buy = column(&headers, "buy")?;
    let sell = column(&headers, "sell")?;
    let mut found = None;
    let mut seen = HashSet::new();
    for row in reader.records() {
        let row = row?;
        let row_date = row.get(date).unwrap_or_default();
        let row_currency = row.get(currency).unwrap_or_default();
        if row_currency.len() != 2 || !row_currency.bytes().all(|byte| byte.is_ascii_uppercase()) {
            return Err("exchange rate currency must be two uppercase letters".into());
        }
        let key = (row_date.to_owned(), row_currency.to_owned());
        if !seen.insert(key.clone()) {
            return Err("duplicate exchange rate date and currency".into());
        }
        if !comprobantes::valid_date(row_date) {
            return Err("invalid exchange rate date".into());
        }
        if row_currency == "UZ" && month_end(&row_date[..7])? != row_date {
            return Err("UZ exchange rate date must be the last day of the month".into());
        }
        let buy_units = tipo_cambio::rate_units(&row[buy])?;
        let sell_units = tipo_cambio::rate_units(&row[sell])?;
        if row_date == cutoff && row_currency == "UZ" {
            found = Some(Rate {
                buy: buy_units,
                sell: sell_units,
                buy_text: row[buy].to_owned(),
                sell_text: row[sell].to_owned(),
            });
        }
    }
    found.ok_or_else(|| format!("missing UZ exchange rate for {cutoff}").into())
}

fn month_end(month: &str) -> Result<String, Box<dyn Error>> {
    if month.len() != 7 || !comprobantes::valid_date(&format!("{month}-01")) {
        return Err("month must be YYYY-MM".into());
    }
    let year = month[..4].parse::<u32>()?;
    let number = month[5..7].parse::<u32>()?;
    let day = match number {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400)) => {
            29
        }
        2 => 28,
        _ => return Err("month must be YYYY-MM".into()),
    };
    Ok(format!("{month}-{day:02}"))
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

fn load_annex_currencies(path: &Path) -> Result<HashMap<(String, String), String>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let annex_type = column(&headers, "type")?;
    let code = column(&headers, "code")?;
    let currency = column(&headers, "currency")?;
    let status = column(&headers, "status")?;
    let mut currencies = HashMap::new();
    for row in reader.records() {
        let row = row?;
        if !matches!(&row[status], "V" | "A") {
            return Err("annex status must be V or A".into());
        }
        let key = (row[annex_type].to_owned(), row[code].to_owned());
        if currencies
            .insert(key.clone(), row[currency].to_owned())
            .is_some()
        {
            return Err(format!("duplicate annex {}/{}", key.0, key.1).into());
        }
    }
    Ok(currencies)
}

fn value(row: &csv::StringRecord, column: Option<usize>) -> String {
    column
        .and_then(|index| row.get(index))
        .unwrap_or_default()
        .to_owned()
}
