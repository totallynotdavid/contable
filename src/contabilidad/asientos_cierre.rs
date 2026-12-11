use crate::{
    contabilidad::{balance_comprobacion, comprobantes, consolidacion, periodos, plan_de_cuentas},
    vouchers::{self, column},
};
use plan_de_cuentas::AccountSettings;
use std::{
    collections::{BTreeMap, BTreeSet, HashMap, HashSet},
    error::Error,
    fs,
    io::Write,
    path::{Path, PathBuf},
};

const HEADERS: [&str; 7] = [
    "sequence",
    "rule",
    "description",
    "voucher",
    "operation",
    "account",
    "target_account",
];

#[derive(Clone)]
struct ClosingRule {
    sequence: String,
    rule: String,
    description: String,
    voucher: String,
    operation: String,
    account: String,
    target_account: String,
}

pub struct OpeningEntryRequest {
    pub journal: PathBuf,
    pub date: String,
    pub subjournal: String,
    pub voucher: String,
}

fn number(value: &str, width: usize, label: &str) -> Result<String, Box<dyn Error>> {
    if value.is_empty() || value.len() > width || !value.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(format!("{label} must contain up to {width} digits").into());
    }
    let parsed = value.parse::<u16>()?;
    if parsed == 0 {
        return Err(format!("{label} must be greater than zero").into());
    }
    Ok(format!("{parsed:0width$}"))
}

fn valid_account_pattern(value: &str) -> bool {
    let prefix = value.strip_suffix('X').unwrap_or(value);
    !prefix.is_empty()
        && prefix.len() <= 8
        && prefix.bytes().all(|byte| byte.is_ascii_digit())
        && (!value.ends_with('X') || prefix.len() < 8)
}

fn validate_rule(rule: &ClosingRule) -> Result<(), Box<dyn Error>> {
    if rule.sequence.len() != 3
        || !rule.sequence.bytes().all(|byte| byte.is_ascii_digit())
        || rule.sequence == "000"
    {
        return Err("sequence must be a three-digit number from 001 to 999".into());
    }
    if rule.rule.len() != 2
        || !rule.rule.bytes().all(|byte| byte.is_ascii_digit())
        || rule.rule == "00"
    {
        return Err("rule must be a two-digit number from 01 to 99".into());
    }
    if rule.description.is_empty()
        || rule.description.chars().count() > 50
        || rule.description.contains(['\n', '\r'])
    {
        return Err("description must contain 1 to 50 characters on one line".into());
    }
    if rule.voucher.len() != 3
        || !rule.voucher.bytes().all(|byte| byte.is_ascii_digit())
        || rule.voucher == "000"
    {
        return Err("voucher must be a three-digit number from 001 to 999".into());
    }
    if !matches!(rule.operation.as_str(), "T" | "S" | "X") {
        return Err("operation must be T, S, or X".into());
    }
    if !valid_account_pattern(&rule.account) {
        return Err("account must be digits or a digit prefix ending in X".into());
    }
    match rule.operation.as_str() {
        "T" if !valid_target(&rule.target_account) => {
            return Err("T operation requires a target account with 1 to 8 digits".into());
        }
        "S" | "X" if !rule.target_account.is_empty() => {
            return Err("S and X operations cannot have a target account".into());
        }
        _ => (),
    }
    Ok(())
}

fn valid_target(value: &str) -> bool {
    !value.is_empty() && value.len() <= 8 && value.bytes().all(|byte| byte.is_ascii_digit())
}

fn parse(data: &[u8]) -> Result<Vec<ClosingRule>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    if headers.iter().ne(HEADERS) {
        return Err(format!("closing table columns must be {}", HEADERS.join(",")).into());
    }
    let mut rules = Vec::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let rule = ClosingRule {
            sequence: number(&row[0], 3, "sequence")?,
            rule: number(&row[1], 2, "rule")?,
            description: row[2].to_owned(),
            voucher: number(&row[3], 3, "voucher")?,
            operation: row[4].to_owned(),
            account: row[5].to_owned(),
            target_account: row[6].to_owned(),
        };
        validate_rule(&rule).map_err(|error| format!("row {}: {error}", index + 2))?;
        rules.push(rule);
    }
    validate_unique(&rules)?;
    sort_rules(&mut rules);
    Ok(rules)
}

fn validate_unique(rules: &[ClosingRule]) -> Result<(), Box<dyn Error>> {
    let mut rule_ids = HashSet::new();
    let mut metadata = HashMap::new();
    let mut vouchers = HashMap::new();
    for rule in rules {
        if !rule_ids.insert((rule.sequence.clone(), rule.rule.clone())) {
            return Err(format!("duplicate closing rule {}/{}", rule.sequence, rule.rule).into());
        }
        let values = (
            rule.description.clone(),
            rule.voucher.clone(),
            rule.operation.clone(),
        );
        if metadata
            .insert(rule.sequence.clone(), values.clone())
            .is_some_and(|previous| previous != values)
        {
            return Err(format!(
                "inconsistent description, voucher, or operation for sequence {}",
                rule.sequence
            )
            .into());
        }
        if vouchers
            .insert(rule.voucher.clone(), rule.sequence.clone())
            .is_some_and(|sequence| sequence != rule.sequence)
        {
            return Err(
                format!("voucher {} is used by more than one sequence", rule.voucher).into(),
            );
        }
    }
    Ok(())
}

fn sort_rules(rules: &mut [ClosingRule]) {
    rules.sort_by(|left, right| (&left.sequence, &left.rule).cmp(&(&right.sequence, &right.rule)));
}

fn read(path: &Path) -> Result<Vec<ClosingRule>, Box<dyn Error>> {
    parse(&fs::read(path)?)
}

pub(crate) fn validate_template(data: &[u8], accounts: &[u8]) -> Result<(), Box<dyn Error>> {
    let rules = parse(data)?;
    let accounts = plan_de_cuentas::load_account_settings(accounts)?;
    validate_accounts(&rules, &accounts)
}

pub(crate) fn apertura_vouchers(
    path: &Path,
) -> Result<(Vec<(String, String)>, String), Box<dyn Error>> {
    let rules = read(path)?;
    let opening_closing_voucher = rules
        .iter()
        .find(|rule| rule.sequence == "017")
        .filter(|rule| rule.operation != "X")
        .ok_or("closing table must configure a non-omitted sequence 017")?
        .voucher
        .clone();
    let previous = rules
        .iter()
        .filter(|rule| rule.sequence.as_str() < "017" && rule.operation != "X")
        .map(|rule| (rule.sequence.clone(), rule.voucher.clone()))
        .collect::<BTreeMap<_, _>>()
        .into_iter()
        .collect();
    Ok((previous, opening_closing_voucher))
}

fn load_accounts(path: &Path) -> Result<HashMap<String, AccountSettings>, Box<dyn Error>> {
    plan_de_cuentas::load_account_settings(&fs::read(path)?)
}

fn validate_accounts(
    rules: &[ClosingRule],
    accounts: &HashMap<String, AccountSettings>,
) -> Result<(), Box<dyn Error>> {
    for rule in rules {
        if rule.operation == "X" {
            continue;
        }
        let prefix = rule.account.strip_suffix('X');
        let found_source = accounts.iter().any(|(code, account)| {
            account.kind != "X"
                && match prefix {
                    Some(prefix) => code.starts_with(prefix),
                    None => code == &rule.account,
                }
        });
        if !found_source {
            return Err(format!(
                "closing account pattern {} has no posting accounts",
                rule.account
            )
            .into());
        }
        if rule.operation == "T" {
            let target = accounts
                .get(&rule.target_account)
                .ok_or_else(|| format!("unknown target account {}", rule.target_account))?;
            if target.kind == "X" {
                return Err(
                    format!("target account {} is a title account", rule.target_account).into(),
                );
            }
        }
    }
    Ok(())
}

pub fn generar(
    periods: &Path,
    states: &Path,
    journal: &Path,
    accounts_path: &Path,
    rates: &Path,
    rules_path: &Path,
    month: &str,
    sequence: &str,
    cost_centers: Option<&Path>,
    annexes: Option<&Path>,
    document_types: Option<&Path>,
    opening_entries: &[OpeningEntryRequest],
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    if month.len() != 7 || !comprobantes::valid_date(&format!("{month}-01")) || &month[5..7] != "12"
    {
        return Err("closing month must be December in YYYY-12 format".into());
    }
    let year = &month[..4];
    let sequence = number(sequence, 3, "sequence")?;
    if matches!(sequence.as_str(), "013" | "014") {
        return Err(format!("closing sequence {sequence} must be entered manually").into());
    }
    let configured_rules = read(rules_path)?;
    let rules: Vec<_> = configured_rules
        .iter()
        .filter(|rule| rule.sequence == sequence)
        .cloned()
        .collect();
    let first = rules.first().ok_or("closing sequence has no rules")?;
    if sequence != "017" && !opening_entries.is_empty() {
        return Err("--opening-entry is only valid for closing sequence 017".into());
    }
    // Manual §4.7.1 defines X as Omitir, so it needs no chart-account match.
    if first.operation == "X" {
        if !opening_entries.is_empty() {
            return Err("--opening-entry cannot be used for an omitted closing sequence".into());
        }
        return Ok(());
    }
    if sequence == "017" && opening_entries.is_empty() {
        return Err(
            "closing sequence 017 requires at least one registered next-year opening entry".into(),
        );
    }
    let accounts = load_accounts(accounts_path)?;
    validate_accounts(&rules, &accounts)?;

    if sequence == "017" {
        periodos::validar_reapertura(periods, month)?;
        for month_number in 1..=11 {
            let prior_month = format!("{year}-{month_number:02}");
            periodos::validar_consolidado(periods, &prior_month)?;
        }
        let november = format!("{year}-11");
        consolidacion::verificar_meses_hasta(
            periods,
            states,
            journal,
            accounts_path,
            rates,
            &november,
            cost_centers,
            annexes,
            document_types,
        )?;
        consolidacion::verificar_con_referencias(
            states,
            journal,
            accounts_path,
            rates,
            month,
            cost_centers,
            annexes,
            document_types,
            std::io::sink(),
        )?;
        verificar_saldos_diario(journal, accounts_path, month)?;
        validar_asientos_apertura(year, opening_entries)?;
    } else {
        for month_number in 1..=12 {
            let month = format!("{year}-{month_number:02}");
            periodos::validar_consolidado(periods, &month)?;
        }
        consolidacion::verificar_meses_hasta(
            periods,
            states,
            journal,
            accounts_path,
            rates,
            month,
            cost_centers,
            annexes,
            document_types,
        )?;
    }

    let journal_data = fs::read(journal)?;
    let mut reader = csv::Reader::from_reader(journal_data.as_slice());
    let headers = reader.headers()?.clone();
    let date = column(&headers, "date")?;
    let subjournal = column(&headers, "subjournal")?;
    let voucher = column(&headers, "voucher")?;
    let currency = column(&headers, "currency")?;
    let account = column(&headers, "account")?;
    let side = column(&headers, "side")?;
    let amount = column(&headers, "amount")?;
    let deleted_column = headers.iter().position(|name| name == "_deleted");
    let details: Vec<_> = headers
        .iter()
        .enumerate()
        .filter_map(|(index, name)| {
            (!matches!(
                name,
                "_deleted"
                    | "date"
                    | "subjournal"
                    | "voucher"
                    | "currency"
                    | "account"
                    | "side"
                    | "amount"
            ))
            .then_some(index)
        })
        .collect();

    let mut source_rules = HashMap::<String, &ClosingRule>::new();
    for rule in &rules {
        for (account_code, settings) in &accounts {
            if settings.kind == "X" || !matches_pattern(&rule.account, account_code) {
                continue;
            }
            if source_rules.insert(account_code.clone(), rule).is_some() {
                return Err(format!(
                    "closing sequence {sequence} matches account {account_code} more than once"
                )
                .into());
            }
        }
    }
    for rule in &rules {
        if rule.operation == "T" && source_rules.contains_key(&rule.target_account) {
            return Err(format!(
                "closing target {} is also a source in sequence {sequence}",
                rule.target_account
            )
            .into());
        }
    }

    let required_prior_vouchers: BTreeMap<_, _> = configured_rules
        .iter()
        .filter(|rule| rule.sequence < sequence && rule.operation != "X")
        .map(|rule| (rule.sequence.clone(), rule.voucher.clone()))
        .collect();
    let mut output_vouchers = csv::Writer::from_writer(Vec::new());
    let mut existing_closing_vouchers = HashSet::new();
    let mut balances = BTreeMap::<Vec<String>, [i128; 2]>::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        if let Some(deleted_column) = deleted_column {
            if vouchers::deleted(&row[deleted_column])
                .map_err(|error| format!("journal row {}: {error}", index + 2))?
            {
                continue;
            }
        }
        let row_date = row.get(date).unwrap_or_default();
        if row_date.get(..4) != Some(year) {
            continue;
        }
        if row_date.get(..7) == Some(month) && row.get(subjournal) == Some("99") {
            existing_closing_vouchers.insert(row[voucher].to_owned());
        }
        if !source_rules.contains_key(&row[account]) {
            continue;
        }
        let currency_index = match &row[currency] {
            "MN" => 0,
            "US" => 1,
            value => return Err(format!("unsupported closing currency {value}").into()),
        };
        let value = vouchers::cents(&row[amount])?;
        let signed = match &row[side] {
            "D" => value,
            "H" => value.checked_neg().ok_or("closing balance overflow")?,
            _ => return Err("invalid closing debit/credit side".into()),
        };
        let mut key = vec![row[account].to_owned()];
        key.extend(details.iter().map(|index| row[*index].to_owned()));
        let balance = &mut balances.entry(key).or_default()[currency_index];
        *balance = balance
            .checked_add(signed)
            .ok_or("closing balance overflow")?;
    }
    if let Some((previous_sequence, previous_voucher)) = required_prior_vouchers
        .iter()
        .find(|(_, voucher)| !existing_closing_vouchers.contains(*voucher))
    {
        return Err(format!(
            "closing sequence {sequence} must follow sequence {previous_sequence}: December voucher 99/{previous_voucher} is missing"
        )
        .into());
    }
    if existing_closing_vouchers.contains(&first.voucher) {
        return Err(format!(
            "closing voucher 99/{} already exists in {month}",
            first.voucher
        )
        .into());
    }
    if let Some(later_rule) = configured_rules.iter().find(|rule| {
        rule.sequence > sequence
            && rule.operation != "X"
            && existing_closing_vouchers.contains(&rule.voucher)
    }) {
        return Err(format!(
            "closing sequence {sequence} cannot be generated after sequence {}: December voucher 99/{} already exists",
            later_rule.sequence, later_rule.voucher
        )
        .into());
    }

    let mut postings = BTreeMap::<(String, String, Vec<String>), [i128; 2]>::new();
    for (key, currency_balances) in balances {
        let account_code = &key[0];
        let rule = source_rules
            .get(account_code)
            .ok_or("closing account mapping is missing")?;
        let detail_values = key[1..].to_vec();
        for currency_index in 0..2 {
            let balance = currency_balances[currency_index];
            if balance == 0 {
                continue;
            }
            add_posting(
                &mut postings,
                account_code,
                &detail_values,
                currency_index,
                balance.checked_neg().ok_or("closing posting overflow")?,
            )?;
            if rule.operation == "T" {
                add_posting(
                    &mut postings,
                    &rule.target_account,
                    &detail_values,
                    currency_index,
                    balance,
                )?;
            }
        }
    }
    if postings.is_empty() {
        return Err(format!("no balances match closing sequence {sequence}").into());
    }

    let mut totals = [0i128; 2];
    for ((_, posting_side, _), amounts) in &postings {
        for currency_index in 0..2 {
            let signed = match posting_side.as_str() {
                "D" => amounts[currency_index],
                "H" => amounts[currency_index]
                    .checked_neg()
                    .ok_or("closing total overflow")?,
                _ => return Err("invalid closing posting side".into()),
            };
            totals[currency_index] = totals[currency_index]
                .checked_add(signed)
                .ok_or("closing total overflow")?;
        }
    }
    for (index, currency) in [(0, "MN"), (1, "US")] {
        if totals[index] != 0 {
            return Err(format!(
                "closing sequence {sequence} does not balance in {currency}: {}",
                format_money(totals[index])
            )
            .into());
        }
    }

    let mut output_headers = vec![
        "date".to_owned(),
        "subjournal".to_owned(),
        "voucher".to_owned(),
        "account".to_owned(),
        "side".to_owned(),
        "mn_amount".to_owned(),
        "us_amount".to_owned(),
    ];
    output_headers.extend(details.iter().map(|index| headers[*index].to_owned()));
    output_vouchers.write_record(&output_headers)?;
    for ((account_code, posting_side, detail_values), amounts) in postings {
        let mut row = vec![
            format!("{year}-12-31"),
            "99".to_owned(),
            first.voucher.clone(),
            account_code,
            posting_side,
            optional_money(amounts[0]),
            optional_money(amounts[1]),
        ];
        row.extend(detail_values);
        output_vouchers.write_record(row)?;
    }
    out.write_all(&output_vouchers.into_inner()?)?;
    Ok(())
}

fn validar_asientos_apertura(
    closing_year: &str,
    entries: &[OpeningEntryRequest],
) -> Result<(), Box<dyn Error>> {
    let next_year = closing_year
        .parse::<u32>()?
        .checked_add(1)
        .ok_or("opening year overflow")?;
    let expected_year = format!("{next_year:04}");
    let mut requested_by_journal = BTreeMap::<PathBuf, BTreeSet<(String, String, String)>>::new();
    for entry in entries {
        if !comprobantes::valid_date(&entry.date)
            || entry.date.get(..4) != Some(expected_year.as_str())
        {
            return Err(format!(
                "opening entry date {} must be in the year after {closing_year}",
                entry.date
            )
            .into());
        }
        let expected_subjournal = if &entry.date[5..7] == "01" {
            "00"
        } else {
            "92"
        };
        if entry.subjournal != expected_subjournal {
            return Err(format!(
                "opening entry {} must use subjournal {expected_subjournal} for date {}",
                entry.voucher, entry.date
            )
            .into());
        }
        if entry.voucher.is_empty() {
            return Err("opening entry voucher must not be empty".into());
        }
        let identity = (
            entry.date.clone(),
            entry.subjournal.clone(),
            entry.voucher.clone(),
        );
        if !requested_by_journal
            .entry(entry.journal.clone())
            .or_default()
            .insert(identity)
        {
            return Err(format!(
                "opening entry {}/{}/{} was specified more than once",
                entry.date, entry.subjournal, entry.voucher
            )
            .into());
        }
    }

    for (journal, mut requested) in requested_by_journal {
        let data = fs::read(&journal)?;
        let mut reader = csv::Reader::from_reader(data.as_slice());
        let headers = reader.headers()?.clone();
        let date = column(&headers, "date")?;
        let subjournal = column(&headers, "subjournal")?;
        let voucher = column(&headers, "voucher")?;
        let deleted_column = headers.iter().position(|header| header == "_deleted");
        for (index, row) in reader.records().enumerate() {
            let row = row?;
            if vouchers::journal_row_is_deleted(&row, deleted_column, index + 2)? {
                continue;
            }
            if let Some(identity) = requested
                .iter()
                .find(|(entry_date, entry_subjournal, entry_voucher)| {
                    row.get(date) == Some(entry_date.as_str())
                        && row.get(subjournal) == Some(entry_subjournal.as_str())
                        && row.get(voucher) == Some(entry_voucher.as_str())
                })
                .cloned()
            {
                requested.remove(&identity);
                if requested.is_empty() {
                    break;
                }
            }
        }
        if let Some((date, subjournal, voucher)) = requested.into_iter().next() {
            return Err(format!(
                "registered next-year opening entry {}/{}/{} is missing from {}",
                date,
                subjournal,
                voucher,
                journal.display()
            )
            .into());
        }
    }
    Ok(())
}

pub fn verificar_saldos(
    periods: &Path,
    states: &Path,
    journal: &Path,
    accounts: &Path,
    rates: &Path,
    month: &str,
    cost_centers: Option<&Path>,
    annexes: Option<&Path>,
    document_types: Option<&Path>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    if month.len() != 7 || !comprobantes::valid_date(&format!("{month}-01")) || &month[5..7] != "12"
    {
        return Err("closing month must be December in YYYY-12 format".into());
    }
    periodos::validar_definitivo(periods, month)?;

    let mut balance_report = Vec::new();
    balance_comprobacion::emitir_monedas(
        periods,
        states,
        journal,
        accounts,
        rates,
        month,
        Some("60"),
        Some("99999999"),
        false,
        cost_centers,
        annexes,
        document_types,
        &mut balance_report,
    )?;

    escribir_verificacion_saldos(&balance_report, out)
}

fn verificar_saldos_diario(
    journal: &Path,
    accounts: &Path,
    month: &str,
) -> Result<(), Box<dyn Error>> {
    let mut balance_report = Vec::new();
    balance_comprobacion::emitir_monedas_diario(
        journal,
        accounts,
        month,
        Some("60"),
        Some("99999999"),
        &mut balance_report,
    )?;
    let findings = saldos_no_cero(&balance_report)?;
    if findings.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "December closing leaves {} account(s) with nonzero balances from account 60 onward",
            findings.len()
        )
        .into())
    }
}

fn escribir_verificacion_saldos(
    balance_report: &[u8],
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let findings = saldos_no_cero(balance_report)?;
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record([
        "account",
        "name",
        "type",
        "mn_debit_balance",
        "mn_credit_balance",
        "us_debit_balance",
        "us_credit_balance",
    ])?;
    for finding in &findings {
        writer.write_record(finding)?;
    }
    writer.flush()?;
    if findings.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "December closing leaves {} account(s) with nonzero balances from account 60 onward",
            findings.len()
        )
        .into())
    }
}

fn saldos_no_cero(balance_report: &[u8]) -> Result<Vec<Vec<String>>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(balance_report);
    let headers = reader.headers()?.clone();
    let account = column(&headers, "account")?;
    let name = column(&headers, "name")?;
    let kind = column(&headers, "type")?;
    let balances = [
        column(&headers, "mn_debit_balance")?,
        column(&headers, "mn_credit_balance")?,
        column(&headers, "us_debit_balance")?,
        column(&headers, "us_credit_balance")?,
    ];
    let fields = [
        account,
        name,
        kind,
        balances[0],
        balances[1],
        balances[2],
        balances[3],
    ];
    let mut findings = Vec::new();
    for row in reader.records() {
        let row = row?;
        let mut nonzero = false;
        for index in balances {
            nonzero |= vouchers::cents(&row[index])? != 0;
        }
        if nonzero {
            findings.push(
                fields
                    .iter()
                    .map(|index| row[*index].to_owned())
                    .collect::<Vec<_>>(),
            );
        }
    }

    Ok(findings)
}

fn matches_pattern(pattern: &str, account: &str) -> bool {
    pattern
        .strip_suffix('X')
        .map_or(pattern == account, |prefix| account.starts_with(prefix))
}

fn add_posting(
    postings: &mut BTreeMap<(String, String, Vec<String>), [i128; 2]>,
    account: &str,
    details: &[String],
    currency_index: usize,
    signed: i128,
) -> Result<(), Box<dyn Error>> {
    if signed == 0 {
        return Ok(());
    }
    let side = if signed > 0 { "D" } else { "H" };
    let amount = signed.checked_abs().ok_or("closing posting overflow")?;
    let total = &mut postings
        .entry((account.to_owned(), side.to_owned(), details.to_vec()))
        .or_default()[currency_index];
    *total = total
        .checked_add(amount)
        .ok_or("closing posting overflow")?;
    Ok(())
}

fn format_money(value: i128) -> String {
    let negative = value < 0;
    let amount = value.unsigned_abs();
    format!(
        "{}{whole}.{cents:02}",
        if negative { "-" } else { "" },
        whole = amount / 100,
        cents = amount % 100,
    )
}

fn optional_money(value: i128) -> String {
    if value == 0 {
        String::new()
    } else {
        let amount = value as u128;
        format!("{}.{:02}", amount / 100, amount % 100)
    }
}

fn dbf_records(
    path: &Path,
    encoding: &str,
) -> Result<(csv::StringRecord, Vec<csv::StringRecord>), Box<dyn Error>> {
    let mut data = Vec::new();
    crate::export::export(path, encoding, &mut data)?;
    let mut reader = csv::Reader::from_reader(data.as_slice());
    let headers = reader.headers()?.clone();
    let records = reader.records().collect::<Result<Vec<_>, _>>()?;
    Ok((headers, records))
}

fn active_record(row: &csv::StringRecord, deleted: usize) -> Result<bool, Box<dyn Error>> {
    match &row[deleted] {
        "false" => Ok(true),
        "true" => Ok(false),
        _ => Err("invalid DBF deletion marker".into()),
    }
}

pub fn importar(
    encoding: &str,
    header_path: &Path,
    detail_path: &Path,
    accounts_path: Option<&Path>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let (header_fields, headers) = dbf_records(header_path, encoding)?;
    let header_deleted = crate::vouchers::column(&header_fields, "_deleted")?;
    let sequence = crate::vouchers::column(&header_fields, "CC_ASTO")?;
    let description = crate::vouchers::column(&header_fields, "CC_DESCRI")?;
    let voucher = crate::vouchers::column(&header_fields, "CC_COMPRO")?;
    let mut metadata = HashMap::new();
    for (index, row) in headers.iter().enumerate() {
        if !active_record(row, header_deleted)
            .map_err(|error| format!("header row {}: {error}", index + 2))?
        {
            continue;
        }
        let sequence = number(&row[sequence], 3, "sequence")?;
        let value = (
            row[description].to_owned(),
            number(&row[voucher], 3, "voucher")?,
        );
        if metadata.insert(sequence.clone(), value).is_some() {
            return Err(format!("duplicate closing sequence {sequence}").into());
        }
    }

    let (detail_fields, details) = dbf_records(detail_path, encoding)?;
    let detail_deleted = crate::vouchers::column(&detail_fields, "_deleted")?;
    let detail_sequence = crate::vouchers::column(&detail_fields, "CI_ASTO")?;
    let rule_id = crate::vouchers::column(&detail_fields, "CI_SECU")?;
    let operation = crate::vouchers::column(&detail_fields, "CI_FORMA")?;
    let account = crate::vouchers::column(&detail_fields, "CI_CUENTA")?;
    let target = crate::vouchers::column(&detail_fields, "CI_CTATRA")?;
    let mut rules = Vec::new();
    for (index, row) in details.iter().enumerate() {
        if !active_record(row, detail_deleted)
            .map_err(|error| format!("detail row {}: {error}", index + 2))?
        {
            continue;
        }
        let sequence = number(&row[detail_sequence], 3, "sequence")?;
        let (description, voucher) = metadata.get(&sequence).ok_or_else(|| {
            format!("active closing detail references unknown sequence {sequence}")
        })?;
        let rule = normalize_rule(
            &sequence,
            &row[rule_id],
            description,
            voucher,
            &row[operation],
            &row[account],
            &row[target],
        )
        .map_err(|error| format!("detail row {}: {error}", index + 2))?;
        rules.push(rule);
    }
    validate_unique(&rules)?;
    sort_rules(&mut rules);
    if let Some(accounts_path) = accounts_path {
        validate_accounts(&rules, &load_accounts(accounts_path)?)?;
    }
    write(&rules, out)
}

fn normalize_rule(
    sequence: &str,
    rule: &str,
    description: &str,
    voucher: &str,
    operation: &str,
    account: &str,
    target_account: &str,
) -> Result<ClosingRule, Box<dyn Error>> {
    let rule = ClosingRule {
        sequence: number(sequence, 3, "sequence")?,
        rule: number(rule, 2, "rule")?,
        description: description.to_owned(),
        voucher: number(voucher, 3, "voucher")?,
        operation: operation.to_owned(),
        account: account.to_owned(),
        target_account: if target_account == "-" {
            String::new()
        } else {
            target_account.to_owned()
        },
    };
    validate_rule(&rule)?;
    Ok(rule)
}

fn write(rules: &[ClosingRule], out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(HEADERS)?;
    for rule in rules {
        writer.write_record([
            &rule.sequence,
            &rule.rule,
            &rule.description,
            &rule.voucher,
            &rule.operation,
            &rule.account,
            &rule.target_account,
        ])?;
    }
    writer.flush()?;
    Ok(())
}

pub fn listar(path: &Path, query: &str, out: impl Write) -> Result<(), Box<dyn Error>> {
    let rules = read(path)?;
    let query = query.to_lowercase();
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record([
        "sequence",
        "rule",
        "description",
        "voucher",
        "operation",
        "account",
        "target_account",
        "row",
    ])?;
    for (index, rule) in rules.iter().enumerate() {
        let row = [
            &rule.sequence,
            &rule.rule,
            &rule.description,
            &rule.voucher,
            &rule.operation,
            &rule.account,
            &rule.target_account,
        ];
        if !query.is_empty()
            && !row
                .iter()
                .any(|value| value.to_lowercase().contains(&query))
        {
            continue;
        }
        writer.write_record([
            row[0],
            row[1],
            row[2],
            row[3],
            row[4],
            row[5],
            row[6],
            &format!("{}", index + 1),
        ])?;
    }
    writer.flush()?;
    Ok(())
}

pub fn emitir(path: &Path, sequence: &str, out: impl Write) -> Result<(), Box<dyn Error>> {
    let sequence = number(sequence, 3, "sequence")?;
    let rules: Vec<_> = read(path)?
        .into_iter()
        .filter(|rule| rule.sequence == sequence)
        .collect();
    if rules.is_empty() {
        return Err(format!("closing sequence {sequence} not found").into());
    }
    write(&rules, out)
}

pub fn agregar(
    path: &Path,
    accounts_path: &Path,
    sequence: &str,
    rule_id: &str,
    description: &str,
    voucher: &str,
    operation: &str,
    account: &str,
    target_account: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut rules = read(path)?;
    rules.push(normalize_rule(
        sequence,
        rule_id,
        description,
        voucher,
        operation,
        account,
        target_account,
    )?);
    validate_unique(&rules)?;
    sort_rules(&mut rules);
    validate_accounts(&rules, &load_accounts(accounts_path)?)?;
    write(&rules, out)
}

pub fn modificar(
    path: &Path,
    accounts_path: &Path,
    row: &str,
    sequence: &str,
    rule_id: &str,
    description: &str,
    voucher: &str,
    operation: &str,
    account: &str,
    target_account: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let index = row
        .parse::<usize>()
        .map_err(|_| "row must be a positive integer")?;
    if index == 0 {
        return Err("row must be a positive integer".into());
    }
    let mut rules = read(path)?;
    let old = rules
        .get_mut(index - 1)
        .ok_or("closing rule row not found")?;
    *old = normalize_rule(
        sequence,
        rule_id,
        description,
        voucher,
        operation,
        account,
        target_account,
    )?;
    validate_unique(&rules)?;
    sort_rules(&mut rules);
    validate_accounts(&rules, &load_accounts(accounts_path)?)?;
    write(&rules, out)
}

pub fn eliminar(path: &Path, row: &str, out: impl Write) -> Result<(), Box<dyn Error>> {
    let index = row
        .parse::<usize>()
        .map_err(|_| "row must be a positive integer")?;
    if index == 0 {
        return Err("row must be a positive integer".into());
    }
    let mut rules = read(path)?;
    if index > rules.len() {
        return Err("closing rule row not found".into());
    }
    rules.remove(index - 1);
    write(&rules, out)
}
