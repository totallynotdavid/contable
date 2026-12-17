use crate::{
    contabilidad::importes::{cents, money},
    contabilidad::{anexos, comprobantes, plan_de_cuentas},
    vouchers::{self, column},
};
use std::{
    collections::{BTreeMap, HashMap},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

const HEADERS: [&str; 28] = [
    "record_type",
    "parity",
    "annex_type",
    "annex_start",
    "annex_end",
    "date_start",
    "date_end",
    "account_start",
    "account_end",
    "glosa_mode",
    "reference_annex",
    "reference_annex_name",
    "account",
    "account_name",
    "date",
    "subjournal",
    "voucher",
    "sequence",
    "annex",
    "document_type",
    "document_number",
    "document_date",
    "cost_center",
    "glosa",
    "mn_debit",
    "mn_credit",
    "us_debit",
    "us_credit",
];

#[derive(Clone, Copy)]
pub struct Selection<'a> {
    pub annex_type: &'a str,
    pub annex_start: &'a str,
    pub annex_end: &'a str,
    pub date_start: &'a str,
    pub date_end: &'a str,
    pub account_start: &'a str,
    pub account_end: &'a str,
    pub glosa_mode: &'a str,
}

struct Account {
    name: String,
    kind: String,
    reference_annex_type: String,
}

struct Movement {
    source_row: usize,
    reference_annex: String,
    reference_annex_name: String,
    account: String,
    account_name: String,
    date: String,
    subjournal: String,
    voucher: String,
    sequence: String,
    annex: String,
    document_type: String,
    document_number: String,
    document_date: String,
    cost_center: String,
    glosa: String,
    currency: String,
    debit: i128,
    credit: i128,
}

struct VoucherState {
    date: String,
    status: String,
    description: String,
}

#[derive(Clone, Copy, Default)]
struct CurrencyTotals {
    debit: i128,
    credit: i128,
}

#[derive(Clone, Copy, Default)]
struct Totals {
    mn: CurrencyTotals,
    us: CurrencyTotals,
}

impl CurrencyTotals {
    fn add(&mut self, debit: i128, credit: i128) -> Result<(), Box<dyn Error>> {
        self.debit = self
            .debit
            .checked_add(debit)
            .ok_or("debit total overflow")?;
        self.credit = self
            .credit
            .checked_add(credit)
            .ok_or("credit total overflow")?;
        Ok(())
    }
}

impl Totals {
    fn add_movement(&mut self, movement: &Movement) -> Result<(), Box<dyn Error>> {
        match movement.currency.as_str() {
            "MN" => self.mn.add(movement.debit, movement.credit),
            "US" => self.us.add(movement.debit, movement.credit),
            _ => Err("currency must be MN or US".into()),
        }
    }

    fn add_totals(&mut self, other: Self) -> Result<(), Box<dyn Error>> {
        self.mn.add(other.mn.debit, other.mn.credit)?;
        self.us.add(other.us.debit, other.us.credit)
    }
}

pub fn emitir(
    states_path: &Path,
    journal_path: &Path,
    accounts_path: &Path,
    annexes_path: &Path,
    selection: Selection<'_>,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate_selection(selection)?;
    let journal_data = fs::read(journal_path)?;
    let accounts_data = fs::read(accounts_path)?;
    let annexes_data = fs::read(annexes_path)?;
    let details = comprobantes::translate_journal(&journal_data)?;
    let chart = comprobantes::translate_accounts(&accounts_data)?;
    if !vouchers::check_bytes(&details, &chart, std::io::sink())? {
        return Err("unbalanced voucher; run journal-check for details".into());
    }

    let accounts = load_accounts(&accounts_data)?;
    for account in [selection.account_start, selection.account_end] {
        if !accounts.contains_key(account) {
            return Err(format!("unknown account {account}").into());
        }
    }
    let annexes = anexos::load_report_identities(&annexes_data)?;
    validate_annex_range(selection, &annexes)?;
    let states = load_states(states_path, selection.glosa_mode == "principal")?;
    validate_source_vouchers(states_path, journal_path, &states, selection)?;
    let mut movements = load_movements(&journal_data, &accounts, &annexes, &states, selection)?;
    movements.sort_by(|left, right| {
        (
            &left.reference_annex,
            &left.account,
            &left.date,
            left.source_row,
        )
            .cmp(&(
                &right.reference_annex,
                &right.account,
                &right.date,
                right.source_row,
            ))
    });
    write_report(&mut out, &movements, selection)
}

fn validate_selection(selection: Selection<'_>) -> Result<(), Box<dyn Error>> {
    if selection.annex_type.len() != 1
        || !selection
            .annex_type
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric())
    {
        return Err("annex type must be one alphanumeric character".into());
    }
    for (value, label, max_len) in [
        (selection.annex_start, "start annex", 18),
        (selection.annex_end, "end annex", 18),
        (selection.account_start, "start account", 8),
        (selection.account_end, "end account", 8),
    ] {
        validate_code(value, label, max_len)?;
    }
    if selection.annex_start > selection.annex_end {
        return Err("annex range start must not be after end".into());
    }
    if selection.account_start > selection.account_end {
        return Err("account range start must not be after end".into());
    }
    if !matches!(selection.glosa_mode, "principal" | "movimiento") {
        return Err("glosa mode must be principal or movimiento".into());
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
    Ok(())
}

fn validate_code(value: &str, label: &str, max_len: usize) -> Result<(), Box<dyn Error>> {
    if value.is_empty()
        || value.trim() != value
        || value.chars().count() > max_len
        || value.chars().any(char::is_control)
    {
        return Err(
            format!("{label} must be an unpadded code of at most {max_len} characters").into(),
        );
    }
    Ok(())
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
        if let Some(deleted_column) = deleted_column
            && vouchers::deleted(row.get(deleted_column).unwrap_or_default())?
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
        let account_settings = settings
            .get(account_code)
            .ok_or_else(|| format!("row {row_number}: missing settings for {account_code}"))?;
        if accounts
            .insert(
                account_code.to_owned(),
                Account {
                    name: account_name.to_owned(),
                    kind: account_kind.to_owned(),
                    reference_annex_type: account_settings.reference_annex_type.clone(),
                },
            )
            .is_some()
        {
            return Err(format!("duplicate account {account_code}").into());
        }
    }
    Ok(accounts)
}

fn validate_annex_range(
    selection: Selection<'_>,
    annexes: &BTreeMap<(String, String), anexos::ReportIdentity>,
) -> Result<(), Box<dyn Error>> {
    if !annexes
        .keys()
        .any(|(annex_type, _)| annex_type == selection.annex_type)
    {
        return Err(format!("unknown annex type {}", selection.annex_type).into());
    }
    for annex in [selection.annex_start, selection.annex_end] {
        if !annexes.contains_key(&(selection.annex_type.to_owned(), annex.to_owned())) {
            return Err(format!("unknown annex {}/{}", selection.annex_type, annex).into());
        }
    }
    Ok(())
}

fn load_states(
    path: &Path,
    require_description: bool,
) -> Result<HashMap<(String, String, String), VoucherState>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let date = column(&headers, "date")?;
    let subjournal = column(&headers, "subjournal")?;
    let voucher = column(&headers, "voucher")?;
    let status = column(&headers, "status")?;
    let finalized_hash = column(&headers, "finalized_hash")?;
    let description = optional_column(&headers, "description");
    if require_description && description.is_none() {
        return Err("states CSV needs description for principal glosa".into());
    }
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
        let state_code = row[status].to_owned();
        let hash = row[finalized_hash].to_owned();
        if key.0.is_empty()
            || key.1.is_empty()
            || key.2.is_empty()
            || !comprobantes::valid_date(&row[date])
            || !matches!(state_code.as_str(), "P" | "F")
            || (state_code == "P" && !hash.is_empty())
            || (state_code == "F" && hash.is_empty())
        {
            return Err(format!("row {row_number}: invalid voucher status row").into());
        }
        let state = VoucherState {
            date: row[date].to_owned(),
            status: state_code,
            description: value_at(&row, description).trim().to_owned(),
        };
        if states.insert(key.clone(), state).is_some() {
            return Err(format!("duplicate voucher status {}/{}/{}", key.0, key.1, key.2).into());
        }
    }
    Ok(states)
}

fn validate_source_vouchers(
    states_path: &Path,
    journal_path: &Path,
    states: &HashMap<(String, String, String), VoucherState>,
    selection: Selection<'_>,
) -> Result<(), Box<dyn Error>> {
    let first_month = &selection.date_start[..7];
    let last_month = &selection.date_end[..7];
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
        let voucher_number = row.get(voucher).ok_or("missing voucher number")?;
        if voucher_number.is_empty() {
            return Err(format!("row {row_number}: missing voucher number").into());
        }
        extend_voucher_range(&mut ranges, &row_date[..7], voucher_number);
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
    states: &HashMap<(String, String, String), VoucherState>,
    selection: Selection<'_>,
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
    let reference_annex = column(&headers, "reference_annex")?;
    let sequence = optional_column(&headers, "sequence");
    let regular_annex = optional_column(&headers, "annex");
    let document_type = optional_column(&headers, "document_type");
    let document_number = optional_column(&headers, "document_number");
    let document_date = optional_column(&headers, "document_date");
    let cost_center = optional_column(&headers, "cost_center");
    let movement_glosa =
        optional_column(&headers, "memo").or_else(|| optional_column(&headers, "glosa"));
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    if selection.glosa_mode == "movimiento" && movement_glosa.is_none() {
        return Err("journal CSV needs memo or glosa for movement glosa".into());
    }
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
        let account_code = row[account].trim();
        if account_code < selection.account_start || account_code > selection.account_end {
            continue;
        }
        let account_info = accounts
            .get(account_code)
            .ok_or_else(|| format!("row {row_number}: unknown account {account_code}"))?;
        if account_info.kind == "X" || account_info.reference_annex_type != selection.annex_type {
            continue;
        }
        let posting_date = row[date].trim();
        if !comprobantes::valid_date(posting_date) {
            return Err(format!("row {row_number}: invalid voucher date").into());
        }
        if posting_date < selection.date_start || posting_date > selection.date_end {
            continue;
        }
        let subjournal_code = row[subjournal].trim().to_owned();
        let voucher_code = row[voucher].trim().to_owned();
        let state = states
            .get(&(
                posting_date.to_owned(),
                subjournal_code.clone(),
                voucher_code.clone(),
            ))
            .ok_or_else(|| format!("row {row_number}: missing voucher status"))?;
        if state.status != "F" {
            continue;
        }
        let annex_code = row[reference_annex].trim();
        if annex_code.is_empty() {
            return Err(format!("row {row_number}: missing reference annex").into());
        }
        if annex_code < selection.annex_start || annex_code > selection.annex_end {
            continue;
        }
        let annex_identity = annexes
            .get(&(selection.annex_type.to_owned(), annex_code.to_owned()))
            .ok_or_else(|| format!("row {row_number}: unknown reference annex {annex_code}"))?;
        let raw_amount = cents(row[amount].trim())
            .map_err(|error| format!("row {row_number}: invalid amount: {error}"))?;
        let (debit, credit) = match row[side].trim() {
            "D" | "+" => (raw_amount, 0),
            "H" | "-" => (0, raw_amount),
            _ => return Err(format!("row {row_number}: invalid debit/credit side").into()),
        };
        if raw_amount < 0 {
            return Err(format!("row {row_number}: amount must not be negative").into());
        }
        let currency_code = row[currency].trim();
        if !matches!(currency_code, "MN" | "US") {
            return Err(format!("row {row_number}: currency must be MN or US").into());
        }
        if state.date != posting_date {
            return Err(
                format!("row {row_number}: voucher status date does not match detail").into(),
            );
        }
        let glosa = match selection.glosa_mode {
            "principal" => state.description.clone(),
            "movimiento" => value_at(&row, movement_glosa).trim().to_owned(),
            _ => return Err("glosa mode must be principal or movimiento".into()),
        };
        movements.push(Movement {
            source_row: row_number,
            reference_annex: annex_code.to_owned(),
            reference_annex_name: annex_identity.name.clone(),
            account: account_code.to_owned(),
            account_name: account_info.name.clone(),
            date: posting_date.to_owned(),
            subjournal: subjournal_code,
            voucher: voucher_code,
            sequence: value_at(&row, sequence).trim().to_owned(),
            annex: value_at(&row, regular_annex).trim().to_owned(),
            document_type: value_at(&row, document_type).trim().to_owned(),
            document_number: value_at(&row, document_number).trim().to_owned(),
            document_date: value_at(&row, document_date).trim().to_owned(),
            cost_center: value_at(&row, cost_center).trim().to_owned(),
            glosa,
            currency: currency_code.to_owned(),
            debit,
            credit,
        });
    }
    Ok(movements)
}

fn write_report(
    out: &mut impl Write,
    movements: &[Movement],
    selection: Selection<'_>,
) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(Vec::new());
    writer.write_record(HEADERS)?;
    writer.write_record(criteria_row(selection))?;
    let mut groups = BTreeMap::<(String, String), Vec<&Movement>>::new();
    for movement in movements {
        groups
            .entry((movement.reference_annex.clone(), movement.account.clone()))
            .or_default()
            .push(movement);
    }
    let mut grand = Totals::default();
    for ((annex, account), entries) in groups {
        let first = entries.first().ok_or("empty reference-annex group")?;
        let annex_name = first.reference_annex_name.clone();
        let account_name = first.account_name.clone();
        let mut period = Totals::default();
        for movement in entries.iter().copied() {
            period.add_movement(movement)?;
            writer.write_record(detail_row(movement))?;
        }
        grand.add_totals(period)?;
        writer.write_record(summary_row(
            "subtotal",
            &annex,
            &annex_name,
            &account,
            &account_name,
            "TOTAL CUENTA",
            period,
        ))?;
    }
    writer.write_record(summary_row(
        "grand_total",
        "",
        "TOTAL GENERAL",
        "",
        "",
        "",
        grand,
    ))?;
    writer.flush()?;
    out.write_all(&writer.into_inner()?)?;
    Ok(())
}

fn criteria_row(selection: Selection<'_>) -> Vec<String> {
    let mut row = vec![String::new(); HEADERS.len()];
    row[0] = "criteria".to_owned();
    row[1] = "partial".to_owned();
    row[2] = selection.annex_type.to_owned();
    row[3] = selection.annex_start.to_owned();
    row[4] = selection.annex_end.to_owned();
    row[5] = selection.date_start.to_owned();
    row[6] = selection.date_end.to_owned();
    row[7] = selection.account_start.to_owned();
    row[8] = selection.account_end.to_owned();
    row[9] = selection.glosa_mode.to_owned();
    row
}

fn detail_row(movement: &Movement) -> Vec<String> {
    let mut row = vec![String::new(); HEADERS.len()];
    row[0] = "detail".to_owned();
    row[1] = "partial".to_owned();
    row[10] = movement.reference_annex.clone();
    row[11] = movement.reference_annex_name.clone();
    row[12] = movement.account.clone();
    row[13] = movement.account_name.clone();
    row[14] = movement.date.clone();
    row[15] = movement.subjournal.clone();
    row[16] = movement.voucher.clone();
    row[17] = movement.sequence.clone();
    row[18] = movement.annex.clone();
    row[19] = movement.document_type.clone();
    row[20] = movement.document_number.clone();
    row[21] = movement.document_date.clone();
    row[22] = movement.cost_center.clone();
    row[23] = movement.glosa.clone();
    row[24] = money(if movement.currency == "MN" {
        movement.debit
    } else {
        0
    });
    row[25] = money(if movement.currency == "MN" {
        movement.credit
    } else {
        0
    });
    row[26] = money(if movement.currency == "US" {
        movement.debit
    } else {
        0
    });
    row[27] = money(if movement.currency == "US" {
        movement.credit
    } else {
        0
    });
    row
}

fn summary_row(
    record_type: &str,
    annex: &str,
    annex_name: &str,
    account: &str,
    account_name: &str,
    label: &str,
    period: Totals,
) -> Vec<String> {
    let mut row = vec![String::new(); HEADERS.len()];
    row[0] = record_type.to_owned();
    row[1] = "partial".to_owned();
    row[10] = annex.to_owned();
    row[11] = annex_name.to_owned();
    row[12] = account.to_owned();
    row[13] = account_name.to_owned();
    row[23] = label.to_owned();
    row[24] = money(period.mn.debit);
    row[25] = money(period.mn.credit);
    row[26] = money(period.us.debit);
    row[27] = money(period.us.credit);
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
