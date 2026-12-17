use crate::{
    contabilidad::importes::{cents, money},
    contabilidad::{anexos, comprobantes, tipos_documento},
    vouchers::{self, column},
};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

const HEADERS: [&str; 32] = [
    "record_type",
    "parity",
    "date",
    "subjournal",
    "voucher",
    "sequence",
    "account",
    "account_name",
    "annex_type",
    "annex",
    "annex_name",
    "document_type",
    "document_type_name",
    "document_number",
    "document_date",
    "currency",
    "debit",
    "credit",
    "glosa",
    "filter_document_type_start",
    "filter_document_number_start",
    "filter_document_type_end",
    "filter_document_number_end",
    "filter_account_start",
    "filter_account_end",
    "filter_annex_start",
    "filter_annex_end",
    "filter_date_start",
    "filter_date_end",
    "glosa_mode",
    "print_annex",
    "print_document_totals",
];

#[derive(Clone, Copy)]
pub struct Selection<'a> {
    pub document_type_start: &'a str,
    pub document_number_start: &'a str,
    pub document_type_end: &'a str,
    pub document_number_end: &'a str,
    pub account_start: &'a str,
    pub account_end: &'a str,
    pub annex_start: &'a str,
    pub annex_end: &'a str,
    pub date_start: &'a str,
    pub date_end: &'a str,
    pub glosa_mode: &'a str,
    pub print_annex: &'a str,
    pub print_document_totals: &'a str,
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

struct Movement {
    source_row: usize,
    date: String,
    subjournal: String,
    voucher: String,
    sequence: String,
    account: String,
    account_name: String,
    annex_type: String,
    annex: String,
    annex_name: String,
    document_type: String,
    document_type_name: String,
    document_number: String,
    document_date: String,
    currency: String,
    debit: i128,
    credit: i128,
    glosa: String,
}

#[derive(Default)]
struct Totals {
    debit: i128,
    credit: i128,
}

pub fn emitir(
    states_path: &Path,
    journal: &Path,
    accounts: &Path,
    annexes: &Path,
    document_types: &Path,
    selection: Selection<'_>,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let document_names = tipos_documento::load_names(document_types, "06")?;
    validate_selection(&selection, &document_names)?;
    let accounts = load_accounts(accounts)?;
    let annex_identities = anexos::load_report_identities(&fs::read(annexes)?)?;
    let annex_type = selected_annex_type(&accounts, &selection)?;
    let annex_names = load_annex_names(&annex_identities, &annex_type);
    validate_annex_bounds(&selection, &annex_names)?;
    let states = load_states(states_path, selection.glosa_mode == "principal")?;
    validate_source_vouchers(
        states_path,
        journal,
        &states,
        selection.date_start,
        selection.date_end,
    )?;
    let movements = load_movements(
        journal,
        &accounts,
        &annex_identities,
        &document_names,
        &states,
        &annex_type,
        &selection,
    )?;
    write_report(&mut out, movements, &selection)?;
    Ok(())
}

fn validate_selection(
    selection: &Selection<'_>,
    document_names: &BTreeMap<String, String>,
) -> Result<(), Box<dyn Error>> {
    if !document_names.contains_key(selection.document_type_start)
        || !document_names.contains_key(selection.document_type_end)
    {
        return Err("document range endpoints must name Table 06 document types".into());
    }
    validate_document_number(selection.document_number_start)?;
    validate_document_number(selection.document_number_end)?;
    if (
        selection.document_type_start,
        selection.document_number_start,
    ) > (selection.document_type_end, selection.document_number_end)
    {
        return Err("document range start must not be after end".into());
    }
    if selection.account_start == "-" || selection.account_end == "-" {
        return Err("account range endpoints are required".into());
    }
    validate_code_bound(selection.account_start, "account")?;
    validate_code_bound(selection.account_end, "account")?;
    if selection.account_start > selection.account_end {
        return Err("account range start must not be after end".into());
    }
    validate_code_bound(selection.annex_start, "annex")?;
    validate_code_bound(selection.annex_end, "annex")?;
    if selection.annex_start != "-"
        && selection.annex_end != "-"
        && selection.annex_start > selection.annex_end
    {
        return Err("annex range start must not be after end".into());
    }
    for (name, date) in [
        ("start date", selection.date_start),
        ("end date", selection.date_end),
    ] {
        if !comprobantes::valid_date(date) {
            return Err(format!("{name} must be YYYY-MM-DD").into());
        }
    }
    if selection.date_start > selection.date_end {
        return Err("date range start must not be after end".into());
    }
    if !matches!(selection.glosa_mode, "principal" | "movimiento") {
        return Err("glosa mode must be principal or movimiento".into());
    }
    if !matches!(selection.print_annex, "S" | "N") {
        return Err("print annex must be S or N".into());
    }
    if !matches!(selection.print_document_totals, "S" | "N") {
        return Err("print document totals must be S or N".into());
    }
    Ok(())
}

fn validate_document_number(value: &str) -> Result<(), Box<dyn Error>> {
    if value.is_empty()
        || value.trim() != value
        || value.chars().count() > 20
        || value.chars().any(char::is_control)
    {
        return Err("document number must contain one to twenty unpadded characters".into());
    }
    Ok(())
}

fn validate_code_bound(value: &str, label: &str) -> Result<(), Box<dyn Error>> {
    if value == "-" {
        return Ok(());
    }
    let max = if label == "account" { 8 } else { 18 };
    if value.is_empty()
        || value.trim() != value
        || value.chars().count() > max
        || value.chars().any(char::is_control)
    {
        return Err(format!(
            "{label} bound must be - or an unpadded code of at most {max} characters"
        )
        .into());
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
        let account = row[code].to_owned();
        let name = row[name].to_owned();
        let kind = row[kind].to_owned();
        let annex_type = row[annex_type].to_owned();
        if account.is_empty() || name.is_empty() || kind.is_empty() {
            return Err(
                format!("row {row_number}: account code, name, and type are required").into(),
            );
        }
        if !annex_type.is_empty()
            && (annex_type.len() != 1
                || !annex_type.bytes().all(|byte| byte.is_ascii_alphanumeric()))
        {
            return Err(format!("row {row_number}: invalid annex type").into());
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

fn selected_annex_type(
    accounts: &BTreeMap<String, Account>,
    selection: &Selection<'_>,
) -> Result<String, Box<dyn Error>> {
    if !accounts.contains_key(selection.account_start)
        || !accounts.contains_key(selection.account_end)
    {
        return Err("account range endpoints must exist in the chart".into());
    }
    let types: HashSet<_> = accounts
        .range(selection.account_start.to_owned()..=selection.account_end.to_owned())
        .filter(|(_, account)| account.kind != "X")
        .map(|(_, account)| account.annex_type.as_str())
        .collect();
    if types.len() != 1 || types.contains("") {
        return Err("account range must select accounts with one annex type".into());
    }
    Ok(types.into_iter().next().unwrap().to_owned())
}

fn load_annex_names(
    identities: &BTreeMap<(String, String), anexos::ReportIdentity>,
    annex_type: &str,
) -> BTreeMap<String, String> {
    identities
        .iter()
        .filter(|((kind, _), _)| kind == annex_type)
        .map(|((_, code), identity)| (code.clone(), identity.name.clone()))
        .collect()
}

fn validate_annex_bounds(
    selection: &Selection<'_>,
    annex_names: &BTreeMap<String, String>,
) -> Result<(), Box<dyn Error>> {
    for (label, value) in [
        ("start", selection.annex_start),
        ("end", selection.annex_end),
    ] {
        if value != "-" && !annex_names.contains_key(value) {
            return Err(format!("unknown {label} annex {value}").into());
        }
    }
    Ok(())
}

fn load_states(
    path: &Path,
    require_description: bool,
) -> Result<HashMap<(String, String), VoucherState>, Box<dyn Error>> {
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
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let row_number = index + 2;
        let key = (row[subjournal].to_owned(), row[voucher].to_owned());
        let state = row[status].to_owned();
        let hash = row[hash].to_owned();
        if key.0.is_empty()
            || key.1.is_empty()
            || !comprobantes::valid_date(&row[date])
            || !matches!(state.as_str(), "P" | "F")
            || (state == "P" && !hash.is_empty())
            || (state == "F" && hash.is_empty())
        {
            return Err(format!("row {row_number}: invalid voucher status row").into());
        }
        let metadata = VoucherState {
            date: row[date].to_owned(),
            status: state,
            description: description
                .map(|index| row[index].to_owned())
                .unwrap_or_default(),
        };
        if states.insert(key.clone(), metadata).is_some() {
            return Err(format!("duplicate voucher status {}/{}", key.0, key.1).into());
        }
    }
    Ok(states)
}

fn validate_source_vouchers(
    states_path: &Path,
    journal: &Path,
    states: &HashMap<(String, String), VoucherState>,
    date_start: &str,
    date_end: &str,
) -> Result<(), Box<dyn Error>> {
    let first_month = &date_start[..7];
    let last_month = &date_end[..7];
    let mut ranges: BTreeMap<String, (String, String)> = BTreeMap::new();
    for ((_, voucher), state) in states {
        if &state.date[..7] >= first_month && &state.date[..7] <= last_month {
            extend_voucher_range(&mut ranges, &state.date[..7], voucher);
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
    journal: &Path,
    accounts: &BTreeMap<String, Account>,
    annex_identities: &BTreeMap<(String, String), anexos::ReportIdentity>,
    document_names: &BTreeMap<String, String>,
    states: &HashMap<(String, String), VoucherState>,
    annex_type: &str,
    selection: &Selection<'_>,
) -> Result<Vec<Movement>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(journal)?;
    let headers = reader.headers()?.clone();
    let date = column(&headers, "date")?;
    let subjournal = column(&headers, "subjournal")?;
    let voucher = column(&headers, "voucher")?;
    let account = column(&headers, "account")?;
    let currency = column(&headers, "currency")?;
    let side = column(&headers, "side")?;
    let amount = column(&headers, "amount")?;
    let annex = column(&headers, "annex")?;
    let document_type = column(&headers, "document_type")?;
    let document_number = column(&headers, "document_number")?;
    let sequence = headers.iter().position(|header| header == "sequence");
    let document_date = headers.iter().position(|header| header == "document_date");
    let memo = headers
        .iter()
        .position(|header| header == "memo")
        .or_else(|| headers.iter().position(|header| header == "glosa"));
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    if selection.glosa_mode == "movimiento" && memo.is_none() {
        return Err("journal CSV needs memo or glosa for movement glosa".into());
    }
    let start_document = (
        selection.document_type_start,
        selection.document_number_start,
    );
    let end_document = (selection.document_type_end, selection.document_number_end);
    let annex_start = (selection.annex_start != "-").then_some(selection.annex_start);
    let annex_end = (selection.annex_end != "-").then_some(selection.annex_end);
    let mut movements = Vec::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let row_number = index + 2;
        if vouchers::journal_row_is_deleted(&row, deleted_column, row_number)? {
            continue;
        }
        let row_date = row.get(date).ok_or("missing voucher date")?;
        if row_date < selection.date_start || row_date > selection.date_end {
            continue;
        }
        let account_code = row.get(account).ok_or("missing account code")?;
        if account_code < selection.account_start || account_code > selection.account_end {
            continue;
        }
        let Some(account_info) = accounts.get(account_code) else {
            return Err(format!("row {row_number}: unknown account {account_code}").into());
        };
        if account_info.kind == "X" || account_info.annex_type != annex_type {
            continue;
        }
        if row[document_type].is_empty() || row[document_number].is_empty() {
            continue;
        }
        if !document_names.contains_key(&row[document_type]) {
            return Err(format!(
                "row {row_number}: unknown Table 06 document type {}",
                &row[document_type]
            )
            .into());
        }
        let document_key = (&row[document_type], &row[document_number]);
        if document_key < start_document || document_key > end_document {
            continue;
        }
        let annex_code = &row[annex];
        if (annex_start.is_some() || annex_end.is_some()) && annex_code.is_empty() {
            continue;
        }
        if annex_start.is_some_and(|start| annex_code < start)
            || annex_end.is_some_and(|end| annex_code > end)
        {
            continue;
        }
        let state_key = (row[subjournal].to_owned(), row[voucher].to_owned());
        let state = states
            .get(&state_key)
            .ok_or_else(|| format!("row {row_number}: missing voucher status"))?;
        if state.date != row[date] {
            return Err(
                format!("row {row_number}: voucher status date does not match detail").into(),
            );
        }
        if state.status != "F" {
            continue;
        }
        let annex_name = if annex_code.is_empty() {
            String::new()
        } else {
            annex_identities
                .get(&(annex_type.to_owned(), annex_code.to_owned()))
                .ok_or_else(|| {
                    format!("row {row_number}: unknown annex {annex_type}/{annex_code}")
                })?
                .name
                .clone()
        };
        let doc_date = value_at(&row, document_date);
        if !doc_date.is_empty() && !comprobantes::valid_date(doc_date) {
            return Err(format!("row {row_number}: invalid document date").into());
        }
        let value = cents(&row[amount]).map_err(|error| format!("row {row_number}: {error}"))?;
        let (debit, credit) = match &row[side] {
            "D" | "+" => (value, 0),
            "H" | "-" => (0, value),
            _ => return Err(format!("row {row_number}: invalid debit/credit side").into()),
        };
        let currency = row[currency].to_owned();
        if !matches!(currency.as_str(), "MN" | "US") {
            return Err(format!("row {row_number}: unsupported currency {currency}").into());
        }
        let glosa = if selection.glosa_mode == "principal" {
            state.description.clone()
        } else {
            value_at(&row, memo).to_owned()
        };
        movements.push(Movement {
            source_row: row_number,
            date: row[date].to_owned(),
            subjournal: row[subjournal].to_owned(),
            voucher: row[voucher].to_owned(),
            sequence: value_at(&row, sequence).to_owned(),
            account: account_code.to_owned(),
            account_name: account_info.name.clone(),
            annex_type: annex_type.to_owned(),
            annex: annex_code.to_owned(),
            annex_name,
            document_type: row[document_type].to_owned(),
            document_type_name: document_names[&row[document_type]].clone(),
            document_number: row[document_number].to_owned(),
            document_date: doc_date.to_owned(),
            currency,
            debit,
            credit,
            glosa,
        });
    }
    Ok(movements)
}

fn write_report(
    out: &mut impl Write,
    mut movements: Vec<Movement>,
    selection: &Selection<'_>,
) -> Result<(), Box<dyn Error>> {
    movements.sort_by(|left, right| {
        (
            &left.document_type,
            &left.document_number,
            &left.date,
            &left.account,
            &left.annex,
            &left.subjournal,
            &left.voucher,
            &left.sequence,
            left.source_row,
        )
            .cmp(&(
                &right.document_type,
                &right.document_number,
                &right.date,
                &right.account,
                &right.annex,
                &right.subjournal,
                &right.voucher,
                &right.sequence,
                right.source_row,
            ))
    });
    let mut documents: BTreeMap<(String, String), Vec<Movement>> = BTreeMap::new();
    for movement in movements {
        documents
            .entry((
                movement.document_type.clone(),
                movement.document_number.clone(),
            ))
            .or_default()
            .push(movement);
    }

    let mut writer = csv::Writer::from_writer(Vec::new());
    writer.write_record(HEADERS)?;
    let mut criteria = vec![String::new(); HEADERS.len()];
    criteria[0] = "criteria".to_owned();
    criteria[1] = "partial".to_owned();
    criteria[19] = selection.document_type_start.to_owned();
    criteria[20] = selection.document_number_start.to_owned();
    criteria[21] = selection.document_type_end.to_owned();
    criteria[22] = selection.document_number_end.to_owned();
    criteria[23] = selection.account_start.to_owned();
    criteria[24] = selection.account_end.to_owned();
    criteria[25] = selection.annex_start.to_owned();
    criteria[26] = selection.annex_end.to_owned();
    criteria[27] = selection.date_start.to_owned();
    criteria[28] = selection.date_end.to_owned();
    criteria[29] = selection.glosa_mode.to_owned();
    criteria[30] = selection.print_annex.to_owned();
    criteria[31] = selection.print_document_totals.to_owned();
    writer.write_record(criteria)?;

    for ((document_type, document_number), details) in documents {
        let mut totals: BTreeMap<String, Totals> = BTreeMap::new();
        for movement in details {
            let total = totals.entry(movement.currency.clone()).or_default();
            total.debit = total
                .debit
                .checked_add(movement.debit)
                .ok_or("document debit total overflow")?;
            total.credit = total
                .credit
                .checked_add(movement.credit)
                .ok_or("document credit total overflow")?;
            let mut record = vec![String::new(); HEADERS.len()];
            record[0] = "detail".to_owned();
            record[1] = "partial".to_owned();
            record[2] = movement.date;
            record[3] = movement.subjournal;
            record[4] = movement.voucher;
            record[5] = movement.sequence;
            record[6] = movement.account;
            record[7] = movement.account_name;
            record[8] = movement.annex_type;
            record[9] = movement.annex;
            record[10] = movement.annex_name;
            record[11] = movement.document_type;
            record[12] = movement.document_type_name;
            record[13] = movement.document_number;
            record[14] = movement.document_date;
            record[15] = movement.currency;
            record[16] = if movement.debit == 0 {
                String::new()
            } else {
                money(movement.debit)
            };
            record[17] = if movement.credit == 0 {
                String::new()
            } else {
                money(movement.credit)
            };
            record[18] = movement.glosa;
            writer.write_record(record)?;
        }
        if selection.print_document_totals == "S" {
            for (currency, total) in totals {
                let mut record = vec![String::new(); HEADERS.len()];
                record[0] = "document_total".to_owned();
                record[1] = "partial".to_owned();
                record[11] = document_type.clone();
                record[13] = document_number.clone();
                record[15] = currency;
                record[16] = money(total.debit);
                record[17] = money(total.credit);
                writer.write_record(record)?;
            }
        }
    }
    writer.flush()?;
    out.write_all(&writer.into_inner()?)?;
    Ok(())
}

fn value_at(row: &csv::StringRecord, index: Option<usize>) -> &str {
    index.map_or("", |index| &row[index])
}
