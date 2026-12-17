use crate::contabilidad::importes::{cents, money};
use crate::vouchers::{column, deleted, journal_row_is_deleted};
use std::{
    collections::{BTreeMap, HashMap},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

const HEADERS: [&str; 38] = [
    "record_type",
    "account",
    "account_name",
    "rubric",
    "rubric_name",
    "annex_type",
    "annex",
    "annex_name",
    "cost_center",
    "cost_center_name",
    "reference_annex",
    "reference_annex_name",
    "date",
    "subjournal",
    "voucher",
    "document_type",
    "document_number",
    "document_date",
    "memo",
    "currency",
    "side",
    "amount",
    "us_debit",
    "us_credit",
    "mn_debit",
    "mn_credit",
    "filter_annex_type",
    "filter_order",
    "filter_summary",
    "filter_reference",
    "filter_account_start",
    "filter_account_end",
    "filter_annex_start",
    "filter_annex_end",
    "filter_center_start",
    "filter_center_end",
    "filter_date_start",
    "filter_date_end",
];

#[derive(Clone, Copy)]
enum Order {
    AccountAnnexCenter,
    CenterAccountAnnex,
}

impl Order {
    fn parse(value: &str) -> Result<Self, Box<dyn Error>> {
        match value {
            "cuenta-anexo-centro" => Ok(Self::AccountAnnexCenter),
            "centro-cuenta-anexo" => Ok(Self::CenterAccountAnnex),
            _ => Err("order must be cuenta-anexo-centro or centro-cuenta-anexo".into()),
        }
    }

    fn key(self, row: &ReportRow, include_reference: bool) -> Vec<String> {
        let mut key = match self {
            Self::AccountAnnexCenter => vec![
                row.account.clone(),
                row.annex.clone(),
                row.cost_center.clone(),
            ],
            Self::CenterAccountAnnex => vec![
                row.cost_center.clone(),
                row.account.clone(),
                row.annex.clone(),
            ],
        };
        if include_reference {
            key.push(row.reference_annex.clone());
        }
        key
    }
}

pub struct Selection<'a> {
    pub annex_type: &'a str,
    pub account_start: &'a str,
    pub account_end: &'a str,
    pub annex_start: &'a str,
    pub annex_end: &'a str,
    pub center_start: &'a str,
    pub center_end: &'a str,
    pub date_start: &'a str,
    pub date_end: &'a str,
    pub summarized: &'a str,
    pub include_reference: &'a str,
    pub order: &'a str,
}

struct Account {
    name: String,
    cost_format: String,
    annex_type: String,
    reference_annex_type: String,
    requires_cost_center: bool,
}

#[derive(Clone, Copy, Default)]
struct Amounts {
    us_debit: i128,
    us_credit: i128,
    mn_debit: i128,
    mn_credit: i128,
}

impl Amounts {
    fn add(&mut self, other: Self) -> Result<(), Box<dyn Error>> {
        for (total, value) in [
            (&mut self.us_debit, other.us_debit),
            (&mut self.us_credit, other.us_credit),
            (&mut self.mn_debit, other.mn_debit),
            (&mut self.mn_credit, other.mn_credit),
        ] {
            *total = total.checked_add(value).ok_or("report total overflow")?;
        }
        Ok(())
    }
}

#[derive(Clone)]
struct ReportRow {
    record_type: String,
    account: String,
    account_name: String,
    rubric: String,
    rubric_name: String,
    annex_type: String,
    annex: String,
    annex_name: String,
    cost_center: String,
    cost_center_name: String,
    reference_annex: String,
    reference_annex_name: String,
    date: String,
    subjournal: String,
    voucher: String,
    document_type: String,
    document_number: String,
    document_date: String,
    memo: String,
    currency: String,
    side: String,
    amount: String,
    amounts: Amounts,
    source_row: usize,
}

impl ReportRow {
    fn write(&self, writer: &mut csv::Writer<impl Write>) -> Result<(), Box<dyn Error>> {
        writer.write_record([
            self.record_type.as_str(),
            self.account.as_str(),
            self.account_name.as_str(),
            self.rubric.as_str(),
            self.rubric_name.as_str(),
            self.annex_type.as_str(),
            self.annex.as_str(),
            self.annex_name.as_str(),
            self.cost_center.as_str(),
            self.cost_center_name.as_str(),
            self.reference_annex.as_str(),
            self.reference_annex_name.as_str(),
            self.date.as_str(),
            self.subjournal.as_str(),
            self.voucher.as_str(),
            self.document_type.as_str(),
            self.document_number.as_str(),
            self.document_date.as_str(),
            self.memo.as_str(),
            self.currency.as_str(),
            self.side.as_str(),
            self.amount.as_str(),
            &money(self.amounts.us_debit),
            &money(self.amounts.us_credit),
            &money(self.amounts.mn_debit),
            &money(self.amounts.mn_credit),
            "",
            "",
            "",
            "",
            "",
            "",
            "",
            "",
            "",
            "",
            "",
            "",
        ])?;
        Ok(())
    }
}

pub fn emitir(
    journal: &Path,
    accounts: &Path,
    formats: &Path,
    cost_centers: &Path,
    annexes: &Path,
    selection: Selection<'_>,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let order = Order::parse(selection.order)?;
    let summarized = parse_switch(selection.summarized, "summarized")?;
    let include_reference = parse_switch(selection.include_reference, "include reference")?;
    validate_date(&selection.date_start)?;
    validate_date(&selection.date_end)?;
    if selection.date_start > selection.date_end {
        return Err("date start must not be greater than date end".into());
    }
    validate_code(&selection.annex_type, "annex type", 1, 1)?;
    if selection.account_start > selection.account_end {
        return Err("account start must not be greater than end".into());
    }
    if selection.annex_start > selection.annex_end {
        return Err("annex start must not be greater than end".into());
    }
    if selection.center_start > selection.center_end {
        return Err("cost center start must not be greater than end".into());
    }

    let account_map = load_accounts(&fs::read(accounts)?)?;
    validate_account_range(&account_map, &selection)?;
    let center_map = load_key_names(cost_centers, "code", "name", "cost center")?;
    validate_range(
        &center_map,
        selection.center_start,
        selection.center_end,
        "cost center",
    )?;
    let annex_map = load_annexes(annexes)?;
    let selected_annexes: BTreeMap<_, _> = annex_map
        .iter()
        .filter(|((kind, code), _)| {
            kind == selection.annex_type
                && code.as_str() >= selection.annex_start
                && code.as_str() <= selection.annex_end
        })
        .map(|((_kind, code), name)| (code.clone(), name.clone()))
        .collect();
    validate_range(
        &selected_annexes,
        selection.annex_start,
        selection.annex_end,
        "annex",
    )?;
    let rubric_names = load_rubric_names(formats)?;
    let mut rows = select_rows(
        &fs::read(journal)?,
        &account_map,
        &center_map,
        &selected_annexes,
        &annex_map,
        &rubric_names,
        &selection,
        include_reference,
    )?;

    if summarized {
        rows = summarize(rows, order, include_reference)?;
    } else {
        rows.sort_by(|left, right| {
            order
                .key(left, include_reference)
                .cmp(&order.key(right, include_reference))
                .then_with(|| left.document_date.cmp(&right.document_date))
                .then_with(|| left.subjournal.cmp(&right.subjournal))
                .then_with(|| left.voucher.cmp(&right.voucher))
                .then_with(|| left.source_row.cmp(&right.source_row))
        });
    }
    write_report(&mut out, rows, &selection, summarized, include_reference)
}

fn parse_switch(value: &str, label: &str) -> Result<bool, Box<dyn Error>> {
    match value {
        "S" => Ok(true),
        "N" => Ok(false),
        _ => Err(format!("{label} must be S or N").into()),
    }
}

fn validate_code(value: &str, label: &str, min: usize, max: usize) -> Result<(), Box<dyn Error>> {
    if value.len() < min
        || value.len() > max
        || !value.bytes().all(|byte| byte.is_ascii_alphanumeric())
    {
        return Err(format!("{label} must contain {min} to {max} ASCII letters or digits").into());
    }
    Ok(())
}

fn validate_date(value: &str) -> Result<(), Box<dyn Error>> {
    let bytes = value.as_bytes();
    if bytes.len() != 10
        || bytes[4] != b'-'
        || bytes[7] != b'-'
        || !bytes[..4].iter().all(u8::is_ascii_digit)
        || !bytes[5..7].iter().all(u8::is_ascii_digit)
        || !bytes[8..].iter().all(u8::is_ascii_digit)
    {
        return Err("date must use YYYY-MM-DD".into());
    }
    let year = value[..4].parse::<u32>()?;
    let month = value[5..7].parse::<u32>()?;
    let day = value[8..10].parse::<u32>()?;
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let days = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return Err("date month must be between 01 and 12".into()),
    };
    if day == 0 || day > days {
        return Err("date day is out of range".into());
    }
    Ok(())
}

fn load_accounts(path: &[u8]) -> Result<HashMap<String, Account>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(path);
    let headers = reader.headers()?.clone();
    let code = column(&headers, "code")?;
    let name = column(&headers, "name")?;
    let cost_format = column(&headers, "cost_format")?;
    let annex_type = column(&headers, "annex_type")?;
    let reference_annex_type = column(&headers, "reference_annex_type")?;
    let requires_cost_center = column(&headers, "requires_cost_center")?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let mut accounts = HashMap::new();
    for row in reader.records() {
        let row = row?;
        if let Some(deleted_column) = deleted_column
            && deleted(row.get(deleted_column).unwrap_or_default())?
        {
            continue;
        }
        let account_code = row[code].to_owned();
        let account = Account {
            name: row[name].to_owned(),
            cost_format: row[cost_format].trim().to_owned(),
            annex_type: row[annex_type].trim().to_owned(),
            reference_annex_type: row[reference_annex_type].trim().to_owned(),
            requires_cost_center: super::plan_de_cuentas::cost_center_enabled(
                &row[requires_cost_center],
                &account_code,
            )?,
        };
        if accounts.insert(account_code.clone(), account).is_some() {
            return Err(format!("duplicate account {account_code}").into());
        }
    }
    Ok(accounts)
}

fn validate_account_range(
    accounts: &HashMap<String, Account>,
    selection: &Selection<'_>,
) -> Result<(), Box<dyn Error>> {
    if !accounts.contains_key(selection.account_start)
        || !accounts.contains_key(selection.account_end)
    {
        return Err("account range endpoints must exist in the chart of accounts".into());
    }
    for (code, account) in accounts {
        if code.as_str() >= selection.account_start
            && code.as_str() <= selection.account_end
            && account.requires_cost_center
            && account.annex_type.is_empty()
        {
            return Err(
                format!("account {code} requires a cost center but has no annex type").into(),
            );
        }
    }
    Ok(())
}

fn load_key_names(
    path: &Path,
    key_name: &str,
    value_name: &str,
    label: &str,
) -> Result<BTreeMap<String, String>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let key = column(&headers, key_name)?;
    let value = column(&headers, value_name)?;
    let mut records = BTreeMap::new();
    for row in reader.records() {
        let row = row?;
        let code = row[key].to_owned();
        if records
            .insert(code.clone(), row[value].to_owned())
            .is_some()
        {
            return Err(format!("duplicate {label} {code}").into());
        }
    }
    Ok(records)
}

fn validate_range(
    records: &BTreeMap<String, String>,
    start: &str,
    end: &str,
    label: &str,
) -> Result<(), Box<dyn Error>> {
    if !records.contains_key(start) || !records.contains_key(end) {
        return Err(format!("{label} range endpoints must exist in its CSV").into());
    }
    Ok(())
}

fn load_annexes(path: &Path) -> Result<BTreeMap<(String, String), String>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let kind = column(&headers, "type")?;
    let code = column(&headers, "code")?;
    let name = column(&headers, "name")?;
    let mut annexes = BTreeMap::new();
    for row in reader.records() {
        let row = row?;
        let key = (row[kind].trim().to_owned(), row[code].trim().to_owned());
        if annexes.insert(key.clone(), row[name].to_owned()).is_some() {
            return Err(format!("duplicate annex {}/{}", key.0, key.1).into());
        }
    }
    Ok(annexes)
}

fn load_rubric_names(path: &Path) -> Result<HashMap<String, String>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let table = column(&headers, "table")?;
    let code = column(&headers, "code")?;
    let name = column(&headers, "name")?;
    let mut rubrics = HashMap::new();
    for row in reader.records() {
        let row = row?;
        if row[table].trim() != "12" {
            continue;
        }
        let rubric = row[code].trim().to_owned();
        if rubrics
            .insert(rubric.clone(), row[name].trim().to_owned())
            .is_some()
        {
            return Err(format!("duplicate Table 12 cost format {rubric}").into());
        }
    }
    Ok(rubrics)
}

fn select_rows(
    journal: &[u8],
    accounts: &HashMap<String, Account>,
    centers: &BTreeMap<String, String>,
    selected_annexes: &BTreeMap<String, String>,
    all_annexes: &BTreeMap<(String, String), String>,
    rubric_names: &HashMap<String, String>,
    selection: &Selection<'_>,
    include_reference: bool,
) -> Result<Vec<ReportRow>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(journal);
    let headers = reader.headers()?.clone();
    let date = column(&headers, "date")?;
    let document_date = column(&headers, "document_date")?;
    let subjournal = column(&headers, "subjournal")?;
    let voucher = column(&headers, "voucher")?;
    let account_code = column(&headers, "account")?;
    let annex_code = column(&headers, "annex")?;
    let cost_center = column(&headers, "cost_center")?;
    let currency = column(&headers, "currency")?;
    let side = column(&headers, "side")?;
    let amount = column(&headers, "amount")?;
    let document_type = optional_column(&headers, "document_type")?;
    let document_number = optional_column(&headers, "document_number")?;
    let memo = optional_column(&headers, "memo")?;
    let reference_annex = optional_column(&headers, "reference_annex")?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let mut result = Vec::new();

    for (index, record) in reader.records().enumerate() {
        let row = record?;
        let row_number = index + 2;
        if journal_row_is_deleted(&row, deleted_column, row_number)? {
            continue;
        }
        let row_date = &row[date];
        let row_document_date = &row[document_date];
        if row_document_date.is_empty()
            || row_document_date < selection.date_start
            || row_document_date > selection.date_end
        {
            continue;
        }
        validate_date(row_document_date).map_err(|error| format!("row {row_number}: {error}"))?;
        let code = &row[account_code];
        if code < selection.account_start || code > selection.account_end {
            continue;
        }
        let account = accounts
            .get(code)
            .ok_or_else(|| format!("row {row_number}: unknown account {code}"))?;
        if !account.requires_cost_center || account.annex_type != selection.annex_type {
            continue;
        }
        let center = &row[cost_center];
        if center < selection.center_start || center > selection.center_end {
            continue;
        }
        let center_name = centers
            .get(center)
            .ok_or_else(|| format!("row {row_number}: unknown cost center {center}"))?;
        let annex = &row[annex_code];
        if annex < selection.annex_start || annex > selection.annex_end {
            continue;
        }
        let annex_name = selected_annexes.get(annex).ok_or_else(|| {
            format!(
                "row {row_number}: unknown annex {}/{}",
                selection.annex_type, annex
            )
        })?;
        let reference_code = if include_reference {
            value_at(&row, reference_annex).to_owned()
        } else {
            String::new()
        };
        let reference_name = if reference_code.is_empty() || account.reference_annex_type.is_empty()
        {
            String::new()
        } else {
            all_annexes
                .get(&(account.reference_annex_type.clone(), reference_code.clone()))
                .cloned()
                .ok_or_else(|| {
                    format!(
                        "row {row_number}: unknown reference annex {}/{}",
                        account.reference_annex_type, reference_code
                    )
                })?
        };
        let value = cents(&row[amount]).map_err(|error| format!("row {row_number}: {error}"))?;
        let row_currency = &row[currency];
        let row_side = &row[side];
        let mut amounts = Amounts::default();
        match (row_currency, row_side) {
            ("US", "D" | "+") => amounts.us_debit = value,
            ("US", "H" | "-") => amounts.us_credit = value,
            ("MN", "D" | "+") => amounts.mn_debit = value,
            ("MN", "H" | "-") => amounts.mn_credit = value,
            (other, _) if other != "MN" && other != "US" => {
                return Err(format!("row {row_number}: unsupported currency {other}").into());
            }
            _ => return Err(format!("row {row_number}: invalid debit/credit side").into()),
        }
        let rubric = account.cost_format.clone();
        result.push(ReportRow {
            record_type: "detail".to_owned(),
            account: code.to_owned(),
            account_name: account.name.clone(),
            rubric_name: rubric_names.get(&rubric).cloned().unwrap_or_default(),
            rubric,
            annex_type: selection.annex_type.to_owned(),
            annex: annex.to_owned(),
            annex_name: annex_name.clone(),
            cost_center: center.to_owned(),
            cost_center_name: center_name.clone(),
            reference_annex: reference_code,
            reference_annex_name: reference_name,
            date: row_date.to_owned(),
            subjournal: row[subjournal].to_owned(),
            voucher: row[voucher].to_owned(),
            document_type: value_at(&row, document_type).to_owned(),
            document_number: value_at(&row, document_number).to_owned(),
            document_date: row_document_date.to_owned(),
            memo: value_at(&row, memo).to_owned(),
            currency: row_currency.to_owned(),
            side: row_side.to_owned(),
            amount: money(value),
            amounts,
            source_row: row_number,
        });
    }
    Ok(result)
}

fn optional_column(
    headers: &csv::StringRecord,
    name: &str,
) -> Result<Option<usize>, Box<dyn Error>> {
    let mut columns = headers
        .iter()
        .enumerate()
        .filter(|(_, header)| *header == name)
        .map(|(index, _)| index);
    let found = columns.next();
    if columns.next().is_some() {
        return Err(format!("duplicate column {name}").into());
    }
    Ok(found)
}

fn value_at(row: &csv::StringRecord, column: Option<usize>) -> &str {
    column.map_or("", |index| &row[index])
}

fn summarize(
    rows: Vec<ReportRow>,
    order: Order,
    include_reference: bool,
) -> Result<Vec<ReportRow>, Box<dyn Error>> {
    let mut summaries = BTreeMap::<Vec<String>, ReportRow>::new();
    for row in rows {
        let key = order.key(&row, include_reference);
        if let Some(summary) = summaries.get_mut(&key) {
            summary.amounts.add(row.amounts)?;
        } else {
            let mut summary = row;
            summary.record_type = "summary".to_owned();
            summary.date.clear();
            summary.subjournal.clear();
            summary.voucher.clear();
            summary.document_type.clear();
            summary.document_number.clear();
            summary.document_date.clear();
            summary.memo.clear();
            summary.currency.clear();
            summary.side.clear();
            summary.amount.clear();
            summary.source_row = 0;
            summaries.insert(key, summary);
        }
    }
    Ok(summaries.into_values().collect())
}

fn write_report(
    out: &mut impl Write,
    rows: Vec<ReportRow>,
    selection: &Selection<'_>,
    summarized: bool,
    include_reference: bool,
) -> Result<(), Box<dyn Error>> {
    let mut total = Amounts::default();
    for row in &rows {
        total.add(row.amounts)?;
    }

    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(HEADERS)?;
    let mut criteria = vec![String::new(); HEADERS.len()];
    criteria[0] = "criteria".to_owned();
    criteria[26] = selection.annex_type.to_owned();
    criteria[27] = selection.order.to_owned();
    criteria[28] = if summarized { "S" } else { "N" }.to_owned();
    criteria[29] = if include_reference { "S" } else { "N" }.to_owned();
    criteria[30] = selection.account_start.to_owned();
    criteria[31] = selection.account_end.to_owned();
    criteria[32] = selection.annex_start.to_owned();
    criteria[33] = selection.annex_end.to_owned();
    criteria[34] = selection.center_start.to_owned();
    criteria[35] = selection.center_end.to_owned();
    criteria[36] = selection.date_start.to_owned();
    criteria[37] = selection.date_end.to_owned();
    writer.write_record(criteria)?;

    for row in &rows {
        row.write(&mut writer)?;
    }
    let grand_total = ReportRow {
        record_type: "grand_total".to_owned(),
        account: String::new(),
        account_name: String::new(),
        rubric: String::new(),
        rubric_name: String::new(),
        annex_type: String::new(),
        annex: String::new(),
        annex_name: String::new(),
        cost_center: String::new(),
        cost_center_name: String::new(),
        reference_annex: String::new(),
        reference_annex_name: String::new(),
        date: String::new(),
        subjournal: String::new(),
        voucher: String::new(),
        document_type: String::new(),
        document_number: String::new(),
        document_date: String::new(),
        memo: String::new(),
        currency: String::new(),
        side: String::new(),
        amount: String::new(),
        amounts: total,
        source_row: 0,
    };
    grand_total.write(&mut writer)?;
    writer.flush()?;
    Ok(())
}
