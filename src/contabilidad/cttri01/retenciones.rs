use super::ventas::{Table, round0};
use std::{
    collections::{HashMap, HashSet},
    error::Error,
    io::Write,
    path::Path,
};

const DETAIL_FIELDS: [&str; 16] = [
    "record_type",
    "period",
    "parity",
    "ruc",
    "source_document_type",
    "source_series",
    "source_number",
    "retention_amount",
    "retention_document_type",
    "retention_series",
    "retention_number",
    "retention_document_date",
    "voucher_amount",
    "annex_type",
    "annex",
    "source_document_date",
];

const WORKPAPER_FIELDS: [&str; 6] = [
    "LQ_DPERIODO",
    "LQ_DCODRUB",
    "LQ_DESCRIP",
    "LQ_DIMPMN",
    "LQ_DCOBSER",
    "parity",
];

pub fn detalle(
    period: &str,
    tables_path: &Path,
    accounts_path: &Path,
    headers_path: &Path,
    details_path: &Path,
    annexes_path: &Path,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let rows = query(
        period,
        tables_path,
        accounts_path,
        headers_path,
        details_path,
        annexes_path,
    )?;
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(DETAIL_FIELDS)?;
    writer.write_record([
        "criteria", period, "partial", "", "", "", "", "", "", "", "", "", "", "", "", "",
    ])?;
    for row in rows {
        writer.write_record([
            "detail".to_owned(),
            period.to_owned(),
            "partial".to_owned(),
            row.ruc,
            row.source_document_type,
            row.source_series,
            row.source_number,
            display_amount(row.retention_amount),
            row.retention_document_type,
            row.retention_series,
            row.retention_number,
            row.retention_document_date,
            display_amount(row.voucher_amount),
            row.annex_type,
            row.annex,
            row.source_document_date,
        ])?;
    }
    writer.flush()?;
    Ok(())
}

pub fn calcular(
    period: &str,
    tables_path: &Path,
    accounts_path: &Path,
    headers_path: &Path,
    details_path: &Path,
    annexes_path: &Path,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let rows = query(
        period,
        tables_path,
        accounts_path,
        headers_path,
        details_path,
        annexes_path,
    )?;
    let total = round0(
        rows.iter()
            .map(|row| row.retention_amount.unwrap_or(0.0))
            .sum(),
    );
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(WORKPAPER_FIELDS)?;
    writer.write_record([
        period.to_owned(),
        "901".to_owned(),
        String::new(),
        format!("{total:.5}"),
        String::new(),
        "partial".to_owned(),
    ])?;
    writer.flush()?;
    Ok(())
}

fn query(
    period: &str,
    tables_path: &Path,
    accounts_path: &Path,
    headers_path: &Path,
    details_path: &Path,
    annexes_path: &Path,
) -> Result<Vec<RetentionRow>, Box<dyn Error>> {
    super::validate_period(period)?;
    let tables = Table::read(tables_path)?;
    let accounts = Table::read(accounts_path)?;
    let headers = Table::read(headers_path)?;
    let details = Table::read(details_path)?;
    let annexes = Table::read(annexes_path)?;
    let config = RetentionConfig::read(&tables, &accounts)?;
    let header_fields = HeaderFields::new(&headers)?;
    let detail_fields = DetailFields::new(&details)?;
    let annex_fields = AnnexFields::new(&annexes)?;

    let headers = headers
        .rows
        .iter()
        .map(|row| {
            (
                row[header_fields.subjournal].trim_end().to_owned(),
                row[header_fields.voucher].trim_end().to_owned(),
            )
        })
        .collect::<HashSet<_>>();

    let mut signed_totals = HashMap::<RetentionDebitGroup, Option<f64>>::new();
    for (index, row) in details.rows.iter().enumerate() {
        let subjournal = row[detail_fields.subjournal].trim_end();
        if config.account.as_deref() != Some(row[detail_fields.account].trim_end())
            || !config.subjournals.contains(subjournal)
            || !headers.contains(&(
                subjournal.to_owned(),
                row[detail_fields.voucher].trim_end().to_owned(),
            ))
            || !in_period(&row[detail_fields.computed_date], period)?
        {
            continue;
        }
        let group = RetentionDebitGroup::new(row, &detail_fields);
        let total = signed_totals.entry(group).or_insert(None);
        if let Some(amount) =
            optional_number(row, detail_fields.amount, "CTCOMD", index + 2, "DMNIMPOR")?
        {
            let signed = if row[detail_fields.side].trim() == "D" {
                amount
            } else {
                -amount
            };
            let total = total.get_or_insert(0.0);
            *total += signed;
            if !total.is_finite() {
                return Err(format!(
                    "CTCOMD signed retention total at row {} is not finite",
                    index + 2
                )
                .into());
            }
        }
    }

    let mut grouped = HashMap::<RetentionOuterGroup, (Option<f64>, Option<f64>)>::new();
    for (index, row) in details.rows.iter().enumerate() {
        let subjournal = row[detail_fields.subjournal].trim_end();
        if config.account.as_deref() != Some(row[detail_fields.account].trim_end())
            || !config.subjournals.contains(subjournal)
            || !in_period(&row[detail_fields.computed_date], period)?
        {
            continue;
        }
        let debit_group = RetentionDebitGroup::new(row, &detail_fields);
        let signed_total = signed_totals.get(&debit_group).copied().flatten();
        let group = RetentionOuterGroup::new(row, &detail_fields, signed_total);
        let voucher_amount = optional_number(
            row,
            detail_fields.voucher_amount,
            "CTCOMD",
            index + 2,
            "DIMPBMN",
        )?;
        let totals = grouped.entry(group).or_insert((signed_total, None));
        if let Some(amount) = voucher_amount {
            let current = totals.1.get_or_insert(0.0);
            *current += amount;
            if !current.is_finite() {
                return Err(
                    format!("CTCOMD voucher total at row {} is not finite", index + 2).into(),
                );
            }
        }
    }

    let annex_rucs = annexes.rows.iter().fold(
        HashMap::<(String, String), Vec<String>>::new(),
        |mut map, row| {
            map.entry((
                row[annex_fields.kind].trim_end().to_owned(),
                row[annex_fields.code].trim_end().to_owned(),
            ))
            .or_default()
            .push(row[annex_fields.ruc].trim_end().to_owned());
            map
        },
    );
    let empty_rucs = [String::new()];
    let mut result = Vec::new();
    for (group, (signed_amount, voucher_amount)) in grouped {
        let rucs = annex_rucs
            .get(&(group.annex_type.clone(), group.annex.clone()))
            .map(Vec::as_slice)
            .unwrap_or(&empty_rucs);
        for ruc in rucs {
            result.push(RetentionRow {
                ruc: ruc.clone(),
                source_document_type: group.source_document_type.clone(),
                source_series: String::new(),
                source_number: group.source_document_number.clone(),
                retention_amount: signed_amount.map(f64::abs),
                retention_document_type: group.retention_document_type.clone(),
                retention_series: String::new(),
                retention_number: group.retention_document_number.clone(),
                retention_document_date: group.retention_document_date.clone(),
                voucher_amount,
                annex_type: group.annex_type.clone(),
                annex: group.annex.clone(),
                source_document_date: group.source_document_date.clone(),
            });
        }
    }
    result.sort_by(RetentionRow::compare);
    Ok(result)
}

fn in_period(value: &str, period: &str) -> Result<bool, Box<dyn Error>> {
    let value = value.trim();
    if value.is_empty() {
        return Ok(false);
    }
    let bytes = value.as_bytes();
    let year_month = if bytes.len() >= 10
        && bytes[..4].iter().all(u8::is_ascii_digit)
        && bytes[4] == b'-'
        && bytes[5..7].iter().all(u8::is_ascii_digit)
    {
        format!("{}{}", &value[..4], &value[5..7])
    } else if bytes.len() >= 6 && bytes[..6].iter().all(u8::is_ascii_digit) {
        value[..6].to_owned()
    } else {
        return Err(
            format!("CTCOMD DFECCOM2 value {value:?} is not YYYY-MM-DD or YYYYMMDD").into(),
        );
    };
    Ok(year_month == period)
}

fn optional_number(
    row: &csv::StringRecord,
    index: usize,
    table: &str,
    row_number: usize,
    field: &str,
) -> Result<Option<f64>, Box<dyn Error>> {
    let value = row[index].trim();
    if value.is_empty() {
        return Ok(None);
    }
    let parsed = value
        .parse::<f64>()
        .map_err(|error| format!("{table} row {row_number} {field} is not numeric: {error}"))?;
    if !parsed.is_finite() {
        return Err(format!("{table} row {row_number} {field} is not finite").into());
    }
    Ok(Some(parsed))
}

fn display_amount(amount: Option<f64>) -> String {
    amount
        .map(|value| format!("{value:.5}"))
        .unwrap_or_default()
}

struct RetentionConfig {
    account: Option<String>,
    subjournals: HashSet<String>,
}

impl RetentionConfig {
    fn read(tables: &Table, accounts: &Table) -> Result<Self, Box<dyn Error>> {
        let table_code = tables.index("TCOD")?;
        let key = tables.index("TCLAVE")?;
        let description = tables.index("TDESCRI")?;
        let account_column = accounts.index("PCUENTA")?;
        let account_codes = accounts
            .rows
            .iter()
            .map(|row| row[account_column].trim_end().to_owned())
            .collect::<HashSet<_>>();
        let subjournals = tables
            .rows
            .iter()
            .filter(|row| row[table_code].trim() == "02")
            .map(|row| row[key].trim_end().to_owned())
            .collect::<HashSet<_>>();
        let mut config = Self {
            account: None,
            subjournals: HashSet::new(),
        };
        for row in &tables.rows {
            if row[table_code].trim() != "93" {
                continue;
            }
            let config_key = row[key].trim_end();
            if config_key == "CTAR" {
                let account: String = row[description].chars().take(12).collect();
                let account = account.trim().to_owned();
                if !account.is_empty() && account_codes.contains(&account) {
                    config.account = Some(account);
                }
            } else if config_key.starts_with("SUBR") {
                let subjournal: String = row[description].chars().take(4).collect();
                let subjournal = subjournal.trim().to_owned();
                if subjournals.contains(&subjournal) {
                    config.subjournals.insert(subjournal);
                }
            }
        }
        Ok(config)
    }
}

struct HeaderFields {
    subjournal: usize,
    voucher: usize,
}

impl HeaderFields {
    fn new(table: &Table) -> Result<Self, Box<dyn Error>> {
        Ok(Self {
            subjournal: table.index("CSUBDIA")?,
            voucher: table.index("CCOMPRO")?,
        })
    }
}

struct DetailFields {
    subjournal: usize,
    voucher: usize,
    account: usize,
    annex_type: usize,
    annex: usize,
    side: usize,
    amount: usize,
    document_type: usize,
    document_number: usize,
    reference_type: usize,
    reference_number: usize,
    document_date: usize,
    computed_date: usize,
    reference_date: usize,
    voucher_amount: usize,
}

impl DetailFields {
    fn new(table: &Table) -> Result<Self, Box<dyn Error>> {
        Ok(Self {
            subjournal: table.index("DSUBDIA")?,
            voucher: table.index("DCOMPRO")?,
            account: table.index("DCUENTA")?,
            annex_type: table.index("DVANEXO")?,
            annex: table.index("DCODANE")?,
            side: table.index("DDH")?,
            amount: table.index("DMNIMPOR")?,
            document_type: table.index("DTIPDOC")?,
            document_number: table.index("DNUMDOC")?,
            reference_type: table.index("DTIPDOR")?,
            reference_number: table.index("DNUMDOR")?,
            document_date: table.index("DFECDOC2")?,
            computed_date: table.index("DFECCOM2")?,
            reference_date: table.index("DFECDO2")?,
            voucher_amount: table.index("DIMPBMN")?,
        })
    }
}

struct AnnexFields {
    kind: usize,
    code: usize,
    ruc: usize,
}

impl AnnexFields {
    fn new(table: &Table) -> Result<Self, Box<dyn Error>> {
        Ok(Self {
            kind: table.index("AVANEXO")?,
            code: table.index("ACODANE")?,
            ruc: table.index("ARUC")?,
        })
    }
}

#[derive(Hash, PartialEq, Eq)]
struct RetentionDebitGroup {
    subjournal: String,
    voucher: String,
    annex_type: String,
    annex: String,
    reference_number: String,
    retention_number: String,
}

impl RetentionDebitGroup {
    fn new(row: &csv::StringRecord, fields: &DetailFields) -> Self {
        Self {
            subjournal: row[fields.subjournal].trim_end().to_owned(),
            voucher: row[fields.voucher].trim_end().to_owned(),
            annex_type: row[fields.annex_type].trim_end().to_owned(),
            annex: row[fields.annex].trim_end().to_owned(),
            reference_number: row[fields.reference_number].trim_end().to_owned(),
            retention_number: row[fields.document_number].trim_end().to_owned(),
        }
    }
}

#[derive(Hash, PartialEq, Eq)]
struct RetentionOuterGroup {
    subjournal: String,
    voucher: String,
    annex_type: String,
    annex: String,
    source_document_type: String,
    source_document_number: String,
    retention_document_type: String,
    retention_document_number: String,
    source_document_date: String,
    retention_document_date: String,
    signed_amount_bits: Option<u64>,
}

impl RetentionOuterGroup {
    fn new(row: &csv::StringRecord, fields: &DetailFields, signed_amount: Option<f64>) -> Self {
        Self {
            subjournal: row[fields.subjournal].trim_end().to_owned(),
            voucher: row[fields.voucher].trim_end().to_owned(),
            annex_type: row[fields.annex_type].trim_end().to_owned(),
            annex: row[fields.annex].trim_end().to_owned(),
            source_document_type: row[fields.reference_type].trim_end().to_owned(),
            source_document_number: row[fields.reference_number].trim_end().to_owned(),
            retention_document_type: row[fields.document_type].trim_end().to_owned(),
            retention_document_number: row[fields.document_number].trim_end().to_owned(),
            source_document_date: row[fields.reference_date].trim_end().to_owned(),
            retention_document_date: row[fields.document_date].trim_end().to_owned(),
            signed_amount_bits: signed_amount.map(float_bits),
        }
    }
}

#[derive(Clone)]
struct RetentionRow {
    ruc: String,
    source_document_type: String,
    source_series: String,
    source_number: String,
    retention_amount: Option<f64>,
    retention_document_type: String,
    retention_series: String,
    retention_number: String,
    retention_document_date: String,
    voucher_amount: Option<f64>,
    annex_type: String,
    annex: String,
    source_document_date: String,
}

impl RetentionRow {
    fn compare(&self, other: &Self) -> std::cmp::Ordering {
        self.ruc
            .cmp(&other.ruc)
            .then_with(|| self.source_document_type.cmp(&other.source_document_type))
            .then_with(|| self.source_series.cmp(&other.source_series))
            .then_with(|| self.source_number.cmp(&other.source_number))
            .then_with(|| self.annex_type.cmp(&other.annex_type))
            .then_with(|| self.annex.cmp(&other.annex))
            .then_with(|| self.source_document_date.cmp(&other.source_document_date))
            .then_with(|| {
                self.retention_document_type
                    .cmp(&other.retention_document_type)
            })
            .then_with(|| self.retention_series.cmp(&other.retention_series))
            .then_with(|| self.retention_number.cmp(&other.retention_number))
            .then_with(|| {
                self.retention_document_date
                    .cmp(&other.retention_document_date)
            })
            .then_with(|| option_cmp(self.retention_amount, other.retention_amount))
            .then_with(|| option_cmp(self.voucher_amount, other.voucher_amount))
    }
}

fn option_cmp(left: Option<f64>, right: Option<f64>) -> std::cmp::Ordering {
    match (left, right) {
        (None, None) => std::cmp::Ordering::Equal,
        (None, Some(_)) => std::cmp::Ordering::Less,
        (Some(_), None) => std::cmp::Ordering::Greater,
        (Some(left), Some(right)) => left.total_cmp(&right),
    }
}

fn float_bits(value: f64) -> u64 {
    if value == 0.0 {
        0.0f64.to_bits()
    } else {
        value.to_bits()
    }
}
