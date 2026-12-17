use crate::contabilidad::plan_de_cuentas;
use plan_de_cuentas::AccountSettings;
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    error::Error,
    fs,
    io::Write,
    path::Path,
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
pub(crate) struct ClosingRule {
    pub(crate) sequence: String,
    pub(crate) rule: String,
    pub(crate) description: String,
    pub(crate) voucher: String,
    pub(crate) operation: String,
    pub(crate) account: String,
    pub(crate) target_account: String,
}

impl ClosingRule {
    pub(crate) fn is_header_only(&self) -> bool {
        self.rule == "00"
    }
}

pub(crate) fn number(value: &str, width: usize, label: &str) -> Result<String, Box<dyn Error>> {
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
    if rule.rule == "00" {
        if !rule.operation.is_empty() || !rule.account.is_empty() || !rule.target_account.is_empty()
        {
            return Err("header-only sequence rows cannot contain posting details".into());
        }
        return Ok(());
    }
    if rule.rule.len() != 2
        || !rule.rule.bytes().all(|byte| byte.is_ascii_digit())
        || rule.rule == "00"
    {
        return Err("rule must be a two-digit number from 01 to 99".into());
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
            rule: if row.get(1) == Some("00") {
                "00".to_owned()
            } else {
                number(&row[1], 2, "rule")?
            },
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
    let mut operations = HashMap::new();
    let mut vouchers = HashMap::new();
    let mut header_only_sequences = HashSet::new();
    let mut detail_sequences = HashSet::new();
    for rule in rules {
        if !rule_ids.insert((rule.sequence.clone(), rule.rule.clone())) {
            return Err(format!("duplicate closing rule {}/{}", rule.sequence, rule.rule).into());
        }
        let values = (rule.description.clone(), rule.voucher.clone());
        if metadata
            .insert(rule.sequence.clone(), values.clone())
            .is_some_and(|previous| previous != values)
        {
            return Err(format!(
                "inconsistent description or voucher for sequence {}",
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
        if rule.is_header_only() {
            header_only_sequences.insert(rule.sequence.clone());
            continue;
        }
        detail_sequences.insert(rule.sequence.clone());
        if operations
            .insert(rule.sequence.clone(), rule.operation.clone())
            .is_some_and(|operation| operation != rule.operation)
        {
            return Err(format!(
                "inconsistent description, voucher, or operation for sequence {}",
                rule.sequence
            )
            .into());
        }
    }
    if let Some(sequence) = header_only_sequences.intersection(&detail_sequences).next() {
        return Err(
            format!("header-only sequence {sequence} cannot also contain posting rules").into(),
        );
    }
    Ok(())
}

fn sort_rules(rules: &mut [ClosingRule]) {
    rules.sort_by(|left, right| (&left.sequence, &left.rule).cmp(&(&right.sequence, &right.rule)));
}

pub(crate) fn read(path: &Path) -> Result<Vec<ClosingRule>, Box<dyn Error>> {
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
        .find(|rule| rule.sequence == "017" && !rule.is_header_only())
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

pub(crate) fn load_accounts(
    path: &Path,
) -> Result<HashMap<String, AccountSettings>, Box<dyn Error>> {
    plan_de_cuentas::load_account_settings(&fs::read(path)?)
}

pub(crate) fn validate_accounts(
    rules: &[ClosingRule],
    accounts: &HashMap<String, AccountSettings>,
) -> Result<(), Box<dyn Error>> {
    for rule in rules {
        if rule.is_header_only() || rule.operation == "X" {
            continue;
        }
        let prefix = rule.account.strip_suffix('X');
        let found_source = accounts.iter().any(|(code, account)| {
            account.kind != crate::contabilidad::plan_de_cuentas::TipoCuenta::X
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
            if target.kind == crate::contabilidad::plan_de_cuentas::TipoCuenta::X {
                return Err(
                    format!("target account {} is a title account", rule.target_account).into(),
                );
            }
        }
    }
    Ok(())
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
    let mut detail_sequences = HashSet::new();
    for (index, row) in details.iter().enumerate() {
        if !active_record(row, detail_deleted)
            .map_err(|error| format!("detail row {}: {error}", index + 2))?
        {
            continue;
        }
        let sequence = number(&row[detail_sequence], 3, "sequence")?;
        if row.get(rule_id) == Some("00") {
            return Err(format!(
                "detail row {}: reserved rule 00 cannot contain a legacy posting detail",
                index + 2
            )
            .into());
        }
        detail_sequences.insert(sequence.clone());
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
    for (sequence, (description, voucher)) in &metadata {
        if !detail_sequences.contains(sequence) {
            rules.push(normalize_rule(
                sequence,
                "00",
                description,
                voucher,
                "",
                "",
                "",
            )?);
        }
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
    if rule == "00" {
        if ![operation, account, target_account]
            .iter()
            .all(|value| value.is_empty() || *value == "-")
        {
            return Err("rule 00 represents a sequence with no posting details".into());
        }
        let rule = ClosingRule {
            sequence: number(sequence, 3, "sequence")?,
            rule: "00".to_owned(),
            description: description.to_owned(),
            voucher: number(voucher, 3, "voucher")?,
            operation: String::new(),
            account: String::new(),
            target_account: String::new(),
        };
        validate_rule(&rule)?;
        return Ok(rule);
    }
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

pub(crate) fn write(rules: &[ClosingRule], out: impl Write) -> Result<(), Box<dyn Error>> {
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
