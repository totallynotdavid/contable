use crate::{
    contabilidad::comprobantes::valid_date,
    vouchers::{column, deleted},
};
use std::{
    collections::{BTreeMap, HashSet},
    error::Error,
    fs,
    io::Write,
    path::Path,
};
use time::OffsetDateTime;

const HEADERS: [&str; 14] = [
    "account_type",
    "account",
    "month",
    "prior_balance",
    "debit",
    "credit",
    "current_balance",
    "net",
    "adjustment_factor",
    "adjusted_value",
    "calculated_variation",
    "approved_variation",
    "last_user",
    "last_date",
];
#[derive(Clone)]
struct AdjustmentResult {
    account_type: String,
    account: String,
    month: String,
    prior_balance: String,
    debit: String,
    credit: String,
    current_balance: String,
    net: String,
    adjustment_factor: String,
    adjusted_value: String,
    calculated_variation: String,
    approved_variation: String,
    last_user: String,
    last_date: String,
}

impl AdjustmentResult {
    fn key(&self) -> (String, String, String) {
        (
            self.account_type.clone(),
            self.account.clone(),
            self.month.clone(),
        )
    }

    fn fields(&self) -> [&str; 14] {
        [
            &self.account_type,
            &self.account,
            &self.month,
            &self.prior_balance,
            &self.debit,
            &self.credit,
            &self.current_balance,
            &self.net,
            &self.adjustment_factor,
            &self.adjusted_value,
            &self.calculated_variation,
            &self.approved_variation,
            &self.last_user,
            &self.last_date,
        ]
    }
}

type AdjustmentResults = BTreeMap<(String, String, String), AdjustmentResult>;

pub fn crear(out: impl Write) -> Result<(), Box<dyn Error>> {
    write_entries(&AdjustmentResults::new(), out)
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
    let account_type = column(&headers, "ITIPCTA")?;
    let account = column(&headers, "ICUENTA")?;
    let month = column(&headers, "IMES")?;
    let prior_balance = column(&headers, "IMNSALANT")?;
    let debit = column(&headers, "IMNDEBE")?;
    let credit = column(&headers, "IMNHABER")?;
    let current_balance = column(&headers, "IMNSALACT")?;
    let net = column(&headers, "IMNNETO")?;
    let adjustment_factor = column(&headers, "IFACTAJ")?;
    let adjusted_value = column(&headers, "IMNVALACAJ")?;
    let calculated_variation = column(&headers, "IMNAJCONT")?;
    let approved_variation = column(&headers, "IMNAJCONTJ")?;
    let last_user = column(&headers, "IUSER")?;
    let last_date = column(&headers, "IFECREG")?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let mut entries = AdjustmentResults::new();
    for (index, record) in reader.records().enumerate() {
        let record = record?;
        let row_number = index + 2;
        if record.len() != headers.len() {
            return Err(format!(
                "row {row_number}: adjustment row has the wrong number of columns"
            )
            .into());
        }
        if let Some(column) = deleted_column {
            if deleted(&record[column])? {
                continue;
            }
        }
        let entry = AdjustmentResult {
            account_type: record[account_type].trim().to_owned(),
            account: record[account].trim().to_owned(),
            month: record[month].trim().to_owned(),
            prior_balance: numeric_field(&record[prior_balance], 15, 2)
                .map_err(|error| format!("row {row_number}: IMNSALANT: {error}"))?,
            debit: numeric_field(&record[debit], 15, 2)
                .map_err(|error| format!("row {row_number}: IMNDEBE: {error}"))?,
            credit: numeric_field(&record[credit], 15, 2)
                .map_err(|error| format!("row {row_number}: IMNHABER: {error}"))?,
            current_balance: numeric_field(&record[current_balance], 15, 2)
                .map_err(|error| format!("row {row_number}: IMNSALACT: {error}"))?,
            net: numeric_field(&record[net], 15, 2)
                .map_err(|error| format!("row {row_number}: IMNNETO: {error}"))?,
            adjustment_factor: numeric_field(&record[adjustment_factor], 12, 7)
                .map_err(|error| format!("row {row_number}: IFACTAJ: {error}"))?,
            adjusted_value: numeric_field(&record[adjusted_value], 15, 2)
                .map_err(|error| format!("row {row_number}: IMNVALACAJ: {error}"))?,
            calculated_variation: numeric_field(&record[calculated_variation], 15, 2)
                .map_err(|error| format!("row {row_number}: IMNAJCONT: {error}"))?,
            approved_variation: numeric_field(&record[approved_variation], 15, 2)
                .map_err(|error| format!("row {row_number}: IMNAJCONTJ: {error}"))?,
            last_user: record[last_user].trim().to_owned(),
            last_date: legacy_date(&record[last_date])
                .map_err(|error| format!("row {row_number}: {error}"))?,
        };
        validate(&entry).map_err(|error| format!("row {row_number}: {error}"))?;
        if entries.insert(entry.key(), entry).is_some() {
            return Err(format!("row {row_number}: duplicate adjusted-account month").into());
        }
    }
    write_entries(&entries, out)
}

pub fn listar(path: &Path, out: impl Write) -> Result<(), Box<dyn Error>> {
    write_entries(&parse_entries(&fs::read(path)?)?, out)
}

pub fn consultar(
    path: &Path,
    account_type: &str,
    account: &str,
    month: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let entries = parse_entries(&fs::read(path)?)?;
    let key = checked_key(account_type, account, month)?;
    let entry = entries.get(&key).ok_or_else(|| {
        format!("adjusted-account month {account_type}/{account}/{month} not found")
    })?;
    write_entries(&AdjustmentResults::from([(key, entry.clone())]), out)
}

pub fn modificar(
    path: &Path,
    account_type: &str,
    account: &str,
    month: &str,
    approved_variation: &str,
    audit_user: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut entries = parse_entries(&fs::read(path)?)?;
    let key = checked_key(account_type, account, month)?;
    let entry = entries.get_mut(&key).ok_or_else(|| {
        format!("adjusted-account month {account_type}/{account}/{month} not found")
    })?;
    entry.approved_variation = numeric_field(approved_variation, 15, 2)?;
    entry.last_user = checked_audit_user(audit_user)?;
    entry.last_date = OffsetDateTime::now_local()?.date().to_string();
    validate(entry)?;
    write_entries(&entries, out)
}

pub fn eliminar(
    path: &Path,
    account_type: &str,
    account: &str,
    month: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut entries = parse_entries(&fs::read(path)?)?;
    let key = checked_key(account_type, account, month)?;
    if entries.remove(&key).is_none() {
        return Err(
            format!("adjusted-account month {account_type}/{account}/{month} not found").into(),
        );
    }
    write_entries(&entries, out)
}

fn checked_key(
    account_type: &str,
    account: &str,
    month: &str,
) -> Result<(String, String, String), Box<dyn Error>> {
    let key = (
        account_type.trim().to_owned(),
        account.trim().to_owned(),
        month.trim().to_owned(),
    );
    let entry = AdjustmentResult {
        account_type: key.0.clone(),
        account: key.1.clone(),
        month: key.2.clone(),
        prior_balance: "0.00".to_owned(),
        debit: "0.00".to_owned(),
        credit: "0.00".to_owned(),
        current_balance: "0.00".to_owned(),
        net: "0.00".to_owned(),
        adjustment_factor: "0.0000000".to_owned(),
        adjusted_value: "0.00".to_owned(),
        calculated_variation: "0.00".to_owned(),
        approved_variation: "0.00".to_owned(),
        last_user: String::new(),
        last_date: String::new(),
    };
    validate(&entry)?;
    Ok(key)
}

fn parse_entries(data: &[u8]) -> Result<AdjustmentResults, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    if reader.headers()?.iter().ne(HEADERS) {
        return Err(format!("adjusted-account columns must be {}", HEADERS.join(",")).into());
    }
    let mut entries = AdjustmentResults::new();
    for (index, record) in reader.records().enumerate() {
        let record = record?;
        let row_number = index + 2;
        if record.len() != HEADERS.len() {
            return Err(
                format!("row {row_number}: expected fourteen adjusted-account fields").into(),
            );
        }
        let entry = AdjustmentResult {
            account_type: record[0].trim().to_owned(),
            account: record[1].trim().to_owned(),
            month: record[2].trim().to_owned(),
            prior_balance: row_numeric(&record, 3, row_number, "prior_balance", 15, 2)?,
            debit: row_numeric(&record, 4, row_number, "debit", 15, 2)?,
            credit: row_numeric(&record, 5, row_number, "credit", 15, 2)?,
            current_balance: row_numeric(&record, 6, row_number, "current_balance", 15, 2)?,
            net: row_numeric(&record, 7, row_number, "net", 15, 2)?,
            adjustment_factor: row_numeric(&record, 8, row_number, "adjustment_factor", 12, 7)?,
            adjusted_value: row_numeric(&record, 9, row_number, "adjusted_value", 15, 2)?,
            calculated_variation: row_numeric(
                &record,
                10,
                row_number,
                "calculated_variation",
                15,
                2,
            )?,
            approved_variation: row_numeric(&record, 11, row_number, "approved_variation", 15, 2)?,
            last_user: record[12].trim().to_owned(),
            last_date: record[13].trim().to_owned(),
        };
        validate(&entry).map_err(|error| format!("row {row_number}: {error}"))?;
        if entries.insert(entry.key(), entry).is_some() {
            return Err(format!("row {row_number}: duplicate adjusted-account month").into());
        }
    }
    Ok(entries)
}

fn validate(entry: &AdjustmentResult) -> Result<(), Box<dyn Error>> {
    if !matches!(entry.account_type.as_str(), "B" | "N" | "F") {
        return Err("account_type must be B, N, or F".into());
    }
    if entry.account.is_empty()
        || entry.account.len() > 8
        || !entry.account.bytes().all(|byte| byte.is_ascii_digit())
    {
        return Err("account must contain one to eight digits".into());
    }
    if !valid_month(&entry.month) {
        return Err("month must use YYYYMM".into());
    }
    for (field, value, width, scale) in [
        ("prior_balance", &entry.prior_balance, 15, 2),
        ("debit", &entry.debit, 15, 2),
        ("credit", &entry.credit, 15, 2),
        ("current_balance", &entry.current_balance, 15, 2),
        ("net", &entry.net, 15, 2),
        ("adjusted_value", &entry.adjusted_value, 15, 2),
        ("calculated_variation", &entry.calculated_variation, 15, 2),
        ("approved_variation", &entry.approved_variation, 15, 2),
        ("adjustment_factor", &entry.adjustment_factor, 12, 7),
    ] {
        numeric_field(value, width, scale).map_err(|error| format!("{field}: {error}"))?;
    }
    checked_user(&entry.last_user)?;
    if !entry.last_date.is_empty() && !valid_date(&entry.last_date) {
        return Err("last_date must be YYYY-MM-DD".into());
    }
    Ok(())
}

fn valid_month(value: &str) -> bool {
    value.len() == 6
        && value.bytes().all(|byte| byte.is_ascii_digit())
        && value[4..6]
            .parse::<u8>()
            .is_ok_and(|month| (1..=12).contains(&month))
}

fn numeric_field(value: &str, field_width: usize, scale: usize) -> Result<String, Box<dyn Error>> {
    let value = value.trim();
    if value.is_empty() {
        return Ok(format!("0.{:0<width$}", "", width = scale));
    }
    let (negative, unsigned) = match value.strip_prefix('-') {
        Some(value) => (true, value),
        None => (false, value),
    };
    let (whole, fraction) = unsigned.split_once('.').unwrap_or((unsigned, ""));
    if whole.is_empty()
        || !whole.bytes().all(|byte| byte.is_ascii_digit())
        || fraction.len() > scale
        || !fraction.bytes().all(|byte| byte.is_ascii_digit())
    {
        return Err("invalid or out-of-range numeric field".into());
    }
    let padded_fraction = format!("{fraction:0<scale$}");
    let is_zero =
        whole.bytes().all(|byte| byte == b'0') && padded_fraction.bytes().all(|byte| byte == b'0');
    let normalized_whole = whole.trim_start_matches('0');
    let normalized_whole = if normalized_whole.is_empty() {
        "0"
    } else {
        normalized_whole
    };
    let normalized = format!(
        "{}{}.{}",
        if negative && !is_zero { "-" } else { "" },
        normalized_whole,
        padded_fraction
    );
    if normalized.len() > field_width {
        return Err("numeric field exceeds its legacy width".into());
    }
    Ok(normalized)
}

fn row_numeric(
    record: &csv::StringRecord,
    index: usize,
    row_number: usize,
    field: &str,
    width: usize,
    scale: usize,
) -> Result<String, Box<dyn Error>> {
    numeric_field(&record[index], width, scale)
        .map_err(|error| format!("row {row_number}: {field}: {error}").into())
}

fn checked_user(value: &str) -> Result<String, Box<dyn Error>> {
    let value = value.trim();
    if value.chars().count() > 5 || value.chars().any(char::is_control) {
        return Err("last_user must contain at most five characters".into());
    }
    Ok(value.to_owned())
}

fn checked_audit_user(value: &str) -> Result<String, Box<dyn Error>> {
    let user = checked_user(value)?;
    if user.is_empty() {
        return Err("audit user must not be empty".into());
    }
    Ok(user)
}

fn legacy_date(value: &str) -> Result<String, Box<dyn Error>> {
    let value = value.trim();
    if value.is_empty() {
        return Ok(String::new());
    }
    if value.len() != 8 || !value.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err("legacy registration date must contain YYYYMMDD".into());
    }
    let date = format!("{}-{}-{}", &value[..4], &value[4..6], &value[6..]);
    if !valid_date(&date) {
        return Err("invalid legacy registration date".into());
    }
    Ok(date)
}

fn write_entries(entries: &AdjustmentResults, out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(HEADERS)?;
    for entry in entries.values() {
        writer.write_record(entry.fields())?;
    }
    writer.flush()?;
    Ok(())
}
