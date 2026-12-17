use crate::{
    contabilidad::importes::{cents, money},
    contabilidad::{anexos, centros_costo, comprobantes, plan_de_cuentas},
    vouchers::{self, column},
};
use std::{
    collections::{BTreeMap, HashMap},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

const HEADERS: [&str; 39] = [
    "record_type",
    "parity",
    "mode",
    "currency",
    "reference_annex_type",
    "filter_annex_start",
    "filter_annex_end",
    "filter_cost_center_start",
    "filter_cost_center_end",
    "filter_account_start",
    "filter_account_end",
    "filter_date_start",
    "filter_date_end",
    "range_date_start",
    "range_date_end",
    "reference_annex",
    "reference_annex_name",
    "cost_center",
    "cost_center_name",
    "account",
    "account_name",
    "date",
    "month",
    "subjournal",
    "voucher",
    "sequence",
    "document_type",
    "document_number",
    "document_date",
    "due_date",
    "glosa",
    "side",
    "amount",
    "range_balance",
    "group_debit",
    "group_credit",
    "group_balance",
    "annex",
    "annex_name",
];

#[derive(Clone, Copy)]
pub struct Selection<'a> {
    pub annex_type: &'a str,
    pub annex_start: &'a str,
    pub annex_end: &'a str,
    pub cost_center_start: &'a str,
    pub cost_center_end: &'a str,
    pub account_start: &'a str,
    pub account_end: &'a str,
    pub date_start: &'a str,
    pub date_end: &'a str,
    pub currency: &'a str,
    pub mode: &'a str,
}

struct Account {
    name: String,
    kind: String,
    annex_type: String,
    reference_annex_type: String,
}

struct VoucherState {
    date: String,
    status: String,
}

struct Movement {
    source_row: usize,
    reference_annex: String,
    reference_annex_name: String,
    annex: String,
    annex_name: String,
    cost_center: String,
    cost_center_name: String,
    account: String,
    account_name: String,
    date: String,
    subjournal: String,
    voucher: String,
    sequence: String,
    document_type: String,
    document_number: String,
    document_date: String,
    due_date: String,
    glosa: String,
    side: String,
    amount: i128,
}

#[derive(Clone, Copy, Default)]
struct Totals {
    debit: i128,
    credit: i128,
    balance: i128,
}

impl Totals {
    fn add(&mut self, side: &str, amount: i128) -> Result<(), Box<dyn Error>> {
        match side {
            "D" => {
                self.debit = self
                    .debit
                    .checked_add(amount)
                    .ok_or("debit total overflow")?;
                self.balance = self
                    .balance
                    .checked_add(amount)
                    .ok_or("running balance overflow")?;
            }
            "H" => {
                self.credit = self
                    .credit
                    .checked_add(amount)
                    .ok_or("credit total overflow")?;
                self.balance = self
                    .balance
                    .checked_sub(amount)
                    .ok_or("running balance overflow")?;
            }
            _ => return Err("side must be D or H".into()),
        }
        Ok(())
    }

    fn add_totals(&mut self, other: Self) -> Result<(), Box<dyn Error>> {
        self.debit = self
            .debit
            .checked_add(other.debit)
            .ok_or("debit total overflow")?;
        self.credit = self
            .credit
            .checked_add(other.credit)
            .ok_or("credit total overflow")?;
        self.balance = self
            .balance
            .checked_add(other.balance)
            .ok_or("running balance overflow")?;
        Ok(())
    }
}

pub fn emitir(
    states_path: &Path,
    journal_path: &Path,
    accounts_path: &Path,
    annexes_path: &Path,
    cost_centers_path: &Path,
    selection: Selection<'_>,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate_selection(selection)?;
    let effective = effective_dates(selection);
    let journal_data = fs::read(journal_path)?;
    let accounts_data = fs::read(accounts_path)?;
    let annexes_data = fs::read(annexes_path)?;
    let centers_data = fs::read(cost_centers_path)?;
    let details = comprobantes::translate_journal(&journal_data)?;
    let chart = comprobantes::translate_accounts(&accounts_data)?;
    if !crate::vouchers::check_bytes(&details, &chart, std::io::sink())? {
        return Err("unbalanced voucher; run journal-check for details".into());
    }

    let accounts = load_accounts(&accounts_data)?;
    validate_account_range(selection, &accounts)?;
    let annexes = anexos::load_report_identities(&annexes_data)?;
    validate_annex_range(selection, &accounts, &annexes)?;
    let centers = centros_costo::load_centers(&centers_data)?;
    validate_center_range(selection, &centers)?;
    let states = load_states(states_path)?;
    validate_source_vouchers(
        states_path,
        journal_path,
        &states,
        &effective.start,
        &effective.end,
    )?;
    let mut movements = load_movements(
        &journal_data,
        &accounts,
        &annexes,
        &centers,
        &states,
        selection,
        &effective,
    )?;
    movements.sort_by(|left, right| {
        (
            &left.reference_annex,
            &left.cost_center,
            &left.account,
            &left.date,
            &left.subjournal,
            &left.voucher,
            &left.sequence,
            left.source_row,
        )
            .cmp(&(
                &right.reference_annex,
                &right.cost_center,
                &right.account,
                &right.date,
                &right.subjournal,
                &right.voucher,
                &right.sequence,
                right.source_row,
            ))
    });
    write_report(&mut out, &movements, selection, &effective)
}

struct DateRange {
    start: String,
    end: String,
}

fn validate_selection(selection: Selection<'_>) -> Result<(), Box<dyn Error>> {
    if selection.annex_type.len() != 1
        || !selection
            .annex_type
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric())
    {
        return Err("reference annex type must be one alphanumeric character".into());
    }
    for (value, label, max_len) in [
        (selection.annex_start, "start annex", 18),
        (selection.annex_end, "end annex", 18),
        (selection.cost_center_start, "start cost center", 6),
        (selection.cost_center_end, "end cost center", 6),
        (selection.account_start, "start account", 8),
        (selection.account_end, "end account", 8),
    ] {
        validate_bound(value, label, max_len)?;
    }
    for (start, end, label) in [
        (selection.annex_start, selection.annex_end, "annex"),
        (
            selection.cost_center_start,
            selection.cost_center_end,
            "cost center",
        ),
        (selection.account_start, selection.account_end, "account"),
    ] {
        validate_range(start, end, label)?;
    }
    for (label, date) in [
        ("start date", selection.date_start),
        ("end date", selection.date_end),
    ] {
        if !comprobantes::valid_date(date) {
            return Err(format!("{label} must be YYYY-MM-DD").into());
        }
    }
    if selection.date_start > selection.date_end {
        return Err("date range start must not be after end".into());
    }
    if &selection.date_start[..4] != &selection.date_end[..4] {
        return Err("CTANRE02 period must stay within one calendar year".into());
    }
    if !matches!(selection.currency, "MN" | "US") {
        return Err("currency must be MN or US".into());
    }
    if !matches!(selection.mode, "anual" | "acumulado") {
        return Err("mode must be anual or acumulado".into());
    }
    Ok(())
}

fn validate_bound(value: &str, label: &str, max_len: usize) -> Result<(), Box<dyn Error>> {
    if value == "-" {
        return Ok(());
    }
    if value.is_empty()
        || value.trim() != value
        || value.chars().count() > max_len
        || value.chars().any(char::is_control)
    {
        return Err(format!(
            "{label} must be - or an unpadded code of at most {max_len} characters"
        )
        .into());
    }
    Ok(())
}

fn validate_range(start: &str, end: &str, label: &str) -> Result<(), Box<dyn Error>> {
    if start != "-" && end != "-" && start > end {
        return Err(format!("{label} range start must not be after end").into());
    }
    Ok(())
}

fn in_range(value: &str, start: &str, end: &str) -> bool {
    (start == "-" || value >= start) && (end == "-" || value <= end)
}

fn effective_dates(selection: Selection<'_>) -> DateRange {
    if selection.mode == "anual" {
        return DateRange {
            start: selection.date_start.to_owned(),
            end: selection.date_end.to_owned(),
        };
    }
    let year = &selection.date_end[..4];
    DateRange {
        start: format!("{year}-01-01"),
        end: selection.date_end.to_owned(),
    }
}

fn load_accounts(data: &[u8]) -> Result<BTreeMap<String, Account>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let code = column(&headers, "code")?;
    let name = column(&headers, "name")?;
    let kind = column(&headers, "type")?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let settings = plan_de_cuentas::load_account_settings(data)?;
    let mut accounts = BTreeMap::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let row_number = index + 2;
        if row.len() != headers.len() {
            return Err(
                format!("row {row_number}: account row has the wrong number of columns").into(),
            );
        }
        if let Some(deleted_column) = deleted_column
            && vouchers::deleted(&row[deleted_column])?
        {
            continue;
        }
        let account_code = row[code].trim();
        let account_name = row[name].trim();
        let account_kind = row[kind].trim();
        if account_code.is_empty() || account_name.is_empty() || account_kind.is_empty() {
            return Err(
                format!("row {row_number}: account code, name, and type are required").into(),
            );
        }
        let settings = settings
            .get(account_code)
            .ok_or_else(|| format!("row {row_number}: missing settings for {account_code}"))?;
        if accounts
            .insert(
                account_code.to_owned(),
                Account {
                    name: account_name.to_owned(),
                    kind: account_kind.to_owned(),
                    annex_type: settings.annex_type.clone(),
                    reference_annex_type: settings.reference_annex_type.clone(),
                },
            )
            .is_some()
        {
            return Err(format!("duplicate account {account_code}").into());
        }
    }
    Ok(accounts)
}

fn validate_account_range(
    selection: Selection<'_>,
    accounts: &BTreeMap<String, Account>,
) -> Result<(), Box<dyn Error>> {
    for account in [selection.account_start, selection.account_end] {
        if account != "-" && !accounts.contains_key(account) {
            return Err(format!("unknown account {account}").into());
        }
    }
    Ok(())
}

fn validate_annex_range(
    selection: Selection<'_>,
    accounts: &BTreeMap<String, Account>,
    annexes: &BTreeMap<(String, String), anexos::ReportIdentity>,
) -> Result<(), Box<dyn Error>> {
    if !accounts
        .values()
        .any(|account| account.reference_annex_type == selection.annex_type)
    {
        return Err(format!(
            "no account uses reference annex type {}",
            selection.annex_type
        )
        .into());
    }
    if !annexes.keys().any(|(kind, _)| kind == selection.annex_type) {
        return Err(format!("unknown reference annex type {}", selection.annex_type).into());
    }
    for (label, annex) in [
        ("start", selection.annex_start),
        ("end", selection.annex_end),
    ] {
        if annex != "-"
            && !annexes.contains_key(&(selection.annex_type.to_owned(), annex.to_owned()))
        {
            return Err(format!("unknown {label} reference annex {annex}").into());
        }
    }
    Ok(())
}

fn validate_center_range(
    selection: Selection<'_>,
    centers: &BTreeMap<String, String>,
) -> Result<(), Box<dyn Error>> {
    for (label, center) in [
        ("start", selection.cost_center_start),
        ("end", selection.cost_center_end),
    ] {
        if center != "-" && !centers.contains_key(center) {
            return Err(format!("unknown {label} cost center {center}").into());
        }
    }
    Ok(())
}

fn load_states(
    path: &Path,
) -> Result<HashMap<(String, String, String), VoucherState>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let date = column(&headers, "date")?;
    let subjournal = column(&headers, "subjournal")?;
    let voucher = column(&headers, "voucher")?;
    let status = column(&headers, "status")?;
    let finalized_hash = column(&headers, "finalized_hash")?;
    let mut states = HashMap::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let row_number = index + 2;
        if row.len() != headers.len() {
            return Err(
                format!("row {row_number}: state row has the wrong number of columns").into(),
            );
        }
        let key = (
            row[date].to_owned(),
            row[subjournal].to_owned(),
            row[voucher].to_owned(),
        );
        let state = row[status].to_owned();
        let hash = row[finalized_hash].to_owned();
        if key.0.is_empty()
            || key.1.is_empty()
            || key.2.is_empty()
            || !comprobantes::valid_date(&key.0)
            || !matches!(state.as_str(), "P" | "F")
            || (state == "P" && !hash.is_empty())
            || (state == "F" && hash.is_empty())
        {
            return Err(format!("row {row_number}: invalid voucher status row").into());
        }
        if states
            .insert(
                key.clone(),
                VoucherState {
                    date: key.0.clone(),
                    status: state,
                },
            )
            .is_some()
        {
            return Err(format!("duplicate voucher status {}/{}/{}", key.0, key.1, key.2).into());
        }
    }
    Ok(states)
}

fn validate_source_vouchers(
    states_path: &Path,
    journal_path: &Path,
    states: &HashMap<(String, String, String), VoucherState>,
    date_start: &str,
    date_end: &str,
) -> Result<(), Box<dyn Error>> {
    let first_month = &date_start[..7];
    let last_month = &date_end[..7];
    let mut ranges = BTreeMap::<String, (String, String)>::new();
    for ((_, _, voucher), state) in states {
        if &state.date[..7] >= first_month && &state.date[..7] <= last_month {
            extend_voucher_range(&mut ranges, &state.date[..7], voucher);
        }
    }
    let mut reader = csv::Reader::from_path(journal_path)?;
    let headers = reader.headers()?.clone();
    let date = column(&headers, "date")?;
    let voucher = column(&headers, "voucher")?;
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let row_number = index + 2;
        let row_date = row.get(date).ok_or("missing voucher date")?;
        if !comprobantes::valid_date(row_date) {
            return Err(format!("row {row_number}: invalid voucher date").into());
        }
        if &row_date[..7] < first_month || &row_date[..7] > last_month {
            continue;
        }
        let voucher = row.get(voucher).ok_or("missing voucher number")?;
        if voucher.is_empty() {
            return Err(format!("row {row_number}: missing voucher number").into());
        }
        extend_voucher_range(&mut ranges, &row_date[..7], voucher);
    }
    for (month, (start, end)) in ranges {
        comprobantes::relacion::por_mes(
            states_path,
            journal_path,
            &month,
            "todos",
            &start,
            &end,
            std::io::sink(),
        )?;
    }
    Ok(())
}

fn extend_voucher_range(
    ranges: &mut BTreeMap<String, (String, String)>,
    month: &str,
    voucher: &str,
) {
    ranges
        .entry(month.to_owned())
        .and_modify(|(start, end)| {
            if voucher < start.as_str() {
                *start = voucher.to_owned();
            }
            if voucher > end.as_str() {
                *end = voucher.to_owned();
            }
        })
        .or_insert_with(|| (voucher.to_owned(), voucher.to_owned()));
}

fn load_movements(
    journal: &[u8],
    accounts: &BTreeMap<String, Account>,
    annexes: &BTreeMap<(String, String), anexos::ReportIdentity>,
    centers: &BTreeMap<String, String>,
    states: &HashMap<(String, String, String), VoucherState>,
    selection: Selection<'_>,
    effective: &DateRange,
) -> Result<Vec<Movement>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(journal);
    let headers = reader.headers()?.clone();
    let date = column(&headers, "date")?;
    let subjournal = column(&headers, "subjournal")?;
    let voucher = column(&headers, "voucher")?;
    let account = column(&headers, "account")?;
    let currency = column(&headers, "currency")?;
    let side = column(&headers, "side")?;
    let amount = column(&headers, "amount")?;
    let regular_annex = column(&headers, "annex")?;
    let annex = column(&headers, "reference_annex")?;
    let cost_center = column(&headers, "cost_center")?;
    let sequence = optional_column(&headers, "sequence");
    let document_type = optional_column(&headers, "document_type");
    let document_number = optional_column(&headers, "document_number");
    let document_date = optional_column(&headers, "document_date");
    let due_date = optional_column(&headers, "due_date");
    let glosa = optional_column(&headers, "memo").or_else(|| optional_column(&headers, "glosa"));
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let mut movements = Vec::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let row_number = index + 2;
        if row.len() != headers.len() {
            return Err(
                format!("row {row_number}: journal row has the wrong number of columns").into(),
            );
        }
        if vouchers::journal_row_is_deleted(&row, deleted_column, row_number)? {
            continue;
        }
        let posting_date = row[date].trim();
        if posting_date < effective.start.as_str() || posting_date > effective.end.as_str() {
            continue;
        }
        let account_code = row[account].trim();
        if !in_range(account_code, selection.account_start, selection.account_end) {
            continue;
        }
        let account_info = accounts
            .get(account_code)
            .ok_or_else(|| format!("row {row_number}: unknown account {account_code}"))?;
        if account_info.kind == "X" || account_info.reference_annex_type != selection.annex_type {
            continue;
        }
        let annex_code = row[annex].trim();
        if annex_code.is_empty()
            || !in_range(annex_code, selection.annex_start, selection.annex_end)
        {
            continue;
        }
        let annex_identity = annexes
            .get(&(selection.annex_type.to_owned(), annex_code.to_owned()))
            .ok_or_else(|| format!("row {row_number}: unknown reference annex {annex_code}"))?;
        let regular_annex_code = row[regular_annex].trim();
        let regular_annex_name = if regular_annex_code.is_empty() {
            String::new()
        } else {
            if account_info.annex_type.is_empty() {
                return Err(format!(
                    "row {row_number}: account {account_code} has no regular annex type"
                )
                .into());
            }
            annexes
                .get(&(
                    account_info.annex_type.clone(),
                    regular_annex_code.to_owned(),
                ))
                .ok_or_else(|| {
                    format!("row {row_number}: unknown regular annex {regular_annex_code}")
                })?
                .name
                .clone()
        };
        let center_code = row[cost_center].trim();
        if center_code.is_empty() {
            if selection.cost_center_start != "-" || selection.cost_center_end != "-" {
                continue;
            }
        } else if !in_range(
            center_code,
            selection.cost_center_start,
            selection.cost_center_end,
        ) {
            continue;
        }
        let center_name = if center_code.is_empty() {
            "".to_owned()
        } else {
            centers
                .get(center_code)
                .ok_or_else(|| format!("row {row_number}: unknown cost center {center_code}"))?
                .clone()
        };
        let voucher_date = row[date].trim();
        if !comprobantes::valid_date(voucher_date) {
            return Err(format!("row {row_number}: invalid voucher date").into());
        }
        let subjournal_code = row[subjournal].trim().to_owned();
        let voucher_code = row[voucher].trim().to_owned();
        let state = states
            .get(&(
                voucher_date.to_owned(),
                subjournal_code.clone(),
                voucher_code.clone(),
            ))
            .ok_or_else(|| format!("row {row_number}: missing voucher status"))?;
        if state.date != voucher_date {
            return Err(
                format!("row {row_number}: voucher status date does not match detail").into(),
            );
        }
        if state.status != "F" {
            continue;
        }
        let currency_code = row[currency].trim();
        if !matches!(currency_code, "MN" | "US") {
            return Err(format!("row {row_number}: currency must be MN or US").into());
        }
        if currency_code != selection.currency {
            continue;
        }
        let side_code = match row[side].trim() {
            "D" | "+" => "D",
            "H" | "-" => "H",
            _ => return Err(format!("row {row_number}: invalid debit/credit side").into()),
        };
        let amount_value = cents(row[amount].trim())
            .map_err(|error| format!("row {row_number}: invalid amount: {error}"))?;
        if amount_value < 0 {
            return Err(format!("row {row_number}: amount must not be negative").into());
        }
        movements.push(Movement {
            source_row: row_number,
            reference_annex: annex_code.to_owned(),
            reference_annex_name: annex_identity.name.clone(),
            annex: regular_annex_code.to_owned(),
            annex_name: regular_annex_name,
            cost_center: center_code.to_owned(),
            cost_center_name: center_name,
            account: account_code.to_owned(),
            account_name: account_info.name.clone(),
            date: voucher_date.to_owned(),
            subjournal: subjournal_code,
            voucher: voucher_code,
            sequence: value_at(&row, sequence).trim().to_owned(),
            document_type: value_at(&row, document_type).trim().to_owned(),
            document_number: value_at(&row, document_number).trim().to_owned(),
            document_date: value_at(&row, document_date).trim().to_owned(),
            due_date: value_at(&row, due_date).trim().to_owned(),
            glosa: value_at(&row, glosa).trim().to_owned(),
            side: side_code.to_owned(),
            amount: amount_value,
        });
    }
    Ok(movements)
}

fn write_report(
    out: &mut impl Write,
    movements: &[Movement],
    selection: Selection<'_>,
    effective: &DateRange,
) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(Vec::new());
    writer.write_record(HEADERS)?;
    writer.write_record(criteria_row(selection, effective))?;
    let mut groups = BTreeMap::<(String, String, String), Vec<&Movement>>::new();
    for movement in movements {
        groups
            .entry((
                movement.reference_annex.clone(),
                movement.cost_center.clone(),
                movement.account.clone(),
            ))
            .or_default()
            .push(movement);
    }
    let mut grand = Totals::default();
    for ((annex, center, account), entries) in groups {
        let first = entries.first().ok_or("empty CTANRE02 group")?;
        let mut totals = Totals::default();
        let mut monthly = BTreeMap::<String, Totals>::new();
        for movement in &entries {
            totals.add(&movement.side, movement.amount)?;
            let month = &movement.date[..7];
            monthly
                .entry(month.to_owned())
                .or_default()
                .add(&movement.side, movement.amount)?;
            writer.write_record(detail_row(movement, totals))?;
        }
        if selection.mode == "anual" {
            for (month, month_totals) in monthly {
                writer.write_record(summary_row(
                    "month_total",
                    &annex,
                    &first.reference_annex_name,
                    &center,
                    &first.cost_center_name,
                    &account,
                    &first.account_name,
                    &month,
                    month_totals,
                ))?;
            }
        }
        writer.write_record(summary_row(
            "group_total",
            &annex,
            &first.reference_annex_name,
            &center,
            &first.cost_center_name,
            &account,
            &first.account_name,
            "TOTAL",
            totals,
        ))?;
        grand.add_totals(totals)?;
    }
    writer.write_record(summary_row(
        "grand_total",
        "",
        "",
        "",
        "",
        "",
        "TOTAL GENERAL",
        "",
        grand,
    ))?;
    writer.flush()?;
    out.write_all(&writer.into_inner()?)?;
    Ok(())
}

fn criteria_row(selection: Selection<'_>, effective: &DateRange) -> Vec<String> {
    let mut row = vec![String::new(); HEADERS.len()];
    row[0] = "criteria".to_owned();
    row[1] = "partial".to_owned();
    row[2] = selection.mode.to_owned();
    row[3] = selection.currency.to_owned();
    row[4] = selection.annex_type.to_owned();
    row[5] = selection.annex_start.to_owned();
    row[6] = selection.annex_end.to_owned();
    row[7] = selection.cost_center_start.to_owned();
    row[8] = selection.cost_center_end.to_owned();
    row[9] = selection.account_start.to_owned();
    row[10] = selection.account_end.to_owned();
    row[11] = selection.date_start.to_owned();
    row[12] = selection.date_end.to_owned();
    row[13] = effective.start.to_owned();
    row[14] = effective.end.to_owned();
    row
}

fn detail_row(movement: &Movement, totals: Totals) -> Vec<String> {
    let mut row = vec![String::new(); HEADERS.len()];
    row[0] = "detail".to_owned();
    row[1] = "partial".to_owned();
    row[15] = movement.reference_annex.clone();
    row[16] = movement.reference_annex_name.clone();
    row[17] = movement.cost_center.clone();
    row[18] = movement.cost_center_name.clone();
    row[19] = movement.account.clone();
    row[20] = movement.account_name.clone();
    row[21] = movement.date.clone();
    row[22] = movement.date[..7].to_owned();
    row[23] = movement.subjournal.clone();
    row[24] = movement.voucher.clone();
    row[25] = movement.sequence.clone();
    row[26] = movement.document_type.clone();
    row[27] = movement.document_number.clone();
    row[28] = movement.document_date.clone();
    row[29] = movement.due_date.clone();
    row[30] = movement.glosa.clone();
    row[31] = movement.side.clone();
    row[32] = money(movement.amount);
    row[33] = money(totals.balance);
    row[37] = movement.annex.clone();
    row[38] = movement.annex_name.clone();
    row
}

fn summary_row(
    record_type: &str,
    annex: &str,
    annex_name: &str,
    center: &str,
    center_name: &str,
    account: &str,
    account_name: &str,
    month: &str,
    totals: Totals,
) -> Vec<String> {
    let mut row = vec![String::new(); HEADERS.len()];
    row[0] = record_type.to_owned();
    row[1] = "partial".to_owned();
    row[15] = annex.to_owned();
    row[16] = annex_name.to_owned();
    row[17] = center.to_owned();
    row[18] = center_name.to_owned();
    row[19] = account.to_owned();
    row[20] = account_name.to_owned();
    row[22] = month.to_owned();
    row[34] = money(totals.debit);
    row[35] = money(totals.credit);
    row[36] = money(totals.balance);
    row
}

fn optional_column(headers: &csv::StringRecord, name: &str) -> Option<usize> {
    headers.iter().position(|header| header == name)
}

fn value_at(row: &csv::StringRecord, index: Option<usize>) -> &str {
    index
        .map(|index| row.get(index).unwrap_or(""))
        .unwrap_or("")
}
