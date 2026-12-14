use crate::{
    contabilidad::{comprobantes, ganancias_perdidas, ganancias_perdidas_rubros, plan_de_cuentas},
    vouchers::{cents, column, deleted, money},
};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

const HEADERS: [&str; 26] = [
    "record_type",
    "parity",
    "month",
    "currency",
    "mode",
    "include_order_accounts",
    "class",
    "subaccount",
    "subaccount_name",
    "major",
    "account",
    "account_currency",
    "account_name",
    "level_marker",
    "opening_balance",
    "debit",
    "credit",
    "debit_balance",
    "credit_balance",
    "transfer_debit",
    "transfer_credit",
    "investment_debit",
    "investment_credit",
    "result_debit",
    "result_credit",
    "result_format",
];

#[derive(Clone, Copy)]
pub enum Mode {
    Mensual,
    Acumulado,
}

impl Mode {
    fn as_str(self) -> &'static str {
        match self {
            Self::Mensual => "mensual",
            Self::Acumulado => "acumulado",
        }
    }
}

#[derive(Clone, Copy, Default)]
struct Activity {
    opening: i128,
    debit: i128,
    credit: i128,
}

#[derive(Clone, Copy, Default)]
struct Amounts {
    debit: i128,
    credit: i128,
    opening_balance: i128,
    debit_balance: i128,
    credit_balance: i128,
    transfer_debit: i128,
    transfer_credit: i128,
    investment_debit: i128,
    investment_credit: i128,
    result_debit: i128,
    result_credit: i128,
}

impl Amounts {
    fn add(&mut self, other: Self) -> Result<(), Box<dyn Error>> {
        for (target, value, label) in [
            (&mut self.debit, other.debit, "debit total"),
            (&mut self.credit, other.credit, "credit total"),
            (
                &mut self.opening_balance,
                other.opening_balance,
                "opening balance",
            ),
            (
                &mut self.debit_balance,
                other.debit_balance,
                "debit balance",
            ),
            (
                &mut self.credit_balance,
                other.credit_balance,
                "credit balance",
            ),
            (
                &mut self.transfer_debit,
                other.transfer_debit,
                "transfer debit",
            ),
            (
                &mut self.transfer_credit,
                other.transfer_credit,
                "transfer credit",
            ),
            (
                &mut self.investment_debit,
                other.investment_debit,
                "investment debit",
            ),
            (
                &mut self.investment_credit,
                other.investment_credit,
                "investment credit",
            ),
            (&mut self.result_debit, other.result_debit, "result debit"),
            (
                &mut self.result_credit,
                other.result_credit,
                "result credit",
            ),
        ] {
            *target = target
                .checked_add(value)
                .ok_or_else(|| format!("{label} overflow"))?;
        }
        Ok(())
    }
}

struct AccountRow {
    class: String,
    subaccount: String,
    subaccount_name: String,
    major: String,
    account: String,
    account_currency: String,
    account_name: String,
    level_marker: String,
    amounts: Amounts,
}

struct SummaryRow {
    record_type: &'static str,
    amounts: Amounts,
}

pub fn emitir(
    journal: &Path,
    accounts: &Path,
    states: &Path,
    month: &str,
    currency: &str,
    mode: Mode,
    result_format: &str,
    include_order_accounts: bool,
    balances: Option<&Path>,
    general_tables: Option<&Path>,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate_selection(month, currency)?;
    if !matches!(result_format, "funcion" | "naturaleza") {
        return Err("result format must be funcion or naturaleza".into());
    }
    let account_data = fs::read(accounts)?;
    let account_settings = plan_de_cuentas::load_account_settings(&account_data)?;
    let account_names = plan_de_cuentas::load_active_account_names(&account_data)?;
    let (activity, exercise_result) = match (balances, general_tables) {
        (Some(balances), Some(general_tables)) => {
            let balance_data = fs::read(balances)?;
            let table_data = fs::read(general_tables)?;
            let activity = collect_balance_activity(
                &balance_data,
                &table_data,
                month,
                currency,
                mode,
                include_order_accounts,
                &account_settings,
            )?;
            let exercise_result = exercise_result_row(
                &account_data,
                &balance_data,
                &table_data,
                month,
                currency,
                mode,
                result_format,
            )?;
            (activity, exercise_result)
        }
        (None, None) => {
            let finalized = load_finalized_vouchers(&fs::read(states)?)?;
            (
                collect_activity(
                    &fs::read(journal)?,
                    month,
                    currency,
                    mode,
                    include_order_accounts,
                    &finalized,
                    &account_settings,
                )?,
                None,
            )
        }
        _ => return Err("CTBALH input requires both --balances and --tables".into()),
    };
    let (rows, title_rows) = make_account_rows(activity, &account_settings, &account_names)?;
    if rows.is_empty() && exercise_result.is_none() {
        return Err("no account movements match the CTBALA07 selection".into());
    }
    let summaries = summarize(&rows, exercise_result.as_ref())?;
    let report_result_format = if balances.is_some() {
        result_format
    } else {
        "no_aplica"
    };
    write_workpaper(
        &mut out,
        month,
        currency,
        mode,
        report_result_format,
        include_order_accounts,
        &rows,
        &title_rows,
        exercise_result.as_ref(),
        &summaries,
    )
}

fn exercise_result_row(
    account_data: &[u8],
    balance_data: &[u8],
    table_data: &[u8],
    month: &str,
    currency: &str,
    mode: Mode,
    result_format: &str,
) -> Result<Option<AccountRow>, Box<dyn Error>> {
    let format_table = match result_format {
        "funcion" => "11",
        "naturaleza" => "13",
        _ => return Err("result format must be funcion or naturaleza".into()),
    };
    let current_totals = collect_exercise_result_totals(balance_data, month, currency)?;
    let current = calculate_exercise_result(
        account_data,
        table_data,
        format_table,
        currency,
        current_totals,
    )?;
    let opening = match mode {
        Mode::Acumulado => 0,
        Mode::Mensual => {
            let month_number = month[5..].parse::<u32>()?;
            if month_number == 1 {
                0
            } else {
                let prior_month = format!("{}-{:02}", &month[..4], month_number - 1);
                let prior_totals =
                    collect_exercise_result_totals(balance_data, &prior_month, currency)?;
                calculate_exercise_result(
                    account_data,
                    table_data,
                    format_table,
                    currency,
                    prior_totals,
                )?
            }
        }
    };
    if current == 0 {
        return Ok(None);
    }
    let mut amounts = Amounts {
        opening_balance: opening,
        ..Amounts::default()
    };
    amounts.debit_balance = current.max(0);
    amounts.credit_balance = current
        .checked_neg()
        .ok_or("exercise result balance overflow")?
        .max(0);
    Ok(Some(AccountRow {
        class: String::new(),
        subaccount: String::new(),
        subaccount_name: String::new(),
        major: String::new(),
        account: "X".to_owned(),
        account_currency: String::new(),
        account_name: "RESULTADO".to_owned(),
        level_marker: String::new(),
        amounts,
    }))
}

fn calculate_exercise_result(
    account_data: &[u8],
    table_data: &[u8],
    format_table: &str,
    currency: &str,
    totals: BTreeMap<String, ganancias_perdidas::Totals>,
) -> Result<i128, Box<dyn Error>> {
    let result = ganancias_perdidas_rubros::calcular_resultado_ejercicio(
        account_data,
        table_data,
        format_table,
        totals,
    )?;
    // The recovered US accumulator subtracts BUSDEBE from itself.
    Ok(if currency == "US" { 0 } else { result })
}

fn collect_exercise_result_totals(
    balance_data: &[u8],
    cutoff: &str,
    currency: &str,
) -> Result<BTreeMap<String, ganancias_perdidas::Totals>, Box<dyn Error>> {
    let selected_period = cutoff.replace('-', "");
    let start_period = format!("{}01", &cutoff[..4]);
    let mut reader = csv::Reader::from_reader(balance_data);
    let headers = reader.headers()?.clone();
    let account = column(&headers, "BCUENTA")?;
    let period = column(&headers, "BFECPRO2")?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let (debit, credit) = match currency {
        "MN" => (column(&headers, "BMNDEBE")?, column(&headers, "BMNHABER")?),
        "US" => (column(&headers, "BUSDEBE")?, column(&headers, "BUSHABER")?),
        _ => return Err("currency must be MN or US".into()),
    };
    let mut totals = BTreeMap::<String, ganancias_perdidas::Totals>::new();

    for (index, record) in reader.records().enumerate() {
        let row = record?;
        let row_number = index + 2;
        if row.len() != headers.len() {
            return Err(format!("CTBALH row {row_number} has the wrong number of columns").into());
        }
        if let Some(deleted_column) = deleted_column
            && deleted(&row[deleted_column])
                .map_err(|error| format!("CTBALH row {row_number}: {error}"))?
        {
            continue;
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
        if period_value < start_period.as_str() || period_value > selected_period.as_str() {
            continue;
        }
        let account_code = row[account].trim();
        let debit_value = parse_amount(&row[debit])
            .map_err(|error| format!("CTBALH row {row_number}: {error}"))?;
        let credit_value = parse_amount(&row[credit])
            .map_err(|error| format!("CTBALH row {row_number}: {error}"))?;
        let entry = totals.entry(account_code.to_owned()).or_default();
        entry.accumulated_debit = entry
            .accumulated_debit
            .checked_add(debit_value)
            .ok_or("exercise result debit overflow")?;
        entry.accumulated_credit = entry
            .accumulated_credit
            .checked_add(credit_value)
            .ok_or("exercise result credit overflow")?;
    }
    Ok(totals)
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

fn load_finalized_vouchers(data: &[u8]) -> Result<HashSet<(String, String)>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let subjournal = column(&headers, "subjournal")?;
    let voucher = column(&headers, "voucher")?;
    let status = column(&headers, "status")?;
    let mut finalized = HashSet::new();
    let mut keys = HashSet::new();
    for (index, record) in reader.records().enumerate() {
        let row = record?;
        let row_number = index + 2;
        if row.len() != headers.len()
            || row[subjournal].trim().is_empty()
            || row[voucher].trim().is_empty()
        {
            return Err(format!("state row {row_number} has invalid voucher identity").into());
        }
        let key = (
            row[subjournal].trim().to_owned(),
            row[voucher].trim().to_owned(),
        );
        if !keys.insert(key.clone()) {
            return Err(format!("state row {row_number} duplicates a voucher").into());
        }
        match row[status].trim() {
            "F" => {
                finalized.insert(key);
            }
            "P" => {}
            _ => return Err(format!("state row {row_number} has invalid status").into()),
        }
    }
    Ok(finalized)
}

fn collect_activity(
    journal_data: &[u8],
    month: &str,
    currency: &str,
    mode: Mode,
    include_order_accounts: bool,
    finalized: &HashSet<(String, String)>,
    accounts: &HashMap<String, plan_de_cuentas::AccountSettings>,
) -> Result<BTreeMap<String, Activity>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(journal_data);
    let headers = reader.headers()?.clone();
    let date = column(&headers, "date")?;
    let document_date = match mode {
        Mode::Mensual => None,
        Mode::Acumulado => Some(column(&headers, "document_date")?),
    };
    let subjournal = column(&headers, "subjournal")?;
    let voucher = column(&headers, "voucher")?;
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
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let selected_year = &month[..4];
    let selected_month = &month[5..];
    let mut activity = BTreeMap::<String, Activity>::new();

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
        let movement_date = row[date].trim();
        let state_key = (
            row[subjournal].trim().to_owned(),
            row[voucher].trim().to_owned(),
        );
        if !finalized.contains(&state_key) {
            continue;
        }
        let selected_date = if let Some(index) = document_date {
            let value = row[index].trim();
            if value.is_empty() {
                continue;
            }
            if !comprobantes::valid_date(value) {
                return Err(
                    format!("journal row {row_number} has an invalid document date").into(),
                );
            }
            value
        } else {
            if !comprobantes::valid_date(movement_date) {
                return Err(format!("journal row {row_number} has an invalid voucher date").into());
            }
            movement_date
        };
        if selected_date.get(..4) != Some(selected_year)
            || selected_date
                .get(5..7)
                .is_none_or(|value| value > selected_month)
        {
            continue;
        }
        let account_code = row[account].trim();
        let settings = accounts.get(account_code).ok_or_else(|| {
            format!("journal row {row_number} uses unknown account {account_code}")
        })?;
        if !include_order_accounts && settings.kind == "O" {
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
        let entry = activity.entry(account_code.to_owned()).or_default();
        let current_period = selected_date.get(0..7) == Some(month);
        match (mode, row[side].trim(), current_period) {
            (Mode::Mensual, "D" | "+", false) => {
                entry.opening = entry
                    .opening
                    .checked_add(value)
                    .ok_or("opening balance overflow")?;
            }
            (Mode::Mensual, "H" | "-", false) => {
                entry.opening = entry
                    .opening
                    .checked_sub(value)
                    .ok_or("opening balance overflow")?;
            }
            (Mode::Mensual, "D" | "+", true) | (Mode::Acumulado, "D" | "+", _) => {
                entry.debit = entry
                    .debit
                    .checked_add(value)
                    .ok_or("debit total overflow")?;
            }
            (Mode::Mensual, "H" | "-", true) | (Mode::Acumulado, "H" | "-", _) => {
                entry.credit = entry
                    .credit
                    .checked_add(value)
                    .ok_or("credit total overflow")?;
            }
            _ => {
                return Err(
                    format!("journal row {row_number} has an invalid debit/credit side").into(),
                );
            }
        }
    }

    Ok(activity)
}

fn collect_balance_activity(
    balance_data: &[u8],
    general_table_data: &[u8],
    month: &str,
    currency: &str,
    mode: Mode,
    include_order_accounts: bool,
    accounts: &HashMap<String, plan_de_cuentas::AccountSettings>,
) -> Result<BTreeMap<String, Activity>, Box<dyn Error>> {
    let prefixes = load_balance_prefixes(general_table_data)?;
    let selected_period = month.replace('-', "");
    let mut reader = csv::Reader::from_reader(balance_data);
    let headers = reader.headers()?.clone();
    let account = column(&headers, "BCUENTA")?;
    let period = column(&headers, "BFECPRO2")?;
    let (debit, credit) = match currency {
        "MN" => (column(&headers, "BMNDEBE")?, column(&headers, "BMNHABER")?),
        "US" => (column(&headers, "BUSDEBE")?, column(&headers, "BUSHABER")?),
        _ => unreachable!(),
    };
    let mut activity = BTreeMap::<String, Activity>::new();

    for (index, record) in reader.records().enumerate() {
        let row = record?;
        let row_number = index + 2;
        if row.len() != headers.len() {
            return Err(format!("CTBALH row {row_number} has the wrong number of columns").into());
        }
        let account_code = row[account].trim();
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
        if !prefixes.includes(account_code) {
            continue;
        }
        let Some(settings) = accounts.get(account_code) else {
            continue;
        };
        if settings.kind == "X" {
            continue;
        }
        if !include_order_accounts && settings.kind == "O" {
            continue;
        }
        let debit_value =
            cents(&row[debit]).map_err(|error| format!("CTBALH row {row_number}: {error}"))?;
        let credit_value =
            cents(&row[credit]).map_err(|error| format!("CTBALH row {row_number}: {error}"))?;
        let entry = activity.entry(account_code.to_owned()).or_default();
        match mode {
            Mode::Mensual if period_value < selected_period.as_str() => {
                entry.opening = entry
                    .opening
                    .checked_add(debit_value)
                    .and_then(|value| value.checked_sub(credit_value))
                    .ok_or("opening balance overflow")?;
            }
            Mode::Mensual => {
                entry.debit = entry
                    .debit
                    .checked_add(debit_value)
                    .ok_or("debit total overflow")?;
                entry.credit = entry
                    .credit
                    .checked_add(credit_value)
                    .ok_or("credit total overflow")?;
            }
            Mode::Acumulado => {
                entry.debit = entry
                    .debit
                    .checked_add(debit_value)
                    .ok_or("debit total overflow")?;
                entry.credit = entry
                    .credit
                    .checked_add(credit_value)
                    .ok_or("credit total overflow")?;
            }
        }
    }
    activity.retain(|_, amounts| amounts.opening != 0 || amounts.debit != 0 || amounts.credit != 0);
    Ok(activity)
}

struct BalancePrefixes {
    include: Vec<String>,
    exclude: Vec<String>,
}

impl BalancePrefixes {
    fn includes(&self, account: &str) -> bool {
        self.include
            .iter()
            .any(|prefix| account.starts_with(prefix))
            && !self
                .exclude
                .iter()
                .any(|prefix| account.starts_with(prefix))
    }
}

fn load_balance_prefixes(data: &[u8]) -> Result<BalancePrefixes, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let table = column(&headers, "TCOD")?;
    let code = column(&headers, "TCLAVE")?;
    let description = column(&headers, "TDESCRI")?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let mut prefixes = BalancePrefixes {
        include: Vec::new(),
        exclude: Vec::new(),
    };

    for (index, record) in reader.records().enumerate() {
        let row = record?;
        let row_number = index + 2;
        if row.len() != headers.len() {
            return Err(format!("CTTABL row {row_number} has the wrong number of columns").into());
        }
        if let Some(deleted_column) = deleted_column
            && deleted(&row[deleted_column])
                .map_err(|error| format!("CTTABL row {row_number}: {error}"))?
        {
            continue;
        }
        if row[table].trim() != "CG" {
            continue;
        }
        let prefix = row[description].trim().to_owned();
        if row[code].trim_end().starts_with('I') {
            prefixes.include.push(prefix);
        } else {
            prefixes.exclude.push(prefix);
        }
    }
    if prefixes.include.is_empty() {
        return Err("CTTABL Table CG must include at least one I-prefixed account rule".into());
    }
    Ok(prefixes)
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
        return parse_amount(match currency {
            "MN" => &row[mn],
            "US" => &row[us],
            _ => unreachable!(),
        });
    }
    let (Some(source_currency), Some(amount)) = (source_currency, amount) else {
        return Ok(0);
    };
    match row[source_currency].trim() {
        "MN" | "US" if row[source_currency].trim() == currency => {
            cents(&row[amount]).map_err(|error| error.into())
        }
        "MN" | "US" => Ok(0),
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

fn make_account_rows(
    activity: BTreeMap<String, Activity>,
    settings: &HashMap<String, plan_de_cuentas::AccountSettings>,
    names: &HashMap<String, String>,
) -> Result<(Vec<AccountRow>, Vec<AccountRow>), Box<dyn Error>> {
    let mut rows = Vec::with_capacity(activity.len());
    for (account, activity) in activity {
        let settings = settings
            .get(&account)
            .ok_or_else(|| format!("missing account settings for {account}"))?;
        let net = activity
            .opening
            .checked_add(activity.debit)
            .ok_or("closing balance overflow")?
            .checked_sub(activity.credit)
            .ok_or("balance difference overflow")?;
        let debit_balance = net.max(0);
        let credit_balance = net
            .checked_neg()
            .ok_or("balance difference overflow")?
            .max(0);
        let mut amounts = Amounts {
            debit: activity.debit,
            credit: activity.credit,
            opening_balance: activity.opening,
            debit_balance,
            credit_balance,
            ..Amounts::default()
        };
        classify_amounts(&mut amounts, &account);
        rows.push(account_row(account, amounts, settings, names)?);
    }
    rows.sort_by(|left, right| left.account.cmp(&right.account));

    let mut title_rows = Vec::new();
    for (title, title_settings) in settings.iter().filter(|(_, settings)| settings.kind == "X") {
        let mut amounts = Amounts::default();
        for row in &rows {
            if row.account.starts_with(title) {
                amounts.debit = amounts
                    .debit
                    .checked_add(row.amounts.debit)
                    .ok_or("title debit total overflow")?;
                amounts.credit = amounts
                    .credit
                    .checked_add(row.amounts.credit)
                    .ok_or("title credit total overflow")?;
                amounts.opening_balance = amounts
                    .opening_balance
                    .checked_add(row.amounts.opening_balance)
                    .ok_or("title opening balance overflow")?;
            }
        }
        if amounts.opening_balance != 0 || amounts.debit != 0 || amounts.credit != 0 {
            let net = amounts
                .opening_balance
                .checked_add(amounts.debit)
                .ok_or("title closing balance overflow")?
                .checked_sub(amounts.credit)
                .ok_or("title balance difference overflow")?;
            amounts.debit_balance = net.max(0);
            amounts.credit_balance = net
                .checked_neg()
                .ok_or("title balance difference overflow")?
                .max(0);
            classify_amounts(&mut amounts, title);
            title_rows.push(account_row(title.clone(), amounts, title_settings, names)?);
        }
    }
    title_rows.sort_by(|left, right| left.account.cmp(&right.account));
    Ok((rows, title_rows))
}

fn account_row(
    account: String,
    amounts: Amounts,
    settings: &plan_de_cuentas::AccountSettings,
    names: &HashMap<String, String>,
) -> Result<AccountRow, Box<dyn Error>> {
    let name = names
        .get(&account)
        .cloned()
        .ok_or_else(|| format!("missing account name for {account}"))?;
    let class = account.chars().take(1).collect::<String>();
    let subaccount = account.chars().take(3).collect::<String>();
    let major = account.chars().take(2).collect::<String>();
    let account_currency = match settings.reference_currency.as_str() {
        "" => "".to_owned(),
        "MN" => "S".to_owned(),
        "US" => "D".to_owned(),
        value => {
            return Err(format!("account {account} has invalid reference currency {value}").into());
        }
    };
    let level_marker = if matches!(settings.balance_level.as_str(), "2" | "3") {
        "+".to_owned()
    } else {
        String::new()
    };
    Ok(AccountRow {
        class,
        subaccount: subaccount.clone(),
        subaccount_name: names.get(&subaccount).cloned().unwrap_or_default(),
        major,
        account,
        account_currency,
        account_name: name,
        level_marker,
        amounts,
    })
}

fn classify_amounts(amounts: &mut Amounts, account: &str) {
    let major = account.chars().take(2).collect::<String>();
    if major.as_str() >= "60" && major.as_str() <= "78" {
        amounts.transfer_debit = amounts.debit_balance;
        amounts.transfer_credit = amounts.credit_balance;
    }
    if major.as_str() < "60" {
        amounts.investment_debit = amounts.debit_balance;
        amounts.investment_credit = amounts.credit_balance;
    }
    if matches!(
        major.as_str(),
        "69" | "70"
            | "71"
            | "72"
            | "73"
            | "74"
            | "75"
            | "76"
            | "77"
            | "78"
            | "90"
            | "91"
            | "92"
            | "93"
            | "94"
            | "95"
            | "96"
            | "97"
            | "98"
            | "99"
    ) {
        amounts.result_debit = amounts.debit_balance;
        amounts.result_credit = amounts.credit_balance;
    }
}

fn summarize(
    rows: &[AccountRow],
    exercise_result: Option<&AccountRow>,
) -> Result<[SummaryRow; 3], Box<dyn Error>> {
    let mut totals = Amounts::default();
    for row in rows.iter().chain(exercise_result) {
        totals.add(row.amounts)?;
    }
    let mut results = Amounts::default();
    (results.transfer_debit, results.transfer_credit) =
        opposite_net(totals.transfer_debit, totals.transfer_credit)?;
    (results.investment_debit, results.investment_credit) =
        opposite_net(totals.investment_debit, totals.investment_credit)?;
    (results.result_debit, results.result_credit) =
        opposite_net(totals.result_debit, totals.result_credit)?;
    let mut grand_total = Amounts::default();
    grand_total.transfer_debit = totals
        .transfer_debit
        .checked_add(results.transfer_debit)
        .ok_or("grand total transfer debit overflow")?;
    grand_total.transfer_credit = totals
        .transfer_credit
        .checked_add(results.transfer_credit)
        .ok_or("grand total transfer credit overflow")?;
    grand_total.investment_debit = totals
        .investment_debit
        .checked_add(results.investment_debit)
        .ok_or("grand total investment debit overflow")?;
    grand_total.investment_credit = totals
        .investment_credit
        .checked_add(results.investment_credit)
        .ok_or("grand total investment credit overflow")?;
    grand_total.result_debit = totals
        .result_debit
        .checked_add(results.result_debit)
        .ok_or("grand total result debit overflow")?;
    grand_total.result_credit = totals
        .result_credit
        .checked_add(results.result_credit)
        .ok_or("grand total result credit overflow")?;
    Ok([
        SummaryRow {
            record_type: "totals",
            amounts: totals,
        },
        SummaryRow {
            record_type: "results",
            amounts: results,
        },
        SummaryRow {
            record_type: "grand_total",
            amounts: grand_total,
        },
    ])
}

fn opposite_net(debit: i128, credit: i128) -> Result<(i128, i128), Box<dyn Error>> {
    let difference = debit
        .checked_sub(credit)
        .ok_or("result difference overflow")?;
    if difference > 0 {
        Ok((0, difference))
    } else {
        Ok((
            difference
                .checked_neg()
                .ok_or("result difference overflow")?,
            0,
        ))
    }
}

fn write_workpaper(
    out: &mut impl Write,
    month: &str,
    currency: &str,
    mode: Mode,
    result_format: &str,
    include_order_accounts: bool,
    rows: &[AccountRow],
    title_rows: &[AccountRow],
    exercise_result: Option<&AccountRow>,
    summaries: &[SummaryRow; 3],
) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(HEADERS)?;
    let criteria = AccountRow {
        class: String::new(),
        subaccount: String::new(),
        subaccount_name: String::new(),
        major: String::new(),
        account: String::new(),
        account_currency: String::new(),
        account_name: String::new(),
        level_marker: String::new(),
        amounts: Amounts::default(),
    };
    write_row(
        &mut writer,
        "criteria",
        month,
        currency,
        mode,
        result_format,
        include_order_accounts,
        &criteria,
    )?;
    let mut display_rows = rows
        .iter()
        .map(|row| ("account", row))
        .chain(title_rows.iter().map(|row| ("title", row)))
        .collect::<Vec<_>>();
    if let Some(row) = exercise_result {
        display_rows.push(("exercise_result", row));
    }
    display_rows.sort_by(|left, right| {
        left.1
            .account
            .cmp(&right.1.account)
            .then_with(|| left.0.cmp(right.0))
    });
    for (record_type, row) in display_rows {
        write_row(
            &mut writer,
            record_type,
            month,
            currency,
            mode,
            result_format,
            include_order_accounts,
            row,
        )?;
    }
    for summary in summaries {
        write_summary(
            &mut writer,
            summary,
            month,
            currency,
            mode,
            result_format,
            include_order_accounts,
        )?;
    }
    writer.flush()?;
    Ok(())
}

fn write_row<W: Write>(
    writer: &mut csv::Writer<W>,
    record_type: &str,
    month: &str,
    currency: &str,
    mode: Mode,
    result_format: &str,
    include_order_accounts: bool,
    row: &AccountRow,
) -> Result<(), Box<dyn Error>> {
    let (opening_balance, debit, credit, debit_balance, credit_balance) =
        if matches!(record_type, "results" | "grand_total") {
            (
                "".to_owned(),
                "".to_owned(),
                "".to_owned(),
                "".to_owned(),
                "".to_owned(),
            )
        } else {
            (
                money(row.amounts.opening_balance),
                money(row.amounts.debit),
                money(row.amounts.credit),
                money(row.amounts.debit_balance),
                money(row.amounts.credit_balance),
            )
        };
    writer.write_record([
        record_type.to_owned(),
        "partial".to_owned(),
        month.to_owned(),
        currency.to_owned(),
        mode.as_str().to_owned(),
        include_order_accounts.to_string(),
        row.class.clone(),
        row.subaccount.clone(),
        row.subaccount_name.clone(),
        row.major.clone(),
        row.account.clone(),
        row.account_currency.clone(),
        row.account_name.clone(),
        row.level_marker.clone(),
        opening_balance,
        debit,
        credit,
        debit_balance,
        credit_balance,
        money(row.amounts.transfer_debit),
        money(row.amounts.transfer_credit),
        money(row.amounts.investment_debit),
        money(row.amounts.investment_credit),
        money(row.amounts.result_debit),
        money(row.amounts.result_credit),
        result_format.to_owned(),
    ])?;
    Ok(())
}

fn write_summary<W: Write>(
    writer: &mut csv::Writer<W>,
    row: &SummaryRow,
    month: &str,
    currency: &str,
    mode: Mode,
    result_format: &str,
    include_order_accounts: bool,
) -> Result<(), Box<dyn Error>> {
    write_row(
        writer,
        row.record_type,
        month,
        currency,
        mode,
        result_format,
        include_order_accounts,
        &AccountRow {
            class: String::new(),
            subaccount: String::new(),
            subaccount_name: String::new(),
            major: String::new(),
            account: String::new(),
            account_currency: String::new(),
            account_name: String::new(),
            level_marker: String::new(),
            amounts: row.amounts,
        },
    )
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
