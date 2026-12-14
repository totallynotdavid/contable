use crate::{
    contabilidad::{comprobantes, plan_de_cuentas},
    vouchers::{cents, column, deleted, money},
};
use std::{
    collections::{BTreeMap, HashMap},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

const HEADERS: [&str; 13] = [
    "record_type",
    "parity",
    "month",
    "currency",
    "include_movements",
    "account",
    "account_name",
    "account_type",
    "level_marker",
    "opening_balance",
    "debit",
    "credit",
    "closing_balance",
];

#[derive(Clone, Copy, Default)]
struct Balance {
    opening: i128,
    debit: i128,
    credit: i128,
}

impl Balance {
    fn add(&mut self, other: Self) -> Result<(), Box<dyn Error>> {
        self.opening = self
            .opening
            .checked_add(other.opening)
            .ok_or("CTBALC01 opening balance overflow")?;
        self.debit = self
            .debit
            .checked_add(other.debit)
            .ok_or("CTBALC01 debit total overflow")?;
        self.credit = self
            .credit
            .checked_add(other.credit)
            .ok_or("CTBALC01 credit total overflow")?;
        Ok(())
    }

    fn closing(self) -> Result<i128, Box<dyn Error>> {
        self.opening
            .checked_add(self.debit)
            .and_then(|value| value.checked_sub(self.credit))
            .ok_or_else(|| "CTBALC01 closing balance overflow".into())
    }

    fn has_opening_or_closing(self) -> Result<bool, Box<dyn Error>> {
        Ok(self.opening != 0 || self.closing()? != 0)
    }

    fn has_any_amount(self) -> Result<bool, Box<dyn Error>> {
        Ok(self.has_opening_or_closing()? || self.debit != 0 || self.credit != 0)
    }
}

struct ReportRow {
    record_type: &'static str,
    account: String,
    name: String,
    kind: String,
    level_marker: String,
    balance: Balance,
}

pub fn emitir(
    journal: &Path,
    accounts: &Path,
    month: &str,
    currency: &str,
    include_movements: bool,
    balances: Option<&Path>,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate_selection(month, currency)?;
    let account_data = fs::read(accounts)?;
    let account_settings = plan_de_cuentas::load_account_settings(&account_data)?;
    let account_names = plan_de_cuentas::load_active_account_names(&account_data)?;
    let (all_accounts, annex_accounts) = if let Some(balances) = balances {
        if !include_movements {
            return Err("CTBALH input requires --incluir-movimientos".into());
        }
        let balance_data = fs::read(balances)?;
        (
            accumulate_balance_export(&balance_data, month, currency, &account_settings)?,
            BTreeMap::new(),
        )
    } else {
        let journal_data = fs::read(journal)?;
        accumulate(&journal_data, month, currency, &account_settings)?
    };

    let mut account_source = BTreeMap::<String, Balance>::new();
    if include_movements {
        for (account, balance) in &all_accounts {
            if balance.has_any_amount()? {
                account_source.insert(account.clone(), *balance);
            }
        }
    } else {
        for ((account, _, _), balance) in annex_accounts {
            if balance.has_opening_or_closing()? {
                account_source.entry(account).or_default().add(balance)?;
            }
        }
    }

    let total = sum_balances(account_source.values().copied())?;
    let mut rows = BTreeMap::<(String, &'static str), ReportRow>::new();
    for (account, balance) in &account_source {
        let visible = if include_movements {
            balance.has_any_amount()?
        } else {
            balance.has_opening_or_closing()?
        };
        if !visible {
            continue;
        }
        let settings = account_settings
            .get(account)
            .ok_or_else(|| format!("missing account settings for {account}"))?;
        rows.insert(
            (account.clone(), "account"),
            ReportRow {
                record_type: "account",
                account: account.clone(),
                name: account_names
                    .get(account)
                    .cloned()
                    .ok_or_else(|| format!("missing account name for {account}"))?,
                kind: settings.kind.clone(),
                level_marker: level_marker(&settings.balance_level),
                balance: *balance,
            },
        );
    }

    for (account, settings) in &account_settings {
        if settings.kind != "X" || account.is_empty() {
            continue;
        }
        let mut balance = Balance::default();
        let mut has_detail = false;
        for (detail_account, detail_balance) in &account_source {
            let Some(detail_settings) = account_settings.get(detail_account) else {
                continue;
            };
            if matches!(detail_settings.kind.as_str(), "A" | "P")
                && detail_account.starts_with(account)
            {
                balance.add(*detail_balance)?;
                has_detail = true;
            }
        }
        if !has_detail {
            continue;
        }
        let visible = if include_movements {
            balance.has_any_amount()?
        } else {
            balance.has_opening_or_closing()?
        };
        if !visible {
            continue;
        }
        rows.insert(
            (account.clone(), "title"),
            ReportRow {
                record_type: "title",
                account: account.clone(),
                name: account_names
                    .get(account)
                    .cloned()
                    .ok_or_else(|| format!("missing account name for {account}"))?,
                kind: settings.kind.clone(),
                level_marker: level_marker(&settings.balance_level),
                balance,
            },
        );
    }

    let total_visible = if include_movements {
        total.has_any_amount()?
    } else {
        total.has_opening_or_closing()?
    };
    if total_visible {
        rows.insert(
            ("X".to_owned(), "total"),
            ReportRow {
                record_type: "total",
                account: "X".to_owned(),
                name: "TOTAL".to_owned(),
                kind: String::new(),
                level_marker: String::new(),
                balance: total,
            },
        );
    }

    write_workpaper(&mut out, month, currency, include_movements, rows)
}

fn validate_selection(month: &str, currency: &str) -> Result<(), Box<dyn Error>> {
    if month.len() != 7
        || month.as_bytes().get(4) != Some(&b'-')
        || !comprobantes::valid_date(&format!("{month}-01"))
    {
        return Err("month must be a valid YYYY-MM value".into());
    }
    if !matches!(currency, "MN" | "US") {
        return Err("currency must be MN or US".into());
    }
    Ok(())
}

fn accumulate(
    journal_data: &[u8],
    month: &str,
    currency: &str,
    accounts: &HashMap<String, plan_de_cuentas::AccountSettings>,
) -> Result<
    (
        BTreeMap<String, Balance>,
        BTreeMap<(String, String, String), Balance>,
    ),
    Box<dyn Error>,
> {
    let mut reader = csv::Reader::from_reader(journal_data);
    let headers = reader.headers()?.clone();
    let date = column(&headers, "date")?;
    let account = column(&headers, "account")?;
    let side = column(&headers, "side")?;
    let source_currency = optional_column(&headers, "currency")?;
    let amount = optional_column(&headers, "amount")?;
    let mn_amount = optional_column(&headers, "mn_amount")?;
    let us_amount = optional_column(&headers, "us_amount")?;
    if mn_amount.is_some() != us_amount.is_some() {
        return Err("journal must include both mn_amount and us_amount columns".into());
    }
    if mn_amount.is_none() && (source_currency.is_none() || amount.is_none()) {
        return Err("journal needs currency and amount or both mn_amount and us_amount".into());
    }
    let annex_type = optional_column(&headers, "annex_type")?;
    let annex = optional_column(&headers, "annex")?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let mut all_accounts = BTreeMap::<String, Balance>::new();
    let mut annex_accounts = BTreeMap::<(String, String, String), Balance>::new();

    for (index, record) in reader.records().enumerate() {
        let row = record?;
        let row_number = index + 2;
        if row.len() != headers.len() {
            return Err(format!("journal row {row_number} has the wrong number of columns").into());
        }
        if let Some(index) = deleted_column
            && deleted(&row[index]).map_err(|error| format!("journal row {row_number}: {error}"))?
        {
            continue;
        }
        if !comprobantes::valid_date(&row[date]) {
            return Err(format!("journal row {row_number} has an invalid date").into());
        }
        let line_period = &row[date][..7];
        if line_period.get(..4) != month.get(..4) || line_period > month {
            continue;
        }
        let account_code = row[account].trim();
        let Some(settings) = accounts.get(account_code) else {
            continue;
        };
        if !matches!(settings.kind.as_str(), "A" | "P") {
            continue;
        }
        let value = amount_for_currency(
            &row,
            currency,
            source_currency,
            amount,
            mn_amount,
            us_amount,
        )
        .map_err(|error| format!("journal row {row_number}: {error}"))?;
        let balance = match row[side].trim() {
            "D" | "+" if line_period < month => Balance {
                opening: value,
                ..Balance::default()
            },
            "H" | "-" if line_period < month => Balance {
                opening: value.checked_neg().ok_or("opening balance overflow")?,
                ..Balance::default()
            },
            "D" | "+" => Balance {
                debit: value,
                ..Balance::default()
            },
            "H" | "-" => Balance {
                credit: value,
                ..Balance::default()
            },
            _ => return Err(format!("journal row {row_number} has an invalid side").into()),
        };
        all_accounts
            .entry(account_code.to_owned())
            .or_default()
            .add(balance)?;
        let annex_key = (
            account_code.to_owned(),
            value_at(&row, annex_type).trim().to_owned(),
            value_at(&row, annex).trim().to_owned(),
        );
        annex_accounts.entry(annex_key).or_default().add(balance)?;
    }

    Ok((all_accounts, annex_accounts))
}

#[derive(Clone, Copy, Default)]
struct MonthlyBalance {
    opening_adjustment: i128,
    debit: i128,
    credit: i128,
}

fn accumulate_balance_export(
    data: &[u8],
    month: &str,
    currency: &str,
    accounts: &HashMap<String, plan_de_cuentas::AccountSettings>,
) -> Result<BTreeMap<String, Balance>, Box<dyn Error>> {
    let selected_period = month.replace('-', "");
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let account = column(&headers, "BCUENTA")?;
    let period = column(&headers, "BFECPRO2")?;
    let mn_opening = column(&headers, "BMNSALI")?;
    let mn_debit = column(&headers, "BMNDEBE")?;
    let mn_credit = column(&headers, "BMNHABER")?;
    let us_opening = column(&headers, "BUSSALI")?;
    let us_debit = column(&headers, "BUSDEBE")?;
    let us_credit = column(&headers, "BUSHABER")?;
    let (opening, debit, credit) = match currency {
        "MN" => (mn_opening, mn_debit, mn_credit),
        "US" => (us_opening, us_debit, us_credit),
        _ => unreachable!(),
    };
    let mut monthly = BTreeMap::<(String, String), MonthlyBalance>::new();

    for (index, record) in reader.records().enumerate() {
        let row = record?;
        let row_number = index + 2;
        if row.len() != headers.len() {
            return Err(format!("CTBALH row {row_number} has the wrong number of columns").into());
        }
        let account_code = row[account].trim();
        if account_code.is_empty() {
            return Err(format!("CTBALH row {row_number} has an empty BCUENTA").into());
        }
        let period_value = row[period].trim();
        if period_value.len() != 6
            || !period_value.bytes().all(|byte| byte.is_ascii_digit())
            || !comprobantes::valid_date(&format!(
                "{}-{}-01",
                &period_value[..4],
                &period_value[4..]
            ))
        {
            return Err(format!("CTBALH row {row_number} has invalid BFECPRO2").into());
        }
        if period_value > selected_period.as_str() {
            continue;
        }
        let Some(settings) = accounts.get(account_code) else {
            continue;
        };
        if !matches!(settings.kind.as_str(), "A" | "P") {
            continue;
        }
        let amount =
            |index| cents(&row[index]).map_err(|error| format!("CTBALH row {row_number}: {error}"));
        let key = (account_code.to_owned(), period_value.to_owned());
        if monthly.contains_key(&key) {
            return Err(format!(
                "CTBALH has duplicate account-period rows for {} {}",
                key.0, key.1
            )
            .into());
        }
        monthly.insert(
            key,
            MonthlyBalance {
                opening_adjustment: amount(opening)?,
                debit: amount(debit)?,
                credit: amount(credit)?,
            },
        );
    }

    let mut balances = BTreeMap::<String, Balance>::new();
    for ((account_code, period), monthly_balance) in monthly {
        let balance = balances.entry(account_code).or_default();
        if monthly_balance.opening_adjustment != 0 {
            balance.opening = monthly_balance.opening_adjustment;
        }
        if period == selected_period {
            balance.debit = monthly_balance.debit;
            balance.credit = monthly_balance.credit;
        } else {
            balance.opening = balance
                .opening
                .checked_add(monthly_balance.debit)
                .and_then(|value| value.checked_sub(monthly_balance.credit))
                .ok_or("CTBALC01 CTBALH opening balance overflow")?;
        }
    }
    Ok(balances)
}

fn amount_for_currency(
    row: &csv::StringRecord,
    currency: &str,
    source_currency: Option<usize>,
    amount: Option<usize>,
    mn_amount: Option<usize>,
    us_amount: Option<usize>,
) -> Result<i128, Box<dyn Error>> {
    if let (Some(mn), Some(us)) = (mn_amount, us_amount)
        && (!row[mn].is_empty() || !row[us].is_empty())
    {
        let value = match currency {
            "MN" => &row[mn],
            "US" => &row[us],
            _ => unreachable!(),
        };
        return parse_amount(value);
    }
    let (Some(source_currency), Some(amount)) = (source_currency, amount) else {
        return Ok(0);
    };
    match row[source_currency].trim() {
        "MN" | "US" => {
            if row[source_currency].trim() == currency {
                cents(&row[amount]).map_err(|error| error.into())
            } else {
                Ok(0)
            }
        }
        value => Err(format!("unsupported source currency {value}").into()),
    }
}

fn parse_amount(value: &str) -> Result<i128, Box<dyn Error>> {
    if value.trim().is_empty() {
        Ok(0)
    } else {
        cents(value).map_err(|error| error.into())
    }
}

fn sum_balances(values: impl Iterator<Item = Balance>) -> Result<Balance, Box<dyn Error>> {
    let mut total = Balance::default();
    for balance in values {
        total.add(balance)?;
    }
    Ok(total)
}

fn write_workpaper(
    out: &mut impl Write,
    month: &str,
    currency: &str,
    include_movements: bool,
    rows: BTreeMap<(String, &'static str), ReportRow>,
) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(HEADERS)?;
    write_row(
        &mut writer,
        &ReportRow {
            record_type: "criteria",
            account: String::new(),
            name: String::new(),
            kind: String::new(),
            level_marker: String::new(),
            balance: Balance::default(),
        },
        month,
        currency,
        include_movements,
    )?;
    for (_, row) in rows {
        write_row(&mut writer, &row, month, currency, include_movements)?;
    }
    writer.flush()?;
    Ok(())
}

fn write_row<W: Write>(
    writer: &mut csv::Writer<W>,
    row: &ReportRow,
    month: &str,
    currency: &str,
    include_movements: bool,
) -> Result<(), Box<dyn Error>> {
    writer.write_record([
        row.record_type.to_owned(),
        "partial".to_owned(),
        month.to_owned(),
        currency.to_owned(),
        include_movements.to_string(),
        row.account.clone(),
        row.name.clone(),
        row.kind.clone(),
        row.level_marker.clone(),
        money(row.balance.opening),
        money(row.balance.debit),
        money(row.balance.credit),
        money(row.balance.closing()?),
    ])?;
    Ok(())
}

fn level_marker(level: &str) -> String {
    if matches!(level, "2" | "3") {
        "+".to_owned()
    } else {
        String::new()
    }
}

fn optional_column(
    headers: &csv::StringRecord,
    name: &str,
) -> Result<Option<usize>, Box<dyn Error>> {
    let mut matches = headers
        .iter()
        .enumerate()
        .filter(|(_, header)| *header == name)
        .map(|(index, _)| index);
    let result = matches.next();
    if matches.next().is_some() {
        return Err(format!("CSV has more than one {name} column").into());
    }
    Ok(result)
}

fn value_at(row: &csv::StringRecord, index: Option<usize>) -> &str {
    index.map(|index| &row[index]).unwrap_or("")
}
