use crate::{
    contabilidad::{
        centros_costo, comprobantes, importes::cents, importes::money, lado_asiento::LadoAsiento,
        plan_de_cuentas,
    },
    vouchers::{self, column, deleted, journal_row_is_deleted},
};
use std::{
    collections::{BTreeMap, HashMap},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

const HEADERS: [&str; 22] = [
    "record_type",
    "parity",
    "currency",
    "period_start",
    "period_end",
    "account_start",
    "account_end",
    "breakdown",
    "consolidate_class6",
    "page_break",
    "group_digits",
    "group",
    "account",
    "account_name",
    "cost_center",
    "cost_center_name",
    "debit_destination",
    "credit_destination",
    "movement_debit",
    "movement_credit",
    "net_movement_debit",
    "net_movement_credit",
];

pub const USAGE: &str = "usage: contable ctcost14 JOURNAL ACCOUNTS COST_CENTERS PERIOD_START PERIOD_END MN|US ACCOUNT_START ACCOUNT_END 2|3|both S|N S|N";

pub struct Selection<'a> {
    pub period_start: &'a str,
    pub period_end: &'a str,
    pub currency: &'a str,
    pub account_start: &'a str,
    pub account_end: &'a str,
    pub breakdown: &'a str,
    pub consolidate_class6: &'a str,
    pub page_break: &'a str,
}

#[derive(Clone, Copy, Default)]
struct Totals {
    debit: i128,
    credit: i128,
}

impl Totals {
    fn add(&mut self, side: LadoAsiento, amount: i128) -> Result<(), Box<dyn Error>> {
        let total = if side.is_debit() {
            &mut self.debit
        } else {
            &mut self.credit
        };
        *total = total.checked_add(amount).ok_or("CTCOST14 total overflow")?;
        Ok(())
    }

    fn merge(&mut self, other: Self) -> Result<(), Box<dyn Error>> {
        self.debit = self
            .debit
            .checked_add(other.debit)
            .ok_or("CTCOST14 debit overflow")?;
        self.credit = self
            .credit
            .checked_add(other.credit)
            .ok_or("CTCOST14 credit overflow")?;
        Ok(())
    }

    fn net(self) -> Result<(i128, i128), Box<dyn Error>> {
        let value = self
            .debit
            .checked_sub(self.credit)
            .ok_or("CTCOST14 net overflow")?;
        if value >= 0 {
            Ok((value, 0))
        } else {
            Ok((0, value.checked_neg().ok_or("CTCOST14 net overflow")?))
        }
    }
}

struct Account {
    name: String,
    requires_cost_center: bool,
    debit_destination: String,
    credit_destination: String,
}

type DetailKey = (usize, String, String, String);
type AccountKey = (usize, String, String);
type GroupKey = (usize, String);

pub fn emitir(
    journal: &Path,
    accounts: &Path,
    cost_centers: &Path,
    selection: Selection<'_>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate_selection(&selection)?;

    let journal_data = fs::read(journal)?;
    let account_data = fs::read(accounts)?;
    let center_data = fs::read(cost_centers)?;
    validate_journal(&journal_data, &account_data)?;

    let centers = centros_costo::load_centers(&center_data)?;
    let accounts = load_accounts(&account_data)?;
    validate_account_range(&accounts, &selection)?;
    let movements = collect_movements(&journal_data, &accounts, &centers, &selection)?;
    write_workpaper(&movements, &accounts, &centers, &selection, out)
}

fn validate_journal(journal: &[u8], accounts: &[u8]) -> Result<(), Box<dyn Error>> {
    let legacy_journal = comprobantes::translate_journal(journal)?;
    let legacy_accounts = comprobantes::translate_accounts(accounts)?;
    if !vouchers::check_bytes(&legacy_journal, &legacy_accounts, std::io::sink())? {
        return Err("journal contains an unbalanced voucher".into());
    }
    Ok(())
}

fn validate_selection(selection: &Selection<'_>) -> Result<(), Box<dyn Error>> {
    for period in [selection.period_start, selection.period_end] {
        if period.len() != 7 || !comprobantes::valid_date(&format!("{period}-01")) {
            return Err("periods must use YYYY-MM".into());
        }
    }
    if selection.period_start > selection.period_end {
        return Err("period start must not be greater than period end".into());
    }
    if !matches!(selection.currency, "MN" | "US") {
        return Err("currency must be MN or US".into());
    }
    for account in [selection.account_start, selection.account_end] {
        if account.is_empty()
            || account.len() > 8
            || !account.bytes().all(|byte| byte.is_ascii_digit())
        {
            return Err("account codes must contain one to eight digits".into());
        }
    }
    if selection.account_start > selection.account_end {
        return Err("account start must not be greater than account end".into());
    }
    if !matches!(selection.breakdown, "2" | "3" | "both") {
        return Err("breakdown must be 2, 3, or both".into());
    }
    if selection.consolidate_class6 == "S" {
        return Err(
            "class-6 consolidation is unavailable until its legacy calculation is recovered".into(),
        );
    }
    if selection.consolidate_class6 != "N" {
        return Err("class-6 consolidation must be S or N".into());
    }
    if !matches!(selection.page_break, "S" | "N") {
        return Err("page break must be S or N".into());
    }
    Ok(())
}

fn load_accounts(data: &[u8]) -> Result<HashMap<String, Account>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let code = column(&headers, "code")?;
    let name = column(&headers, "name")?;
    let cost_center = column(&headers, "requires_cost_center")?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let debit_destination = headers
        .iter()
        .position(|header| header == "debit_destination");
    let credit_destination = headers
        .iter()
        .position(|header| header == "credit_destination");
    let mut accounts = HashMap::new();

    for (index, record) in reader.records().enumerate() {
        let row = record?;
        let row_number = index + 2;
        if row.len() != headers.len() {
            return Err(format!("account row {row_number} has the wrong number of columns").into());
        }
        if let Some(deleted_column) = deleted_column
            && deleted(row.get(deleted_column).unwrap_or_default())
                .map_err(|error| format!("account row {row_number}: {error}"))?
        {
            continue;
        }
        let account_code = row[code].trim().to_owned();
        if account_code.is_empty()
            || account_code.len() > 8
            || !account_code.bytes().all(|byte| byte.is_ascii_digit())
        {
            return Err(format!("account row {row_number}: invalid account code").into());
        }
        let account_name = row[name].trim().to_owned();
        if account_name.is_empty() {
            return Err(format!("account row {row_number}: account name is required").into());
        }
        let account = Account {
            name: account_name,
            requires_cost_center: plan_de_cuentas::cost_center_enabled(
                row[cost_center].trim(),
                &account_code,
            )
            .map_err(|error| format!("account row {row_number}: {error}"))?,
            debit_destination: value_at(&row, debit_destination).trim().to_owned(),
            credit_destination: value_at(&row, credit_destination).trim().to_owned(),
        };
        if accounts.insert(account_code.clone(), account).is_some() {
            return Err(format!("duplicate account {account_code}").into());
        }
    }
    Ok(accounts)
}

fn value_at(row: &csv::StringRecord, index: Option<usize>) -> &str {
    index.map(|column| &row[column]).unwrap_or_default()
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
    Ok(())
}

fn breakdown_widths(selection: &Selection<'_>) -> &'static [usize] {
    match selection.breakdown {
        "2" => &[2],
        "3" => &[3],
        "both" => &[2, 3],
        _ => unreachable!("selection was validated"),
    }
}

fn collect_movements(
    journal: &[u8],
    accounts: &HashMap<String, Account>,
    centers: &BTreeMap<String, String>,
    selection: &Selection<'_>,
) -> Result<BTreeMap<DetailKey, Totals>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(journal);
    let headers = reader.headers()?.clone();
    let date = column(&headers, "date")?;
    let currency = column(&headers, "currency")?;
    let account = column(&headers, "account")?;
    let center = column(&headers, "cost_center")?;
    let side = column(&headers, "side")?;
    let amount = column(&headers, "amount")?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let mut movements = BTreeMap::<DetailKey, Totals>::new();

    for (index, record) in reader.records().enumerate() {
        let row = record?;
        let row_number = index + 2;
        if row.len() != headers.len() {
            return Err(format!("journal row {row_number} has the wrong number of columns").into());
        }
        if journal_row_is_deleted(&row, deleted_column, row_number)? {
            continue;
        }
        let date_value = row[date].trim();
        if !comprobantes::valid_date(date_value) {
            return Err(format!("journal row {row_number} has an invalid date").into());
        }
        let month = &date_value[..7];
        if month < selection.period_start || month > selection.period_end {
            continue;
        }
        let account_code = row[account].trim();
        let account_settings = accounts.get(account_code).ok_or_else(|| {
            format!("journal row {row_number} has unknown account {account_code}")
        })?;
        if account_code < selection.account_start
            || account_code > selection.account_end
            || !account_settings.requires_cost_center
        {
            continue;
        }
        let currency_value = row[currency].trim();
        if !matches!(currency_value, "MN" | "US") {
            return Err(format!("journal row {row_number} has an unsupported currency").into());
        }
        if currency_value != selection.currency {
            continue;
        }
        let center_code = row[center].trim();
        if center_code.is_empty() {
            continue;
        }
        if !centers.contains_key(center_code) {
            return Err(
                format!("journal row {row_number} has unknown cost center {center_code}").into(),
            );
        }
        let side_value = LadoAsiento::from_detail_code(row[side].trim())
            .ok_or_else(|| format!("journal row {row_number} has an invalid debit/credit side"))?;
        let value = cents(row[amount].trim())
            .map_err(|error| format!("journal row {row_number}: {error}"))?;
        for digits in breakdown_widths(selection) {
            let group = account_code.chars().take(*digits).collect::<String>();
            let totals = movements
                .entry((
                    *digits,
                    group,
                    account_code.to_owned(),
                    center_code.to_owned(),
                ))
                .or_default();
            totals.add(side_value, value)?;
        }
    }
    Ok(movements)
}

fn write_workpaper(
    movements: &BTreeMap<DetailKey, Totals>,
    accounts: &HashMap<String, Account>,
    centers: &BTreeMap<String, String>,
    selection: &Selection<'_>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(HEADERS)?;
    writer.write_record([
        "criteria",
        "partial",
        selection.currency,
        selection.period_start,
        selection.period_end,
        selection.account_start,
        selection.account_end,
        selection.breakdown,
        selection.consolidate_class6,
        selection.page_break,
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

    let mut details = movements.iter().collect::<Vec<_>>();
    details.sort_by(|(left_key, _), (right_key, _)| {
        let left_account = &accounts[&left_key.2];
        let right_account = &accounts[&right_key.2];
        account_order(left_account, &left_key.2)
            .cmp(&account_order(right_account, &right_key.2))
            .then_with(|| left_key.0.cmp(&right_key.0))
            .then_with(|| left_key.1.cmp(&right_key.1))
            .then_with(|| left_key.3.cmp(&right_key.3))
    });
    let mut account_totals = BTreeMap::<AccountKey, Totals>::new();
    let mut group_totals = BTreeMap::<GroupKey, Totals>::new();
    let mut view_totals = BTreeMap::<usize, Totals>::new();

    for ((digits, group, account_code, center_code), totals) in details {
        account_totals
            .entry((*digits, group.clone(), account_code.clone()))
            .or_default()
            .merge(*totals)?;
        group_totals
            .entry((*digits, group.clone()))
            .or_default()
            .merge(*totals)?;
        view_totals.entry(*digits).or_default().merge(*totals)?;
        write_row(
            &mut writer,
            "detail",
            (*digits, group, account_code, center_code),
            *totals,
            accounts,
            centers,
            selection,
        )?;
    }

    let mut ordered_accounts = account_totals.into_iter().collect::<Vec<_>>();
    ordered_accounts.sort_by(
        |((left_digits, left_group, left_code), _),
         ((right_digits, right_group, right_code), _)| {
            account_order(&accounts[left_code], left_code)
                .cmp(&account_order(&accounts[right_code], right_code))
                .then_with(|| left_digits.cmp(right_digits))
                .then_with(|| left_group.cmp(right_group))
        },
    );
    for ((digits, group, account_code), totals) in &ordered_accounts {
        write_row(
            &mut writer,
            "account_total",
            (*digits, group, account_code, ""),
            *totals,
            accounts,
            centers,
            selection,
        )?;
    }
    for ((digits, group), totals) in &group_totals {
        write_row(
            &mut writer,
            "group_total",
            (*digits, group, "", ""),
            *totals,
            accounts,
            centers,
            selection,
        )?;
    }
    for (digits, totals) in &view_totals {
        write_row(
            &mut writer,
            "view_total",
            (*digits, "", "", ""),
            *totals,
            accounts,
            centers,
            selection,
        )?;
    }
    writer.flush()?;
    Ok(())
}

fn account_order(account: &Account, code: &str) -> (bool, String, bool, String, String) {
    (
        account.debit_destination.is_empty(),
        account.debit_destination.clone(),
        account.credit_destination.is_empty(),
        account.credit_destination.clone(),
        code.to_owned(),
    )
}

fn write_row(
    writer: &mut csv::Writer<impl Write>,
    record_type: &str,
    key: (usize, &str, &str, &str),
    totals: Totals,
    accounts: &HashMap<String, Account>,
    centers: &BTreeMap<String, String>,
    selection: &Selection<'_>,
) -> Result<(), Box<dyn Error>> {
    let (digits, group, account_code, center_code) = key;
    let account = accounts.get(account_code);
    let (net_debit, net_credit) = totals.net()?;
    writer.write_record([
        record_type.to_owned(),
        "partial".to_owned(),
        selection.currency.to_owned(),
        selection.period_start.to_owned(),
        selection.period_end.to_owned(),
        selection.account_start.to_owned(),
        selection.account_end.to_owned(),
        selection.breakdown.to_owned(),
        selection.consolidate_class6.to_owned(),
        selection.page_break.to_owned(),
        digits.to_string(),
        group.to_owned(),
        account_code.to_owned(),
        account.map(|value| value.name.clone()).unwrap_or_default(),
        center_code.to_owned(),
        centers.get(center_code).cloned().unwrap_or_default(),
        account
            .map(|value| value.debit_destination.clone())
            .unwrap_or_default(),
        account
            .map(|value| value.credit_destination.clone())
            .unwrap_or_default(),
        money(totals.debit),
        money(totals.credit),
        money(net_debit),
        money(net_credit),
    ])?;
    Ok(())
}
