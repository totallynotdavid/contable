use super::ventas::{Table, round0};
use std::{
    collections::{HashMap, HashSet},
    error::Error,
    io::Write,
    path::Path,
};

const DETAIL_FIELDS: [&str; 15] = [
    "record_type",
    "period",
    "parity",
    "subjournal",
    "ruc",
    "perception_document_type",
    "perception_series",
    "perception_number",
    "perception_date",
    "perception_amount",
    "source_document_type",
    "source_series",
    "source_number",
    "source_date",
    "total_voucher",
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
    journal_path: &Path,
    annexes_path: &Path,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let rows = query(
        period,
        tables_path,
        accounts_path,
        journal_path,
        annexes_path,
        QuerySelection::Both,
    )?;
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(DETAIL_FIELDS)?;
    writer.write_record([
        "criteria", period, "partial", "", "", "", "", "", "", "", "", "", "", "", "",
    ])?;
    for row in rows {
        writer.write_record([
            "detail".to_owned(),
            period.to_owned(),
            "partial".to_owned(),
            row.subjournal,
            row.ruc,
            row.perception_document_type,
            row.perception_series,
            row.perception_number,
            row.perception_date,
            display_amount(row.perception_amount),
            row.source_document_type,
            row.source_series,
            row.source_number,
            row.source_date,
            display_amount(row.total_voucher),
        ])?;
    }
    writer.flush()?;
    Ok(())
}

pub fn calcular(
    period: &str,
    tables_path: &Path,
    accounts_path: &Path,
    journal_path: &Path,
    annexes_path: &Path,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let rows = query(
        period,
        tables_path,
        accounts_path,
        journal_path,
        annexes_path,
        QuerySelection::Both,
    )?;
    let total = round0(
        rows.iter()
            .map(|row| row.perception_amount.unwrap_or(0.0))
            .sum(),
    );
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(WORKPAPER_FIELDS)?;
    writer.write_record([
        period.to_owned(),
        "900".to_owned(),
        String::new(),
        format!("{total:.5}"),
        String::new(),
        "partial".to_owned(),
    ])?;
    writer.flush()?;
    Ok(())
}

pub fn sunat_facturas(
    period: &str,
    tables_path: &Path,
    accounts_path: &Path,
    journal_path: &Path,
    annexes_path: &Path,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let rows = query(
        period,
        tables_path,
        accounts_path,
        journal_path,
        annexes_path,
        QuerySelection::CtApCo,
    )?;
    let document_codes = document_codes(&Table::read(tables_path)?)?;
    for row in rows {
        let sunat_type = document_codes
            .get(&row.perception_document_type)
            .map(|description| characters(description, 58, 2).trim().to_owned())
            .unwrap_or_default();
        write_sunat_line(
            &mut out,
            &[
                row.ruc.trim().to_owned(),
                sunat_type,
                row.perception_series.trim().to_owned(),
                row.perception_number.trim().to_owned(),
                sunat_date(&row.perception_date)?,
                sunat_amount(row.perception_amount),
            ],
        )?;
    }
    Ok(())
}

pub fn sunat_comprobantes(
    period: &str,
    tables_path: &Path,
    accounts_path: &Path,
    journal_path: &Path,
    annexes_path: &Path,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let rows = query(
        period,
        tables_path,
        accounts_path,
        journal_path,
        annexes_path,
        QuerySelection::CtApCr,
    )?;
    let document_codes = document_codes(&Table::read(tables_path)?)?;
    for row in rows {
        let source_type = document_codes
            .get(&row.source_document_type)
            .map(|description| last_characters(description, 2))
            .unwrap_or_default();
        write_sunat_line(
            &mut out,
            &[
                row.ruc.trim().to_owned(),
                row.perception_series.trim().to_owned(),
                row.perception_number.trim().to_owned(),
                sunat_date(&row.perception_date)?,
                sunat_amount(row.perception_amount),
                source_type.trim().to_owned(),
                row.source_series.trim().to_owned(),
                row.source_number.trim().to_owned(),
                sunat_date(&row.source_date)?,
                sunat_amount(row.total_voucher),
            ],
        )?;
    }
    Ok(())
}

fn query(
    period: &str,
    tables_path: &Path,
    accounts_path: &Path,
    journal_path: &Path,
    annexes_path: &Path,
    selection: QuerySelection,
) -> Result<Vec<PerceptionRow>, Box<dyn Error>> {
    super::validate_period(period)?;
    let tables = Table::read(tables_path)?;
    let accounts = Table::read(accounts_path)?;
    let journal = Table::read(journal_path)?;
    let annexes = Table::read(annexes_path)?;
    let config = Config::read(&tables, &accounts)?;
    let journal_fields = JournalFields::new(&journal)?;
    let annex_fields = AnnexFields::new(&annexes)?;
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

    let mut debit_totals = HashMap::<DebitGroup, Option<f64>>::new();
    for (index, row) in journal.rows.iter().enumerate() {
        if row[journal_fields.side].trim() != "D" {
            continue;
        }
        let group = DebitGroup::new(row, &journal_fields);
        let amount = optional_number(row, journal_fields.amount, "CTCOMD", index + 2, "DMNIMPOR")?;
        let total = debit_totals.entry(group).or_insert(None);
        if let Some(amount) = amount {
            let current = total.get_or_insert(0.0);
            *current += amount;
            if !current.is_finite() {
                return Err(
                    format!("CTCOMD debit total at row {} is not finite", index + 2).into(),
                );
            }
        }
    }

    let mut distinct = HashSet::new();
    let mut result = Vec::new();
    for (index, row) in journal.rows.iter().enumerate() {
        let subjournal = row[journal_fields.subjournal].trim_end();
        let account = row[journal_fields.account].trim_end();
        let collection_row = selection.includes_ctapco()
            && config.ctapco_account.as_deref() == Some(account)
            && config.zz_subjournals.contains(subjournal)
            && row[journal_fields.side].trim() == "D";
        let source_row = selection.includes_ctapcr()
            && config.ctapcr_account.as_deref() == Some(account)
            && config.perception_subjournals.contains(subjournal);
        if (!collection_row && !source_row)
            || !in_period(&row[journal_fields.computed_date], period)?
        {
            continue;
        }

        if collection_row {
            let rucs = annex_rucs
                .get(&(
                    row[journal_fields.annex_type].trim_end().to_owned(),
                    row[journal_fields.annex].trim_end().to_owned(),
                ))
                .map(Vec::as_slice)
                .unwrap_or(&empty_rucs);
            let document_number = row[journal_fields.document_number].trim_end();
            let (series, number) = split_number(
                document_number,
                row[journal_fields.document_type].trim() == "TK",
            );
            let amount =
                optional_number(row, journal_fields.amount, "CTCOMD", index + 2, "DMNIMPOR")?;
            let total_voucher = optional_number(
                row,
                journal_fields.voucher_total,
                "CTCOMD",
                index + 2,
                "DIMPBMN",
            )?;
            for ruc in rucs {
                insert_result(
                    &mut distinct,
                    &mut result,
                    PerceptionRow {
                        subjournal: subjournal.to_owned(),
                        ruc: ruc.clone(),
                        perception_document_type: row[journal_fields.document_type]
                            .trim_end()
                            .to_owned(),
                        perception_series: series.clone(),
                        perception_number: number.clone(),
                        perception_date: row[journal_fields.document_date].trim_end().to_owned(),
                        perception_amount: amount,
                        source_document_type: row[journal_fields.reference_type]
                            .trim_end()
                            .to_owned(),
                        source_series: String::new(),
                        source_number: String::new(),
                        source_date: row[journal_fields.reference_date].trim_end().to_owned(),
                        total_voucher,
                    },
                    selection.deduplicates(),
                );
            }
        }

        if source_row {
            let document_number = row[journal_fields.document_number].trim_end();
            let (series, number) = split_number(document_number, false);
            let reference_number = row[journal_fields.reference_number].trim_end();
            let (reference_series, reference_number) = split_number(reference_number, false);
            let group = DebitGroup::new(row, &journal_fields);
            let perception_amount = debit_totals.get(&group).copied().flatten();
            let total_voucher = optional_number(
                row,
                journal_fields.voucher_total,
                "CTCOMD",
                index + 2,
                "DIMPBMN",
            )?;
            let rucs = annex_rucs
                .get(&(
                    row[journal_fields.annex_type].trim_end().to_owned(),
                    row[journal_fields.annex].trim_end().to_owned(),
                ))
                .map(Vec::as_slice)
                .unwrap_or(&empty_rucs);
            for ruc in rucs {
                insert_result(
                    &mut distinct,
                    &mut result,
                    PerceptionRow {
                        subjournal: subjournal.to_owned(),
                        ruc: ruc.clone(),
                        perception_document_type: row[journal_fields.document_type]
                            .trim_end()
                            .to_owned(),
                        perception_series: series.clone(),
                        perception_number: number.clone(),
                        perception_date: row[journal_fields.document_date].trim_end().to_owned(),
                        perception_amount,
                        source_document_type: row[journal_fields.reference_type]
                            .trim_end()
                            .to_owned(),
                        source_series: reference_series.clone(),
                        source_number: reference_number.clone(),
                        source_date: row[journal_fields.reference_date].trim_end().to_owned(),
                        total_voucher,
                    },
                    selection.deduplicates(),
                );
            }
        }
    }

    result.sort_by(PerceptionRow::compare);
    Ok(result)
}

fn insert_result(
    seen: &mut HashSet<RowKey>,
    rows: &mut Vec<PerceptionRow>,
    row: PerceptionRow,
    deduplicate: bool,
) {
    if !deduplicate || seen.insert(RowKey::from(&row)) {
        rows.push(row);
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum QuerySelection {
    Both,
    CtApCo,
    CtApCr,
}

impl QuerySelection {
    fn includes_ctapco(self) -> bool {
        self != Self::CtApCr
    }

    fn includes_ctapcr(self) -> bool {
        self != Self::CtApCo
    }

    fn deduplicates(self) -> bool {
        self == Self::Both
    }
}

fn document_codes(tables: &Table) -> Result<HashMap<String, String>, Box<dyn Error>> {
    let code = tables.index("TCOD")?;
    let key = tables.index("TCLAVE")?;
    let description = tables.index("TDESCRI")?;
    Ok(tables
        .rows
        .iter()
        .filter(|row| row[code].trim() == "06")
        .map(|row| {
            (
                row[key].trim_end().to_owned(),
                row[description].trim_end().to_owned(),
            )
        })
        .collect())
}

fn characters(value: &str, start: usize, count: usize) -> String {
    value.chars().skip(start).take(count).collect()
}

fn last_characters(value: &str, count: usize) -> String {
    value
        .chars()
        .rev()
        .take(count)
        .collect::<String>()
        .chars()
        .rev()
        .collect()
}

fn sunat_date(value: &str) -> Result<String, Box<dyn Error>> {
    let value = value.trim();
    if value.is_empty() {
        return Ok(String::new());
    }
    let bytes = value.as_bytes();
    if bytes.len() >= 10
        && bytes[..4].iter().all(u8::is_ascii_digit)
        && bytes[4] == b'-'
        && bytes[5..7].iter().all(u8::is_ascii_digit)
        && bytes[8..10].iter().all(u8::is_ascii_digit)
    {
        return Ok(format!(
            "{}/{}/{}",
            &value[8..10],
            &value[5..7],
            &value[..4]
        ));
    }
    if bytes.len() >= 8 && bytes[..8].iter().all(u8::is_ascii_digit) {
        return Ok(format!("{}/{}/{}", &value[6..8], &value[4..6], &value[..4]));
    }
    Err(format!("date {value:?} cannot be formatted for SUNAT output").into())
}

fn sunat_amount(amount: Option<f64>) -> String {
    format!("{:.2}", amount.unwrap_or(0.0).abs())
}

fn write_sunat_line(out: &mut impl Write, fields: &[String]) -> Result<(), Box<dyn Error>> {
    let mut line = fields.join("|");
    line.push_str("|\n");
    let line = line
        .chars()
        .map(|character| if character.is_ascii() { character } else { '?' })
        .collect::<String>();
    out.write_all(line.as_bytes())?;
    Ok(())
}

fn display_amount(amount: Option<f64>) -> String {
    amount
        .map(|value| format!("{value:.5}"))
        .unwrap_or_default()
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

fn split_number(value: &str, ticket: bool) -> (String, String) {
    if ticket {
        return (String::new(), value.to_owned());
    }
    match value.split_once('-') {
        Some((series, number)) => (
            series.to_owned(),
            number.chars().take(10).collect::<String>(),
        ),
        None => (
            value.chars().take(3).collect::<String>(),
            value.chars().skip(3).take(10).collect::<String>(),
        ),
    }
}

struct Config {
    ctapco_account: Option<String>,
    ctapcr_account: Option<String>,
    perception_subjournals: HashSet<String>,
    zz_subjournals: HashSet<String>,
}

impl Config {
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
            ctapco_account: None,
            ctapcr_account: None,
            perception_subjournals: HashSet::new(),
            zz_subjournals: HashSet::new(),
        };
        for row in &tables.rows {
            if row[table_code].trim() == "P1" {
                let config_key = row[key].trim_end();
                let account: String = row[description].chars().take(12).collect();
                let account = account.trim().to_owned();
                if account_codes.contains(&account) {
                    if config_key.starts_with("CTAPCR") {
                        config.ctapcr_account = Some(account);
                    } else if config_key.starts_with("CTAPCO") {
                        config.ctapco_account = Some(account);
                    }
                }
                if config_key.starts_with("SUBPCR") {
                    let subjournal = first_chars(&row[description], 4);
                    if subjournals.contains(&subjournal) {
                        config.perception_subjournals.insert(subjournal);
                    }
                }
            } else if row[table_code].trim() == "53" && row[key].trim_end().starts_with("ZZSUB") {
                let subjournal = first_chars(&row[description], 4);
                if subjournals.contains(&subjournal) {
                    config.zz_subjournals.insert(subjournal);
                }
            }
        }
        Ok(config)
    }
}

fn first_chars(value: &str, count: usize) -> String {
    value
        .chars()
        .take(count)
        .collect::<String>()
        .trim()
        .to_owned()
}

struct JournalFields {
    subjournal: usize,
    voucher: usize,
    account: usize,
    side: usize,
    amount: usize,
    annex_type: usize,
    annex: usize,
    document_type: usize,
    document_number: usize,
    computed_date: usize,
    document_date: usize,
    reference_type: usize,
    reference_number: usize,
    reference_date: usize,
    voucher_total: usize,
}

impl JournalFields {
    fn new(table: &Table) -> Result<Self, Box<dyn Error>> {
        Ok(Self {
            subjournal: table.index("DSUBDIA")?,
            voucher: table.index("DCOMPRO")?,
            account: table.index("DCUENTA")?,
            side: table.index("DDH")?,
            amount: table.index("DMNIMPOR")?,
            annex_type: table.index("DVANEXO")?,
            annex: table.index("DCODANE")?,
            document_type: table.index("DTIPDOC")?,
            document_number: table.index("DNUMDOC")?,
            computed_date: table.index("DFECCOM2")?,
            document_date: table.index("DFECDOC2")?,
            reference_type: table.index("DTIPDOR")?,
            reference_number: table.index("DNUMDOR")?,
            reference_date: table.index("DFECDO2")?,
            voucher_total: table.index("DIMPBMN")?,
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

#[derive(Clone)]
struct PerceptionRow {
    subjournal: String,
    ruc: String,
    perception_document_type: String,
    perception_series: String,
    perception_number: String,
    perception_date: String,
    perception_amount: Option<f64>,
    source_document_type: String,
    source_series: String,
    source_number: String,
    source_date: String,
    total_voucher: Option<f64>,
}

impl PerceptionRow {
    fn compare(&self, other: &Self) -> std::cmp::Ordering {
        self.subjournal
            .cmp(&other.subjournal)
            .then_with(|| self.ruc.cmp(&other.ruc))
            .then_with(|| {
                self.perception_document_type
                    .cmp(&other.perception_document_type)
            })
            .then_with(|| self.perception_series.cmp(&other.perception_series))
            .then_with(|| self.perception_number.cmp(&other.perception_number))
            .then_with(|| self.perception_date.cmp(&other.perception_date))
            .then_with(|| option_cmp(self.perception_amount, other.perception_amount))
            .then_with(|| self.source_document_type.cmp(&other.source_document_type))
            .then_with(|| self.source_series.cmp(&other.source_series))
            .then_with(|| self.source_number.cmp(&other.source_number))
            .then_with(|| self.source_date.cmp(&other.source_date))
            .then_with(|| option_cmp(self.total_voucher, other.total_voucher))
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

#[derive(Hash, PartialEq, Eq)]
struct RowKey {
    subjournal: String,
    ruc: String,
    perception_document_type: String,
    perception_series: String,
    perception_number: String,
    perception_date: String,
    perception_amount: Option<u64>,
    source_document_type: String,
    source_series: String,
    source_number: String,
    source_date: String,
    total_voucher: Option<u64>,
}

impl From<&PerceptionRow> for RowKey {
    fn from(row: &PerceptionRow) -> Self {
        Self {
            subjournal: row.subjournal.clone(),
            ruc: row.ruc.clone(),
            perception_document_type: row.perception_document_type.clone(),
            perception_series: row.perception_series.clone(),
            perception_number: row.perception_number.clone(),
            perception_date: row.perception_date.clone(),
            perception_amount: row.perception_amount.map(normalized_float_bits),
            source_document_type: row.source_document_type.clone(),
            source_series: row.source_series.clone(),
            source_number: row.source_number.clone(),
            source_date: row.source_date.clone(),
            total_voucher: row.total_voucher.map(normalized_float_bits),
        }
    }
}

fn normalized_float_bits(value: f64) -> u64 {
    if value == 0.0 {
        0.0f64.to_bits()
    } else {
        value.to_bits()
    }
}

#[derive(Hash, PartialEq, Eq)]
struct DebitGroup {
    subjournal: String,
    voucher: String,
    account: String,
    annex_type: String,
    annex: String,
    document_type: String,
    document_number: String,
}

impl DebitGroup {
    fn new(row: &csv::StringRecord, fields: &JournalFields) -> Self {
        Self {
            subjournal: row[fields.subjournal].trim_end().to_owned(),
            voucher: row[fields.voucher].trim_end().to_owned(),
            account: row[fields.account].trim_end().to_owned(),
            annex_type: row[fields.annex_type].trim_end().to_owned(),
            annex: row[fields.annex].trim_end().to_owned(),
            document_type: row[fields.document_type].trim_end().to_owned(),
            document_number: row[fields.document_number].trim_end().to_owned(),
        }
    }
}
