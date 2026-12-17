use crate::{
    contabilidad::importes::{cents, money},
    contabilidad::{balance_comprobacion, comprobantes},
    vouchers::{column, deleted, journal_row_is_deleted},
};
use std::{
    collections::{BTreeMap, HashMap},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

const HEADERS: [&str; 20] = [
    "record_type",
    "parity",
    "currency",
    "month_start",
    "month_end",
    "statement",
    "selection_mode",
    "period_mode",
    "chart_type",
    "scale",
    "title",
    "x_title",
    "y_title",
    "period",
    "series_code",
    "series_name",
    "invert",
    "value",
    "bar",
    "trend",
];

#[derive(Clone, Copy)]
pub struct Selection<'a> {
    pub start_month: &'a str,
    pub end_month: &'a str,
    pub currency: &'a str,
    pub statement: &'a str,
    pub selection_mode: &'a str,
    pub period_mode: &'a str,
    pub chart_type: &'a str,
    pub scale: &'a str,
    pub title: &'a str,
    pub x_title: &'a str,
    pub y_title: &'a str,
}

#[derive(Clone, Copy, PartialEq)]
enum Statement {
    Balance,
    Function,
    Nature,
}

impl Statement {
    fn parse(value: &str) -> Result<Self, Box<dyn Error>> {
        match value {
            "balance" => Ok(Self::Balance),
            "function" => Ok(Self::Function),
            "nature" => Ok(Self::Nature),
            _ => Err("statement must be balance, function, or nature".into()),
        }
    }

    fn table(self) -> &'static str {
        match self {
            Self::Balance => "10",
            Self::Function => "11",
            Self::Nature => "13",
        }
    }

    fn format_column(self) -> &'static str {
        match self {
            Self::Balance => "balance_sheet_format",
            Self::Function => "income_function_format",
            Self::Nature => "income_nature_format",
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum PeriodMode {
    Annual,
    Monthly,
    Daily,
}

impl PeriodMode {
    fn parse(value: &str) -> Result<Self, Box<dyn Error>> {
        match value {
            "annual" => Ok(Self::Annual),
            "monthly" => Ok(Self::Monthly),
            "daily" => Ok(Self::Daily),
            _ => Err("period mode must be annual, monthly, or daily".into()),
        }
    }
}

struct Account {
    name: String,
    kind: String,
    format_code: String,
}

struct Series {
    code: String,
    name: String,
    invert: bool,
}

struct Bucket {
    label: String,
    end_date: String,
}

pub fn emitir(
    periods: &Path,
    states: &Path,
    journal: &Path,
    accounts: &Path,
    rates: &Path,
    formats: &Path,
    selections: &Path,
    selection: Selection<'_>,
    cost_centers: Option<&Path>,
    annexes: Option<&Path>,
    document_types: Option<&Path>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let statement = Statement::parse(selection.statement)?;
    let period_mode = PeriodMode::parse(selection.period_mode)?;
    validate_selection(selection, statement, period_mode)?;

    balance_comprobacion::emitir(
        periods,
        states,
        journal,
        accounts,
        rates,
        selection.end_month,
        balance_comprobacion::Filters {
            currency: Some(selection.currency),
            ..balance_comprobacion::Filters::default()
        },
        cost_centers,
        annexes,
        document_types,
        std::io::sink(),
    )?;

    let buckets = make_buckets(selection.start_month, selection.end_month, period_mode)?;
    let accounts = load_accounts(&fs::read(accounts)?, statement)?;
    let series = load_series(
        selections,
        formats,
        &accounts,
        statement,
        selection.selection_mode,
    )?;
    let points = accumulate(
        journal,
        &accounts,
        &series,
        &buckets,
        statement,
        period_mode,
        selection,
    )?;
    write_report(series, points, &buckets, selection, out)
}

fn validate_selection(
    selection: Selection<'_>,
    statement: Statement,
    period_mode: PeriodMode,
) -> Result<(), Box<dyn Error>> {
    validate_month(selection.start_month)?;
    validate_month(selection.end_month)?;
    if selection.start_month > selection.end_month {
        return Err("month range start must not be greater than end".into());
    }
    if !matches!(selection.currency, "MN" | "US") {
        return Err("currency must be MN or US".into());
    }
    if !matches!(selection.selection_mode, "account" | "rubric") {
        return Err("selection mode must be account or rubric".into());
    }
    validate_chart_type(selection.chart_type)?;
    if !matches!(selection.scale, "none" | "thousands") {
        return Err("scale must be none or thousands".into());
    }
    if period_mode == PeriodMode::Daily && statement != Statement::Balance {
        return Err("daily periods are supported only for the balance statement".into());
    }
    Ok(())
}

fn validate_chart_type(value: &str) -> Result<(), Box<dyn Error>> {
    match value {
        "bar-3d"
        | "bar-2d"
        | "line-3d"
        | "line-2d"
        | "area-3d"
        | "area-2d"
        | "step-3d"
        | "step-2d"
        | "combination-3d"
        | "combination-2d"
        | "pie-2d"
        | "xy-2d"
        | "line"
        | "bar"
        | "pie" => Ok(()),
        _ => Err("chart type must be bar-3d, bar-2d, line-3d, line-2d, area-3d, area-2d, step-3d, step-2d, combination-3d, combination-2d, pie-2d, or xy-2d (aliases: line, bar, pie)".into()),
    }
}

fn load_accounts(
    data: &[u8],
    statement: Statement,
) -> Result<BTreeMap<String, Account>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let code = column(&headers, "code")?;
    let name = column(&headers, "name")?;
    let kind = column(&headers, "type")?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let format = headers
        .iter()
        .position(|header| header == statement.format_column());
    let mut accounts = BTreeMap::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        if row.len() != headers.len() {
            return Err(format!("chart row {} has the wrong number of columns", index + 2).into());
        }
        if let Some(deleted_column) = deleted_column
            && deleted(&row[deleted_column])?
        {
            continue;
        }
        let code = row[code].trim().to_owned();
        if code.is_empty() {
            return Err(format!("chart row {} has an empty account code", index + 2).into());
        }
        let account = Account {
            name: row[name].trim().to_owned(),
            kind: row[kind].trim().to_owned(),
            format_code: format
                .and_then(|column| row.get(column))
                .unwrap_or_default()
                .trim()
                .to_owned(),
        };
        if accounts.insert(code.clone(), account).is_some() {
            return Err(format!("duplicate account {code}").into());
        }
    }
    Ok(accounts)
}

fn load_series(
    path: &Path,
    formats_path: &Path,
    accounts: &BTreeMap<String, Account>,
    statement: Statement,
    selection_mode: &str,
) -> Result<Vec<Series>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let code = column(&headers, "code")?;
    let invert = column(&headers, "invert")?;
    let mut selected = Vec::new();
    let mut seen = HashMap::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        if row.len() != headers.len() {
            return Err(format!(
                "selection row {} has the wrong number of columns",
                index + 2
            )
            .into());
        }
        let code = row[code].trim();
        if code.is_empty() {
            return Err(format!("selection row {} has an empty code", index + 2).into());
        }
        let inverted = match row[invert].trim() {
            "S" => true,
            "N" => false,
            _ => return Err(format!("selection row {} invert must be S or N", index + 2).into()),
        };
        if seen.insert(code.to_owned(), ()).is_some() {
            return Err(format!("duplicate selected code {code}").into());
        }
        let name = if selection_mode == "account" {
            let account = accounts
                .get(code)
                .ok_or_else(|| format!("selected account {code} is missing from the chart"))?;
            if !eligible_account(code, account, statement) {
                return Err(format!("account {code} is not eligible for this statement").into());
            }
            account.name.clone()
        } else {
            format_name(formats_path, statement.table(), code)?
        };
        selected.push(Series {
            code: code.to_owned(),
            name,
            invert: inverted,
        });
    }
    if selected.is_empty() || selected.len() > 6 {
        return Err("select between one and six accounts or rubrics".into());
    }
    Ok(selected)
}

fn format_name(
    path: &Path,
    table_code: &str,
    selected_code: &str,
) -> Result<String, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let table = column(&headers, "table")?;
    let code = column(&headers, "code")?;
    let name = column(&headers, "name")?;
    let mut found = None;
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        if row.len() != headers.len() {
            return Err(format!("format row {} has the wrong number of columns", index + 2).into());
        }
        if row[table].trim() == table_code && row[code].trim() == selected_code {
            if found.is_some() {
                return Err(format!("duplicate Table {table_code} rubric {selected_code}").into());
            }
            let format_name = row[name].trim();
            if format_name.is_empty() {
                return Err(
                    format!("Table {table_code} rubric {selected_code} has no name").into(),
                );
            }
            found = Some(format_name.to_owned());
        }
    }
    found.ok_or_else(|| format!("Table {table_code} rubric {selected_code} is missing").into())
}

fn eligible_account(code: &str, account: &Account, statement: Statement) -> bool {
    match statement {
        Statement::Balance => matches!(account.kind.as_str(), "A" | "P"),
        Statement::Function => account.kind == "G",
        Statement::Nature => code
            .as_bytes()
            .first()
            .is_some_and(|digit| (b'6'..=b'9').contains(digit)),
    }
}

fn account_series_index(
    account_code: &str,
    account: &Account,
    statement: Statement,
    series_index: &HashMap<String, usize>,
    selection_mode: &str,
) -> Option<usize> {
    if !eligible_account(account_code, account, statement) {
        return None;
    }
    let code = if selection_mode == "account" {
        account_code
    } else {
        &account.format_code
    };
    series_index.get(code).copied()
}

fn accumulate(
    journal: &Path,
    accounts: &BTreeMap<String, Account>,
    series: &[Series],
    buckets: &[Bucket],
    statement: Statement,
    period_mode: PeriodMode,
    selection: Selection<'_>,
) -> Result<Vec<Vec<i128>>, Box<dyn Error>> {
    let index_by_code = series
        .iter()
        .enumerate()
        .map(|(index, item)| (item.code.clone(), index))
        .collect::<HashMap<_, _>>();
    let bucket_index = buckets
        .iter()
        .enumerate()
        .map(|(index, bucket)| (bucket.label.clone(), index))
        .collect::<HashMap<_, _>>();
    let start_date = format!("{}-01", selection.start_month);
    let end_date = buckets
        .last()
        .ok_or("period selection is empty")?
        .end_date
        .clone();
    let mut reader = csv::Reader::from_path(journal)?;
    let headers = reader.headers()?.clone();
    let date = column(&headers, "date")?;
    let subjournal = column(&headers, "subjournal")?;
    let currency = column(&headers, "currency")?;
    let account_code = column(&headers, "account")?;
    let side = column(&headers, "side")?;
    let amount = column(&headers, "amount")?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let mut balances = BTreeMap::<(String, usize), i128>::new();
    let mut movements = BTreeMap::<(usize, usize), i128>::new();

    for (index, row) in reader.records().enumerate() {
        let row = row?;
        if row.len() != headers.len() {
            return Err(
                format!("journal row {} has the wrong number of columns", index + 2).into(),
            );
        }
        if journal_row_is_deleted(&row, deleted_column, index + 2)? {
            continue;
        }
        let date_value = row[date].trim();
        if !comprobantes::valid_date(date_value) {
            return Err(format!("journal row {} has an invalid date", index + 2).into());
        }
        if date_value > end_date.as_str() || row[currency].trim() != selection.currency {
            continue;
        }
        let code = row[account_code].trim();
        let account = accounts
            .get(code)
            .ok_or_else(|| format!("journal row {} uses unknown account {code}", index + 2))?;
        let Some(series) = account_series_index(
            code,
            account,
            statement,
            &index_by_code,
            selection.selection_mode,
        ) else {
            continue;
        };
        if statement != Statement::Balance
            && row[subjournal].trim() == "00"
            && date_value.ends_with("-01")
        {
            continue;
        }

        let amount = cents(row[amount].trim())
            .map_err(|error| format!("journal row {}: {error}", index + 2))?;
        let signed = match row[side].trim() {
            "D" | "+" => amount,
            "H" | "-" => amount.checked_neg().ok_or("movement overflow")?,
            _ => return Err(format!("journal row {} has an invalid side", index + 2).into()),
        };

        if statement == Statement::Balance {
            add_amount(&mut balances, (date_value.to_owned(), series), signed)?;
            continue;
        }
        if date_value < start_date.as_str() {
            continue;
        }
        let label = period_label(date_value, period_mode);
        let Some(bucket) = bucket_index.get(&label).copied() else {
            continue;
        };
        add_amount(&mut movements, (bucket, series), signed)?;
    }

    let mut points = vec![vec![0; buckets.len()]; series.len()];
    if statement == Statement::Balance {
        let mut movements = balances.into_iter().peekable();
        let mut running = vec![0_i128; series.len()];
        for (bucket_index, bucket) in buckets.iter().enumerate() {
            while movements
                .peek()
                .is_some_and(|((date, _), _)| date <= &bucket.end_date)
            {
                let ((_, series_index), amount) = movements.next().expect("peeked movement");
                running[series_index] = running[series_index]
                    .checked_add(amount)
                    .ok_or("balance total overflow")?;
            }
            points
                .iter_mut()
                .enumerate()
                .for_each(|(series_index, row)| row[bucket_index] = running[series_index]);
        }
    } else {
        for ((bucket, series), amount) in movements {
            points[series][bucket] = amount;
        }
    }
    for (series_index, item) in series.iter().enumerate() {
        if item.invert {
            for amount in &mut points[series_index] {
                *amount = amount.checked_neg().ok_or("inverted value overflow")?;
            }
        }
    }
    Ok(points)
}

fn add_amount<K: Ord>(
    amounts: &mut BTreeMap<K, i128>,
    key: K,
    amount: i128,
) -> Result<(), Box<dyn Error>> {
    let total = amounts.entry(key).or_default();
    *total = total.checked_add(amount).ok_or("amount total overflow")?;
    Ok(())
}

fn write_report(
    series: Vec<Series>,
    points: Vec<Vec<i128>>,
    buckets: &[Bucket],
    selection: Selection<'_>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(HEADERS)?;
    writer.write_record([
        "criteria",
        "partial",
        selection.currency,
        selection.start_month,
        selection.end_month,
        selection.statement,
        selection.selection_mode,
        selection.period_mode,
        selection.chart_type,
        selection.scale,
        selection.title,
        selection.x_title,
        selection.y_title,
        "",
        "",
        "",
        "",
        "",
        "",
        "",
    ])?;

    let mut max_abs = 0.0_f64;
    for row in &points {
        for amount in row {
            max_abs = max_abs.max(amount.unsigned_abs() as f64);
        }
    }
    let trends = points
        .iter()
        .map(|values| trend(values))
        .collect::<Vec<_>>();
    for (index, item) in series.iter().enumerate() {
        writer.write_record([
            "series",
            "partial",
            selection.currency,
            selection.start_month,
            selection.end_month,
            selection.statement,
            selection.selection_mode,
            selection.period_mode,
            selection.chart_type,
            selection.scale,
            selection.title,
            selection.x_title,
            selection.y_title,
            "",
            &item.code,
            &item.name,
            if item.invert { "S" } else { "N" },
            "",
            "",
            &trends[index],
        ])?;
    }
    for (bucket_index, bucket) in buckets.iter().enumerate() {
        for (series_index, item) in series.iter().enumerate() {
            let amount = points[series_index][bucket_index];
            writer.write_record([
                "point",
                "partial",
                selection.currency,
                selection.start_month,
                selection.end_month,
                selection.statement,
                selection.selection_mode,
                selection.period_mode,
                selection.chart_type,
                selection.scale,
                selection.title,
                selection.x_title,
                selection.y_title,
                &bucket.label,
                &item.code,
                &item.name,
                if item.invert { "S" } else { "N" },
                &format_value(amount, selection.scale)?,
                &bar(amount, max_abs),
                "",
            ])?;
        }
    }
    writer.flush()?;
    Ok(())
}

fn format_value(amount: i128, scale: &str) -> Result<String, Box<dyn Error>> {
    if scale == "none" {
        return Ok(money(amount));
    }
    let negative = amount < 0;
    let absolute = amount.checked_abs().ok_or("scaled value overflow")?;
    let whole = absolute / 100_000;
    let fraction = absolute % 100_000;
    Ok(format!(
        "{}{whole}.{fraction:05}",
        if negative { "-" } else { "" }
    ))
}

fn bar(amount: i128, maximum: f64) -> String {
    if amount == 0 || maximum == 0.0 {
        return String::new();
    }
    let width = ((amount.unsigned_abs() as f64 / maximum) * 32.0).round() as usize;
    let glyph = if amount < 0 { '░' } else { '█' };
    std::iter::repeat_n(glyph, width.max(1)).collect()
}

fn trend(values: &[i128]) -> String {
    const LEVELS: [char; 8] = ['▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'];
    if values.is_empty() {
        return String::new();
    }
    let minimum = values.iter().min().copied().unwrap_or_default() as f64;
    let maximum = values.iter().max().copied().unwrap_or_default() as f64;
    if minimum == maximum {
        return std::iter::repeat_n(LEVELS[4], values.len()).collect();
    }
    values
        .iter()
        .map(|value| {
            let fraction = (*value as f64 - minimum) / (maximum - minimum);
            LEVELS[(fraction * (LEVELS.len() - 1) as f64).round() as usize]
        })
        .collect()
}

fn make_buckets(
    start_month: &str,
    end_month: &str,
    period_mode: PeriodMode,
) -> Result<Vec<Bucket>, Box<dyn Error>> {
    let months = months_between(start_month, end_month)?;
    match period_mode {
        PeriodMode::Monthly => Ok(months
            .iter()
            .map(|month| Bucket {
                label: month.clone(),
                end_date: last_day(month),
            })
            .collect()),
        PeriodMode::Annual => {
            let mut annual = BTreeMap::new();
            for month in months {
                annual.insert(month[..4].to_owned(), last_day(&month));
            }
            Ok(annual
                .into_iter()
                .map(|(label, end_date)| Bucket { label, end_date })
                .collect())
        }
        PeriodMode::Daily => {
            let mut current = format!("{start_month}-01");
            let last = last_day(end_month);
            let mut buckets = Vec::new();
            while current <= last {
                buckets.push(Bucket {
                    label: current.clone(),
                    end_date: current.clone(),
                });
                if current == last {
                    break;
                }
                current = next_day(&current)?;
            }
            Ok(buckets)
        }
    }
}

fn months_between(start: &str, end: &str) -> Result<Vec<String>, Box<dyn Error>> {
    validate_month(start)?;
    validate_month(end)?;
    if start > end {
        return Err("month range start must not be greater than end".into());
    }
    let mut year = start[..4].parse::<u16>()?;
    let mut month = start[5..].parse::<u8>()?;
    let end_year = end[..4].parse::<u16>()?;
    let end_month = end[5..].parse::<u8>()?;
    let mut months = Vec::new();
    loop {
        months.push(format!("{year:04}-{month:02}"));
        if year == end_year && month == end_month {
            break;
        }
        if month == 12 {
            year = year.checked_add(1).ok_or("accounting year overflow")?;
            month = 1;
        } else {
            month += 1;
        }
    }
    Ok(months)
}

fn validate_month(month: &str) -> Result<(), Box<dyn Error>> {
    let bytes = month.as_bytes();
    if bytes.len() != 7
        || bytes[4] != b'-'
        || !bytes[..4].iter().all(u8::is_ascii_digit)
        || !bytes[5..].iter().all(u8::is_ascii_digit)
        || &bytes[..4] == b"0000"
        || !(1..=12).contains(&month[5..].parse::<u8>()?)
    {
        return Err(format!("invalid month {month}; expected YYYY-MM").into());
    }
    Ok(())
}

fn period_label(date: &str, period_mode: PeriodMode) -> String {
    match period_mode {
        PeriodMode::Annual => date[..4].to_owned(),
        PeriodMode::Monthly => date[..7].to_owned(),
        PeriodMode::Daily => date.to_owned(),
    }
}

fn last_day(month: &str) -> String {
    let year = month[..4].parse::<u32>().expect("validated year");
    let month_number = month[5..].parse::<u32>().expect("validated month");
    format!("{month}-{:02}", days_in_month(year, month_number))
}

fn days_in_month(year: u32, month: u32) -> u32 {
    match month {
        2 if year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400)) => {
            29
        }
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

fn next_day(date: &str) -> Result<String, Box<dyn Error>> {
    if !comprobantes::valid_date(date) {
        return Err(format!("invalid date {date}").into());
    }
    let year = date[..4].parse::<u32>()?;
    let month = date[5..7].parse::<u32>()?;
    let day = date[8..].parse::<u32>()?;
    if day < days_in_month(year, month) {
        return Ok(format!("{year:04}-{month:02}-{:02}", day + 1));
    }
    if month < 12 {
        return Ok(format!("{year:04}-{:02}-01", month + 1));
    }
    let year = year.checked_add(1).ok_or("accounting year overflow")?;
    Ok(format!("{year:04}-01-01"))
}
