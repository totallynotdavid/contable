use crate::contabilidad::importes::{cents, money};
use crate::vouchers::column;
use csv::{ReaderBuilder, StringRecord, Writer};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    error::Error,
    io::Write,
    path::{Path, PathBuf},
};

#[derive(Clone)]
struct Account {
    name: String,
    kind: String,
}

#[derive(Clone, Copy, Default)]
struct Balance {
    opening: i128,
    debit: i128,
    credit: i128,
}

#[derive(Clone, Copy)]
struct Period {
    year: u16,
    month: u8,
}

pub struct ClosingInput {
    pub year: u16,
    pub headers: PathBuf,
    pub details: PathBuf,
}

impl Period {
    fn parse(value: &str) -> Result<Self, Box<dyn Error>> {
        let bytes = value.as_bytes();
        if bytes.len() != 7
            || bytes[4] != b'-'
            || !bytes[..4].iter().all(u8::is_ascii_digit)
            || !bytes[5..].iter().all(u8::is_ascii_digit)
        {
            return Err("periods must use YYYY-MM".into());
        }
        let year = value[..4].parse::<u16>()?;
        let month = value[5..].parse::<u8>()?;
        if !(1..=12).contains(&month) {
            return Err("period month must be between 01 and 12".into());
        }
        Ok(Self { year, month })
    }

    fn label(self) -> String {
        format!("{:04}-{:02}", self.year, self.month)
    }

    fn key(self) -> String {
        format!("{:04}{:02}", self.year, self.month)
    }
}

pub fn emitir(
    chart_path: &Path,
    balance_paths: &[PathBuf],
    closing_inputs: &[ClosingInput],
    initial: &str,
    final_period: &str,
    currency: &str,
    account_from: &str,
    account_to: &str,
    include_opening: bool,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let initial = Period::parse(initial)?;
    let final_period = Period::parse(final_period)?;
    if final_period.year < initial.year
        || (final_period.year == initial.year && final_period.month < initial.month)
    {
        return Err("initial period must not be after final period".into());
    }
    if final_period.year - initial.year > 2 {
        return Err("CTBALH11 accepts a maximum range of three calendar years".into());
    }
    if !matches!(currency, "MN" | "US") {
        return Err("currency must be MN or US".into());
    }
    if balance_paths.is_empty() {
        return Err("at least one CTBALH CSV is required".into());
    }

    let accounts = load_accounts(chart_path)?;
    let (account_from, account_to) = if account_from == "-" || account_to == "-" {
        let active_accounts = accounts
            .iter()
            .filter(|(_, account)| account.kind != "X")
            .map(|(code, _)| code)
            .filter(|code| code.bytes().all(|byte| byte.is_ascii_digit()))
            .collect::<Vec<_>>();
        let first = active_accounts
            .first()
            .ok_or("CTPLAN has no numeric posting accounts")?;
        let last = active_accounts.last().expect("first implies last");
        ((*first).clone(), (*last).clone())
    } else {
        (account_from.to_owned(), account_to.to_owned())
    };
    validate_account_code(&account_from)?;
    validate_account_code(&account_to)?;
    if account_from > account_to {
        return Err("initial account must be on or before final account".into());
    }
    for selected in [&account_from, &account_to] {
        match accounts.get(selected) {
            Some(account) if account.kind != "X" => {}
            Some(_) => return Err(format!("account {selected} must be a posting account").into()),
            None => return Err(format!("account {selected} does not exist in CTPLAN").into()),
        }
    }
    let (account_codes, balances) = load_balances(
        balance_paths,
        initial,
        final_period,
        currency,
        &account_from,
        &account_to,
    )?;
    if account_codes.is_empty() {
        return Err("CTBALH has no accounts in the selected range".into());
    }

    let closing = load_closing_nets(
        closing_inputs,
        initial,
        final_period,
        &account_from,
        &account_to,
    )?;
    let closing_years = closing_inputs
        .iter()
        .map(|input| input.year)
        .collect::<BTreeSet<_>>()
        .into_iter()
        .map(|year| year.to_string())
        .collect::<Vec<_>>()
        .join(";");
    write_workpaper(
        out,
        &account_codes,
        &accounts,
        &balances,
        initial,
        final_period,
        currency,
        &account_from,
        &account_to,
        include_opening,
        &closing,
        &closing_years,
    )
}

fn validate_account_code(value: &str) -> Result<(), Box<dyn Error>> {
    if value.is_empty() || !value.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err("account range endpoints must contain digits only".into());
    }
    Ok(())
}

fn load_accounts(path: &Path) -> Result<BTreeMap<String, Account>, Box<dyn Error>> {
    let mut reader = ReaderBuilder::new().from_path(path)?;
    let headers = reader.headers()?.clone();
    let code = column(&headers, "PCUENTA")?;
    let name = column(&headers, "PDESCRI")?;
    let kind = column(&headers, "PVTIPCTA")?;
    let deleted = headers.iter().position(|header| header == "_deleted");
    let mut accounts = BTreeMap::new();
    for (index, record) in reader.records().enumerate() {
        let row = record?;
        validate_width(&row, headers.len(), "CTPLAN", index + 2)?;
        if deleted.is_some_and(|column| is_deleted(&row, column)) {
            continue;
        }
        let account = text(&row, code);
        if account.is_empty() {
            continue;
        }
        if accounts
            .insert(
                account.clone(),
                Account {
                    name: text(&row, name),
                    kind: text(&row, kind),
                },
            )
            .is_some()
        {
            return Err(format!("CTPLAN repeats account {account}").into());
        }
    }
    Ok(accounts)
}

fn load_balances(
    paths: &[PathBuf],
    initial: Period,
    final_period: Period,
    currency: &str,
    account_from: &str,
    account_to: &str,
) -> Result<(BTreeSet<String>, BTreeMap<(String, String), Balance>), Box<dyn Error>> {
    let mut accounts = BTreeSet::new();
    let mut balances = BTreeMap::new();
    for path in paths {
        let mut reader = ReaderBuilder::new().from_path(path)?;
        let headers = reader.headers()?.clone();
        let account = column(&headers, "BCUENTA")?;
        let period = column(&headers, "BFECPRO2")?;
        let deleted = headers.iter().position(|header| header == "_deleted");
        let (opening, debit, credit) = match currency {
            "MN" => (
                column(&headers, "BMNSALI")?,
                column(&headers, "BMNDEBE")?,
                column(&headers, "BMNHABER")?,
            ),
            "US" => (
                column(&headers, "BUSSALI")?,
                column(&headers, "BUSDEBE")?,
                column(&headers, "BUSHABER")?,
            ),
            _ => unreachable!("currency was validated"),
        };

        for (index, record) in reader.records().enumerate() {
            let row = record?;
            let row_number = index + 2;
            validate_width(&row, headers.len(), "CTBALH", row_number)?;
            if deleted.is_some_and(|column| is_deleted(&row, column)) {
                continue;
            }
            let code = text(&row, account);
            if code.is_empty() || code.as_str() < account_from || code.as_str() > account_to {
                continue;
            }
            let period = parse_balance_period(&row[period])
                .map_err(|error| format!("CTBALH row {row_number}: {error}"))?;
            if period.year < initial.year || period.year > final_period.year {
                continue;
            }
            accounts.insert(code.clone());
            let key_period = period.key();
            let value = Balance {
                opening: parse_amount(&row, opening)?,
                debit: parse_amount(&row, debit)?,
                credit: parse_amount(&row, credit)?,
            };
            if balances
                .insert((code.clone(), key_period.clone()), value)
                .is_some()
            {
                return Err(format!("CTBALH repeats account {code} in period {key_period}").into());
            }
        }
    }
    Ok((accounts, balances))
}

fn load_closing_nets(
    inputs: &[ClosingInput],
    initial: Period,
    final_period: Period,
    account_from: &str,
    account_to: &str,
) -> Result<BTreeMap<(u16, String), i128>, Box<dyn Error>> {
    let mut years = BTreeSet::new();
    let mut nets = BTreeMap::new();
    for input in inputs {
        if input.year < initial.year || input.year > final_period.year {
            return Err(format!(
                "closing input year {} is outside the selected range",
                input.year
            )
            .into());
        }
        if !years.insert(input.year) {
            return Err(format!("closing input repeats year {}", input.year).into());
        }
        for (account, net) in load_year_closing_nets(input)? {
            if account.as_str() >= account_from && account.as_str() <= account_to {
                nets.insert((input.year, account), net);
            }
        }
    }
    Ok(nets)
}

fn load_year_closing_nets(input: &ClosingInput) -> Result<BTreeMap<String, i128>, Box<dyn Error>> {
    let mut headers_reader = ReaderBuilder::new().from_path(&input.headers)?;
    let header_columns = headers_reader.headers()?.clone();
    let subjournal = column(&header_columns, "CSUBDIA")?;
    let voucher = column(&header_columns, "CCOMPRO")?;
    let status = column(&header_columns, "CSITUA")?;
    let deleted = header_columns
        .iter()
        .position(|header| header == "_deleted");
    let mut finalized_headers: HashMap<(String, String), usize> = HashMap::new();
    let mut has_closing_voucher = false;
    for (index, record) in headers_reader.records().enumerate() {
        let row = record?;
        let row_number = index + 2;
        validate_width(&row, header_columns.len(), "CTCOMC", row_number)?;
        if deleted.is_some_and(|column| is_deleted(&row, column)) {
            continue;
        }
        let row_subjournal = text(&row, subjournal);
        let row_voucher = text(&row, voucher);
        let row_status = text(&row, status);
        if row_status == "F" {
            *finalized_headers
                .entry((row_subjournal.clone(), row_voucher.clone()))
                .or_default() += 1;
        }
        if row_subjournal.starts_with("99") && row_status == "F" && row_voucher.starts_with("12") {
            has_closing_voucher = true;
        }
    }
    if !has_closing_voucher {
        return Ok(BTreeMap::new());
    }

    let mut details_reader = ReaderBuilder::new().from_path(&input.details)?;
    let detail_columns = details_reader.headers()?.clone();
    let detail_subjournal = column(&detail_columns, "DSUBDIA")?;
    let detail_voucher = column(&detail_columns, "DCOMPRO")?;
    let detail_account = column(&detail_columns, "DCUENTA")?;
    let detail_side = column(&detail_columns, "DDH")?;
    let detail_amount = column(&detail_columns, "DMNIMPOR")?;
    let deleted = detail_columns
        .iter()
        .position(|header| header == "_deleted");
    let mut nets = BTreeMap::new();
    for (index, record) in details_reader.records().enumerate() {
        let row = record?;
        let row_number = index + 2;
        validate_width(&row, detail_columns.len(), "CTCOMD", row_number)?;
        if deleted.is_some_and(|column| is_deleted(&row, column)) {
            continue;
        }
        let row_subjournal = text(&row, detail_subjournal);
        let row_voucher = text(&row, detail_voucher);
        let account = text(&row, detail_account);
        if row_subjournal.starts_with("99") || !row_voucher.starts_with("12") || account.is_empty()
        {
            continue;
        }
        let matches = finalized_headers
            .get(&(row_subjournal, row_voucher))
            .copied()
            .unwrap_or_default();
        if matches == 0 {
            continue;
        }
        let amount = parse_amount(&row, detail_amount)?;
        let signed = if text(&row, detail_side) == "D" {
            amount
        } else {
            amount
                .checked_neg()
                .ok_or("CTBALH11 closing amount overflow")?
        };
        let target = nets.entry(account).or_insert(0i128);
        *target = target
            .checked_add(
                signed
                    .checked_mul(matches as i128)
                    .ok_or("CTBALH11 closing amount overflow")?,
            )
            .ok_or("CTBALH11 closing amount overflow")?;
    }
    Ok(nets)
}

fn parse_balance_period(value: &str) -> Result<Period, &'static str> {
    let value = value.trim();
    let normalized = value.replace('-', "");
    let bytes = normalized.as_bytes();
    if bytes.len() != 6 || !bytes.iter().all(u8::is_ascii_digit) {
        return Err("BFECPRO2 must use YYYYMM");
    }
    let year = normalized[..4]
        .parse::<u16>()
        .map_err(|_| "invalid BFECPRO2 year")?;
    let month = normalized[4..]
        .parse::<u8>()
        .map_err(|_| "invalid BFECPRO2 month")?;
    if !(1..=12).contains(&month) {
        return Err("BFECPRO2 month must be between 01 and 12");
    }
    Ok(Period { year, month })
}

fn parse_amount(row: &StringRecord, index: usize) -> Result<i128, Box<dyn Error>> {
    let value = text(row, index);
    if value.is_empty() {
        return Ok(0);
    }
    Ok(cents(&value)?)
}

fn write_workpaper(
    out: impl Write,
    account_codes: &BTreeSet<String>,
    accounts: &BTreeMap<String, Account>,
    balances: &BTreeMap<(String, String), Balance>,
    initial: Period,
    final_period: Period,
    currency: &str,
    account_from: &str,
    account_to: &str,
    include_opening: bool,
    closing_nets: &BTreeMap<(u16, String), i128>,
    closing_years: &str,
) -> Result<(), Box<dyn Error>> {
    let mut writer = Writer::from_writer(out);
    writer.write_record([
        "record_type",
        "parity",
        "initial_period",
        "final_period",
        "currency",
        "include_opening",
        "closing_input_years",
        "account_from",
        "account_to",
        "period",
        "account",
        "account_name",
        "opening_balance",
        "debit",
        "credit",
        "net",
    ])?;
    writer.write_record(vec![
        "meta".to_owned(),
        "partial".to_owned(),
        initial.label(),
        final_period.label(),
        currency.to_owned(),
        include_opening.to_string(),
        closing_years.to_owned(),
        account_from.to_owned(),
        account_to.to_owned(),
        String::new(),
        String::new(),
        String::new(),
        String::new(),
        String::new(),
        String::new(),
        String::new(),
    ])?;

    for period in selected_periods(initial, final_period) {
        let mut total_debit = 0i128;
        let mut total_credit = 0i128;
        let mut total_opening = 0i128;
        let mut total_net = 0i128;
        for code in account_codes {
            let value = balances
                .get(&(code.clone(), period.key()))
                .copied()
                .unwrap_or_default();
            let opening_month = if period.year == initial.year {
                initial.month
            } else {
                1
            };
            let show_opening = include_opening && period.month == opening_month;
            let opening = if show_opening {
                balances
                    .get(&(code.clone(), format!("{:04}01", period.year)))
                    .map(|balance| balance.opening)
                    .unwrap_or_default()
            } else {
                0
            };
            let name = accounts
                .get(code)
                .map(|account| account.name.as_str())
                .unwrap_or("");
            let net = if period.month == 12 {
                closing_nets
                    .get(&(period.year, code.clone()))
                    .copied()
                    .unwrap_or(
                        value
                            .debit
                            .checked_sub(value.credit)
                            .ok_or("CTBALH net amount overflow")?,
                    )
            } else {
                value
                    .debit
                    .checked_sub(value.credit)
                    .ok_or("CTBALH net amount overflow")?
            };
            total_opening = total_opening
                .checked_add(opening)
                .ok_or("CTBALH opening total overflow")?;
            total_debit = total_debit
                .checked_add(value.debit)
                .ok_or("CTBALH debit total overflow")?;
            total_credit = total_credit
                .checked_add(value.credit)
                .ok_or("CTBALH credit total overflow")?;
            total_net = total_net
                .checked_add(net)
                .ok_or("CTBALH net total overflow")?;
            writer.write_record(vec![
                "detail".to_owned(),
                "partial".to_owned(),
                initial.label(),
                final_period.label(),
                currency.to_owned(),
                include_opening.to_string(),
                closing_years.to_owned(),
                account_from.to_owned(),
                account_to.to_owned(),
                period.label(),
                code.clone(),
                name.to_owned(),
                if show_opening {
                    money(opening)
                } else {
                    String::new()
                },
                money(value.debit),
                money(value.credit),
                money(net),
            ])?;
        }
        writer.write_record(vec![
            "total".to_owned(),
            "partial".to_owned(),
            initial.label(),
            final_period.label(),
            currency.to_owned(),
            include_opening.to_string(),
            closing_years.to_owned(),
            account_from.to_owned(),
            account_to.to_owned(),
            period.label(),
            String::new(),
            "Totales".to_owned(),
            if include_opening
                && period.month
                    == if period.year == initial.year {
                        initial.month
                    } else {
                        1
                    }
            {
                money(total_opening)
            } else {
                String::new()
            },
            money(total_debit),
            money(total_credit),
            money(total_net),
        ])?;
    }
    writer.flush()?;
    Ok(())
}

fn selected_periods(initial: Period, final_period: Period) -> Vec<Period> {
    let mut periods = Vec::new();
    for year in initial.year..=final_period.year {
        let first_month = if year == initial.year {
            initial.month
        } else {
            1
        };
        let last_month = if year == final_period.year {
            final_period.month
        } else {
            12
        };
        for month in first_month..=last_month {
            periods.push(Period { year, month });
        }
    }
    periods
}

fn text(row: &StringRecord, index: usize) -> String {
    row[index].trim().to_owned()
}

fn is_deleted(row: &StringRecord, index: usize) -> bool {
    matches!(
        row[index].trim().to_ascii_lowercase().as_str(),
        "true" | "1" | "y" | "yes"
    )
}

fn validate_width(
    row: &StringRecord,
    expected: usize,
    table: &str,
    row_number: usize,
) -> Result<(), Box<dyn Error>> {
    if row.len() != expected {
        return Err(format!("{table} row {row_number} has the wrong number of columns").into());
    }
    Ok(())
}
