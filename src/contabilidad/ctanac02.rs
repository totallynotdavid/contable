use crate::{
    contabilidad::importes::money,
    contabilidad::{
        anexos, centros_costo,
        comprobantes::{self, JournalAmounts},
    },
    vouchers::{self, column},
};
use std::{
    collections::{BTreeMap, HashMap},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

const HEADERS: [&str; 31] = [
    "record_type",
    "parity",
    "annex_type",
    "annex",
    "annex_name",
    "cost_title",
    "cost_title_name",
    "cost_center",
    "cost_center_name",
    "account",
    "account_name",
    "document_date",
    "document_type",
    "document_number",
    "voucher_date",
    "subjournal",
    "voucher",
    "sequence",
    "glosa",
    "mn_amount",
    "us_amount",
    "filter_annex_type",
    "filter_annex",
    "filter_cost_title",
    "filter_cost_start",
    "filter_cost_end",
    "filter_account_start",
    "filter_account_end",
    "filter_date_start",
    "filter_date_end",
    "glosa_mode",
];

#[derive(Clone, Copy)]
pub struct Selection<'a> {
    pub annex_type: &'a str,
    pub annex: &'a str,
    pub cost_title: &'a str,
    pub cost_start: &'a str,
    pub cost_end: &'a str,
    pub account_start: &'a str,
    pub account_end: &'a str,
    pub date_start: &'a str,
    pub date_end: &'a str,
    pub glosa_mode: &'a str,
}

struct Account {
    name: String,
    kind: String,
    annex_type: String,
}

struct VoucherState {
    date: String,
    status: String,
    description: String,
}

type VoucherKey = (String, String, String);

struct Movement {
    source_row: usize,
    annex_type: String,
    annex: String,
    annex_name: String,
    cost_title: String,
    cost_title_name: String,
    cost_center: String,
    cost_center_name: String,
    account: String,
    account_name: String,
    document_date: String,
    document_type: String,
    document_number: String,
    voucher_date: String,
    subjournal: String,
    voucher: String,
    sequence: String,
    glosa: String,
    mn_amount: Option<i128>,
    us_amount: Option<i128>,
}

#[derive(Clone, Copy, Default)]
struct Totals {
    mn: i128,
    us: i128,
}

impl Totals {
    fn add(&mut self, mn: i128, us: i128) -> Result<(), Box<dyn Error>> {
        self.mn = self.mn.checked_add(mn).ok_or("CTANAC02 total overflow")?;
        self.us = self.us.checked_add(us).ok_or("CTANAC02 total overflow")?;
        Ok(())
    }
}

pub fn emitir(
    states_path: &Path,
    journal_path: &Path,
    accounts_path: &Path,
    annexes_path: &Path,
    cost_centers_path: &Path,
    general_tables_path: &Path,
    selection: Selection<'_>,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate_selection(&selection)?;
    let accounts = load_accounts(accounts_path)?;
    let centers = centros_costo::load_centers(&fs::read(cost_centers_path)?)?;
    validate_catalog_bounds(&selection, &accounts, &centers)?;
    let cost_title_name = load_cost_title(general_tables_path, selection.cost_title)?;
    let annexes = anexos::load_report_identities(&fs::read(annexes_path)?)?;
    let annex_key = (selection.annex_type.to_owned(), selection.annex.to_owned());
    let annex_name = annexes
        .get(&annex_key)
        .ok_or_else(|| format!("unknown annex {}/{}", selection.annex_type, selection.annex))?
        .name
        .clone();
    let states = load_states(states_path, selection.glosa_mode == "principal")?;
    validate_source_vouchers(
        states_path,
        journal_path,
        &states,
        selection.date_start,
        selection.date_end,
    )?;
    let movements = load_movements(
        journal_path,
        &accounts,
        &centers,
        &states,
        &selection,
        &annex_name,
        &cost_title_name,
    )?;
    write_report(
        &mut out,
        movements,
        &selection,
        &annex_name,
        &cost_title_name,
    )?;
    Ok(())
}

fn validate_selection(selection: &Selection<'_>) -> Result<(), Box<dyn Error>> {
    if selection.annex_type.len() != 1
        || !selection
            .annex_type
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric())
    {
        return Err("annex type must be one alphanumeric character".into());
    }
    validate_code(selection.annex, "annex", 18)?;
    validate_code(selection.cost_title, "Table 04 cost title", 18)?;
    validate_code(selection.cost_start, "start cost center", 6)?;
    validate_code(selection.cost_end, "end cost center", 6)?;
    if selection.cost_start > selection.cost_end {
        return Err("cost center range start must not be after end".into());
    }
    validate_code(selection.account_start, "start account", 8)?;
    validate_code(selection.account_end, "end account", 8)?;
    if selection.account_start > selection.account_end {
        return Err("account range start must not be after end".into());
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
    if !matches!(selection.glosa_mode, "principal" | "movimiento") {
        return Err("glosa mode must be principal or movimiento".into());
    }
    Ok(())
}

fn validate_code(value: &str, label: &str, max_chars: usize) -> Result<(), Box<dyn Error>> {
    if value.is_empty()
        || value.trim() != value
        || value.chars().count() > max_chars
        || value.chars().any(char::is_control)
    {
        return Err(
            format!("{label} must be an unpadded code of at most {max_chars} characters").into(),
        );
    }
    Ok(())
}

fn validate_catalog_bounds(
    selection: &Selection<'_>,
    accounts: &BTreeMap<String, Account>,
    centers: &BTreeMap<String, String>,
) -> Result<(), Box<dyn Error>> {
    for account in [selection.account_start, selection.account_end] {
        if !accounts.contains_key(account) {
            return Err(format!("unknown account {account}").into());
        }
    }
    for center in [selection.cost_start, selection.cost_end] {
        if !centers.contains_key(center) {
            return Err(format!("unknown cost center {center}").into());
        }
    }
    Ok(())
}

fn load_accounts(path: &Path) -> Result<BTreeMap<String, Account>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let code = column(&headers, "code")?;
    let name = column(&headers, "name")?;
    let kind = column(&headers, "type")?;
    let annex_type = column(&headers, "annex_type")?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let mut accounts = BTreeMap::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let row_number = index + 2;
        if let Some(deleted_column) = deleted_column
            && vouchers::deleted(row.get(deleted_column).unwrap_or_default())?
        {
            continue;
        }
        let account = row[code].to_owned();
        let name = row[name].to_owned();
        let kind = row[kind].to_owned();
        let annex_type = row[annex_type].to_owned();
        if account.is_empty() || name.is_empty() || kind.is_empty() {
            return Err(
                format!("row {row_number}: account code, name, and type are required").into(),
            );
        }
        if accounts
            .insert(
                account.clone(),
                Account {
                    name,
                    kind,
                    annex_type,
                },
            )
            .is_some()
        {
            return Err(format!("duplicate account {account}").into());
        }
    }
    Ok(accounts)
}

fn load_cost_title(path: &Path, selected: &str) -> Result<String, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let table = column(&headers, "table")?;
    let code = column(&headers, "code")?;
    let name = column(&headers, "name")?;
    let mut found = None;
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        if row[table].trim() != "04" || row[code].trim() != selected {
            continue;
        }
        if found.is_some() {
            return Err(format!("duplicate Table 04 cost title {selected}").into());
        }
        let title_name = row[name].trim_end();
        if title_name.trim().is_empty() {
            return Err(format!(
                "Table 04 cost title {selected} has no name (row {})",
                index + 2
            )
            .into());
        }
        found = Some(title_name.to_owned());
    }
    found.ok_or_else(|| format!("unknown Table 04 cost title {selected}").into())
}

fn load_states(
    path: &Path,
    require_description: bool,
) -> Result<HashMap<VoucherKey, VoucherState>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let date = column(&headers, "date")?;
    let subjournal = column(&headers, "subjournal")?;
    let voucher = column(&headers, "voucher")?;
    let status = column(&headers, "status")?;
    let hash = column(&headers, "finalized_hash")?;
    let description = headers.iter().position(|header| header == "description");
    if require_description && description.is_none() {
        return Err("state CSV needs description for principal glosa".into());
    }
    let mut states = HashMap::new();
    let mut voucher_dates = comprobantes::VoucherDateIndex::default();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let row_number = index + 2;
        let key = (
            row[date].to_owned(),
            row[subjournal].to_owned(),
            row[voucher].to_owned(),
        );
        let state = row[status].to_owned();
        let hash = row[hash].to_owned();
        if key.1.is_empty()
            || key.2.is_empty()
            || !comprobantes::valid_date(&key.0)
            || !matches!(state.as_str(), "P" | "F")
            || (state == "P" && !hash.is_empty())
            || (state == "F" && hash.is_empty())
        {
            return Err(format!("row {row_number}: invalid voucher status row").into());
        }
        voucher_dates.record(&key.0, &key.1, &key.2)?;
        let metadata = VoucherState {
            date: row[date].to_owned(),
            status: state,
            description: description
                .map(|index| row[index].to_owned())
                .unwrap_or_default(),
        };
        if states.insert(key.clone(), metadata).is_some() {
            return Err(
                format!("duplicate voucher status {}/{} on {}", key.1, key.2, key.0).into(),
            );
        }
    }
    Ok(states)
}

fn validate_source_vouchers(
    states_path: &Path,
    journal: &Path,
    states: &HashMap<VoucherKey, VoucherState>,
    date_start: &str,
    date_end: &str,
) -> Result<(), Box<dyn Error>> {
    let first_month = &date_start[..7];
    let last_month = &date_end[..7];
    let mut ranges: BTreeMap<String, (String, String)> = BTreeMap::new();
    for (key, state) in states {
        if &state.date[..7] >= first_month && &state.date[..7] <= last_month {
            extend_voucher_range(&mut ranges, &state.date[..7], &key.2);
        }
    }
    let mut reader = csv::Reader::from_path(journal)?;
    let headers = reader.headers()?.clone();
    let date = column(&headers, "date")?;
    let voucher = column(&headers, "voucher")?;
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let row_number = index + 2;
        let row_date = &row[date];
        if !comprobantes::valid_date(row_date) {
            return Err(format!("row {row_number}: invalid voucher date").into());
        }
        if &row_date[..7] < first_month || &row_date[..7] > last_month {
            continue;
        }
        if row[voucher].is_empty() {
            return Err(format!("row {row_number}: missing voucher number").into());
        }
        extend_voucher_range(&mut ranges, &row_date[..7], &row[voucher]);
    }
    for (month, (start, end)) in ranges {
        comprobantes::relacion::por_mes(
            states_path,
            journal,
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
    path: &Path,
    accounts: &BTreeMap<String, Account>,
    centers: &BTreeMap<String, String>,
    states: &HashMap<VoucherKey, VoucherState>,
    selection: &Selection<'_>,
    annex_name: &str,
    cost_title_name: &str,
) -> Result<Vec<Movement>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let date = column(&headers, "date")?;
    let subjournal = column(&headers, "subjournal")?;
    let voucher = column(&headers, "voucher")?;
    let account = column(&headers, "account")?;
    let side = column(&headers, "side")?;
    let amounts = JournalAmounts::from_headers(&headers)?;
    let annex = column(&headers, "annex")?;
    let cost_center = column(&headers, "cost_center")?;
    let sequence = headers.iter().position(|header| header == "sequence");
    let document_type = headers.iter().position(|header| header == "document_type");
    let document_number = headers
        .iter()
        .position(|header| header == "document_number");
    let document_date = headers.iter().position(|header| header == "document_date");
    let memo = headers
        .iter()
        .position(|header| header == "memo")
        .or_else(|| headers.iter().position(|header| header == "glosa"));
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    if selection.glosa_mode == "movimiento" && memo.is_none() {
        return Err("journal CSV needs memo or glosa for movement glosa".into());
    }
    let mut movements = Vec::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let row_number = index + 2;
        if vouchers::journal_row_is_deleted(&row, deleted_column, row_number)? {
            continue;
        }
        let voucher_date = row.get(date).ok_or("missing voucher date")?;
        if !comprobantes::valid_date(voucher_date) {
            return Err(format!("row {row_number}: invalid voucher date").into());
        }
        if voucher_date < selection.date_start || voucher_date > selection.date_end {
            continue;
        }
        let annex_code = row.get(annex).ok_or("missing annex code")?;
        if annex_code != selection.annex {
            continue;
        }
        let cost_code = row.get(cost_center).ok_or("missing cost center")?;
        if cost_code < selection.cost_start || cost_code > selection.cost_end {
            continue;
        }
        let account_code = row.get(account).ok_or("missing account code")?;
        if account_code < selection.account_start || account_code > selection.account_end {
            continue;
        }
        let Some(account_info) = accounts.get(account_code) else {
            return Err(format!("row {row_number}: unknown account {account_code}").into());
        };
        if account_info.kind == "X" || account_info.annex_type != selection.annex_type {
            continue;
        }
        let center_name = centers
            .get(cost_code)
            .ok_or_else(|| format!("row {row_number}: unknown cost center {cost_code}"))?;
        let state_key = (
            voucher_date.to_owned(),
            row.get(subjournal).ok_or("missing subjournal")?.to_owned(),
            row.get(voucher).ok_or("missing voucher number")?.to_owned(),
        );
        let state = states
            .get(&state_key)
            .ok_or_else(|| format!("row {row_number}: missing voucher status"))?;
        if state.date != voucher_date {
            return Err(
                format!("row {row_number}: voucher status date does not match detail").into(),
            );
        }
        if state.status != "F" {
            continue;
        }
        let [mn_amount, us_amount] = amounts.amounts_by_currency(&row, row_number)?;
        if mn_amount.is_none() && us_amount.is_none() {
            return Err(format!("row {row_number}: journal detail has no currency amount").into());
        }
        let sign = match row.get(side).ok_or("missing debit/credit side")? {
            "D" | "+" => 1,
            "H" | "-" => -1,
            _ => return Err(format!("row {row_number}: invalid debit/credit side").into()),
        };
        let mn_amount = mn_amount
            .map(|amount| {
                amount
                    .checked_mul(sign)
                    .ok_or_else(|| format!("row {row_number}: signed amount overflow"))
            })
            .transpose()?;
        let us_amount = us_amount
            .map(|amount| {
                amount
                    .checked_mul(sign)
                    .ok_or_else(|| format!("row {row_number}: signed amount overflow"))
            })
            .transpose()?;
        let doc_date = value_at(&row, document_date).to_owned();
        if !doc_date.is_empty() && !comprobantes::valid_date(&doc_date) {
            return Err(format!("row {row_number}: invalid document date").into());
        }
        movements.push(Movement {
            source_row: row_number,
            annex_type: selection.annex_type.to_owned(),
            annex: selection.annex.to_owned(),
            annex_name: annex_name.to_owned(),
            cost_title: selection.cost_title.to_owned(),
            cost_title_name: cost_title_name.to_owned(),
            cost_center: cost_code.to_owned(),
            cost_center_name: center_name.clone(),
            account: account_code.to_owned(),
            account_name: account_info.name.clone(),
            document_date: doc_date,
            document_type: value_at(&row, document_type).to_owned(),
            document_number: value_at(&row, document_number).to_owned(),
            voucher_date: voucher_date.to_owned(),
            subjournal: state_key.1,
            voucher: state_key.2,
            sequence: value_at(&row, sequence).to_owned(),
            glosa: if selection.glosa_mode == "principal" {
                state.description.clone()
            } else {
                value_at(&row, memo).to_owned()
            },
            mn_amount,
            us_amount,
        });
    }
    Ok(movements)
}

fn write_report(
    out: &mut impl Write,
    mut movements: Vec<Movement>,
    selection: &Selection<'_>,
    annex_name: &str,
    cost_title_name: &str,
) -> Result<(), Box<dyn Error>> {
    movements.sort_by(|left, right| {
        (
            &left.annex,
            &left.cost_center,
            &left.account,
            &left.document_date,
            &left.subjournal,
            &left.voucher,
            &left.sequence,
            left.source_row,
        )
            .cmp(&(
                &right.annex,
                &right.cost_center,
                &right.account,
                &right.document_date,
                &right.subjournal,
                &right.voucher,
                &right.sequence,
                right.source_row,
            ))
    });

    let mut writer = csv::Writer::from_writer(Vec::new());
    writer.write_record(HEADERS)?;
    writer.write_record(criteria_row(selection, annex_name, cost_title_name))?;
    let mut center_groups = BTreeMap::<String, Vec<Movement>>::new();
    for movement in movements {
        center_groups
            .entry(movement.cost_center.clone())
            .or_default()
            .push(movement);
    }
    let mut grand = Totals::default();
    for (center, rows) in center_groups {
        let center_name = rows[0].cost_center_name.clone();
        let mut accounts = BTreeMap::<String, Vec<Movement>>::new();
        for row in rows {
            accounts.entry(row.account.clone()).or_default().push(row);
        }
        let mut center_total = Totals::default();
        for (account, details) in accounts {
            let account_name = details[0].account_name.clone();
            let mut account_total = Totals::default();
            for movement in details {
                account_total.add(
                    movement.mn_amount.unwrap_or_default(),
                    movement.us_amount.unwrap_or_default(),
                )?;
                center_total.add(
                    movement.mn_amount.unwrap_or_default(),
                    movement.us_amount.unwrap_or_default(),
                )?;
                let mut record = detail_record(&movement);
                writer.write_record(&mut record)?;
            }
            writer.write_record(total_record(
                "account_total",
                &center,
                &center_name,
                &account,
                &account_name,
                &account_total,
                selection,
            ))?;
        }
        writer.write_record(total_record(
            "center_total",
            &center,
            &center_name,
            "",
            "TOTAL CENTRO COSTO",
            &center_total,
            selection,
        ))?;
        grand.add(center_total.mn, center_total.us)?;
    }
    writer.write_record(total_record(
        "grand_total",
        "",
        "TOTAL GENERAL",
        "",
        "",
        &grand,
        selection,
    ))?;
    writer.flush()?;
    out.write_all(&writer.into_inner()?)?;
    Ok(())
}

fn criteria_row(selection: &Selection<'_>, annex_name: &str, cost_title_name: &str) -> Vec<String> {
    let mut row = blank_record();
    row[0] = "criteria".to_owned();
    row[1] = "partial".to_owned();
    row[2] = selection.annex_type.to_owned();
    row[3] = selection.annex.to_owned();
    row[4] = annex_name.to_owned();
    row[5] = selection.cost_title.to_owned();
    row[6] = cost_title_name.to_owned();
    row[21] = selection.annex_type.to_owned();
    row[22] = selection.annex.to_owned();
    row[23] = selection.cost_title.to_owned();
    row[24] = selection.cost_start.to_owned();
    row[25] = selection.cost_end.to_owned();
    row[26] = selection.account_start.to_owned();
    row[27] = selection.account_end.to_owned();
    row[28] = selection.date_start.to_owned();
    row[29] = selection.date_end.to_owned();
    row[30] = selection.glosa_mode.to_owned();
    row
}

fn detail_record(movement: &Movement) -> Vec<String> {
    let mut row = blank_record();
    row[0] = "detail".to_owned();
    row[1] = "partial".to_owned();
    row[2] = movement.annex_type.clone();
    row[3] = movement.annex.clone();
    row[4] = movement.annex_name.clone();
    row[5] = movement.cost_title.clone();
    row[6] = movement.cost_title_name.clone();
    row[7] = movement.cost_center.clone();
    row[8] = movement.cost_center_name.clone();
    row[9] = movement.account.clone();
    row[10] = movement.account_name.clone();
    row[11] = movement.document_date.clone();
    row[12] = movement.document_type.clone();
    row[13] = movement.document_number.clone();
    row[14] = movement.voucher_date.clone();
    row[15] = movement.subjournal.clone();
    row[16] = movement.voucher.clone();
    row[17] = movement.sequence.clone();
    row[18] = movement.glosa.clone();
    if let Some(amount) = movement.mn_amount {
        row[19] = money(amount);
    }
    if let Some(amount) = movement.us_amount {
        row[20] = money(amount);
    }
    row
}

fn total_record(
    record_type: &str,
    cost_center: &str,
    cost_center_name: &str,
    account: &str,
    account_name: &str,
    totals: &Totals,
    selection: &Selection<'_>,
) -> Vec<String> {
    let mut row = blank_record();
    row[0] = record_type.to_owned();
    row[1] = "partial".to_owned();
    row[2] = selection.annex_type.to_owned();
    row[3] = selection.annex.to_owned();
    row[5] = selection.cost_title.to_owned();
    row[7] = cost_center.to_owned();
    row[8] = cost_center_name.to_owned();
    row[9] = account.to_owned();
    row[10] = account_name.to_owned();
    row[19] = money(totals.mn);
    row[20] = money(totals.us);
    row
}

fn blank_record() -> Vec<String> {
    vec![String::new(); HEADERS.len()]
}

fn value_at(row: &csv::StringRecord, column: Option<usize>) -> &str {
    column.and_then(|index| row.get(index)).unwrap_or("")
}
