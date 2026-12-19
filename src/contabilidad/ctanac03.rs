use crate::{
    contabilidad::importes::money,
    contabilidad::{
        anexos,
        comprobantes::{self, JournalAmounts},
    },
    vouchers::{self, column},
};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

const HEADERS: [&str; 23] = [
    "record_type",
    "parity",
    "annex_type",
    "annex",
    "annex_name",
    "account",
    "account_name",
    "date",
    "subjournal",
    "voucher",
    "sequence",
    "cost_center",
    "mn_debit",
    "mn_credit",
    "us_debit",
    "us_credit",
    "glosa",
    "filter_annex_type",
    "filter_annex_start",
    "filter_annex_end",
    "filter_date_start",
    "filter_date_end",
    "glosa_mode",
];

#[derive(Clone, Copy)]
pub struct Selection<'a> {
    pub currency: Option<&'a str>,
    pub annex_type: &'a str,
    pub annex_start: &'a str,
    pub annex_end: &'a str,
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
    cost_center: String,
    mn_debit: i128,
    mn_credit: i128,
    us_debit: i128,
    us_credit: i128,
    glosa: String,
}

#[derive(Clone, Copy, Default)]
struct Totals {
    mn_debit: i128,
    mn_credit: i128,
    us_debit: i128,
    us_credit: i128,
}

impl Totals {
    fn add(&mut self, currency: &str, debit: i128, credit: i128) -> Result<(), Box<dyn Error>> {
        let (debit_total, credit_total) = match currency {
            "MN" => (&mut self.mn_debit, &mut self.mn_credit),
            "US" => (&mut self.us_debit, &mut self.us_credit),
            _ => return Err("currency must be MN or US".into()),
        };
        *debit_total = debit_total
            .checked_add(debit)
            .ok_or("annex debit total overflow")?;
        *credit_total = credit_total
            .checked_add(credit)
            .ok_or("annex credit total overflow")?;
        Ok(())
    }
}

pub fn emitir(
    states_path: &Path,
    journal: &Path,
    accounts_path: &Path,
    annexes_path: &Path,
    selection: Selection<'_>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    emitir_con_cuentas(
        states_path,
        journal,
        accounts_path,
        annexes_path,
        selection,
        None,
        out,
    )
}

pub(crate) fn emitir_con_cuentas(
    states_path: &Path,
    journal: &Path,
    accounts_path: &Path,
    annexes_path: &Path,
    selection: Selection<'_>,
    account_filter: Option<&BTreeSet<String>>,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate_selection(&selection)?;
    let accounts = load_accounts(accounts_path)?;
    let annex_identities = anexos::load_report_identities(&fs::read(annexes_path)?)?;
    validate_annex_selection(&selection, &annex_identities)?;
    let annex_names = load_annex_names(&annex_identities, selection.annex_type);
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
        &annex_names,
        &states,
        &selection,
        account_filter,
    )?;
    write_report(&mut out, movements, &selection)?;
    Ok(())
}

fn validate_selection(selection: &Selection<'_>) -> Result<(), Box<dyn Error>> {
    if selection
        .currency
        .is_some_and(|currency| !matches!(currency, "MN" | "US"))
    {
        return Err("currency must be MN or US".into());
    }
    if selection.annex_type.len() != 1
        || !selection
            .annex_type
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric())
    {
        return Err("annex type must be one alphanumeric character".into());
    }
    validate_code_bound(selection.annex_start, "start annex")?;
    validate_code_bound(selection.annex_end, "end annex")?;
    if selection.annex_start != "-"
        && selection.annex_end != "-"
        && selection.annex_start > selection.annex_end
    {
        return Err("annex range start must not be after end".into());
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

fn validate_code_bound(value: &str, label: &str) -> Result<(), Box<dyn Error>> {
    if value == "-" {
        return Ok(());
    }
    if value.is_empty()
        || value.trim() != value
        || value.chars().count() > 18
        || value.chars().any(char::is_control)
    {
        return Err(
            format!("{label} must be - or an unpadded code of at most 18 characters").into(),
        );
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

fn validate_annex_selection(
    selection: &Selection<'_>,
    identities: &BTreeMap<(String, String), anexos::ReportIdentity>,
) -> Result<(), Box<dyn Error>> {
    if !identities
        .keys()
        .any(|(annex_type, _)| annex_type == selection.annex_type)
    {
        return Err(format!("unknown annex type {}", selection.annex_type).into());
    }
    for (label, value) in [
        ("start", selection.annex_start),
        ("end", selection.annex_end),
    ] {
        if value != "-"
            && !identities.contains_key(&(selection.annex_type.to_owned(), value.to_owned()))
        {
            return Err(format!("unknown {label} annex {value}").into());
        }
    }
    Ok(())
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
    annex_names: &BTreeMap<String, String>,
    states: &HashMap<(String, String), VoucherState>,
    selection: &Selection<'_>,
    account_filter: Option<&BTreeSet<String>>,
) -> Result<Vec<Movement>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(journal)?;
    let headers = reader.headers()?.clone();
    let date = column(&headers, "date")?;
    let subjournal = column(&headers, "subjournal")?;
    let voucher = column(&headers, "voucher")?;
    let account = column(&headers, "account")?;
    let currency = headers.iter().position(|header| header == "currency");
    let side = column(&headers, "side")?;
    let amounts = JournalAmounts::from_headers(&headers)?;
    let annex = column(&headers, "annex")?;
    let sequence = headers.iter().position(|header| header == "sequence");
    let cost_center = headers.iter().position(|header| header == "cost_center");
    let memo = headers
        .iter()
        .position(|header| header == "memo")
        .or_else(|| headers.iter().position(|header| header == "glosa"));
    if selection.glosa_mode == "movimiento" && memo.is_none() {
        return Err("journal CSV needs memo or glosa for movement glosa".into());
    }
    let annex_start = (selection.annex_start != "-").then_some(selection.annex_start);
    let annex_end = (selection.annex_end != "-").then_some(selection.annex_end);
    let deleted_column = headers.iter().position(|header| header == "_deleted");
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
        let annex_code = row.get(annex).ok_or("missing annex code")?;
        if annex_code.is_empty()
            || annex_start.is_some_and(|start| annex_code < start)
            || annex_end.is_some_and(|end| annex_code > end)
        {
            continue;
        }
        let account_code = row.get(account).ok_or("missing account code")?;
        if account_filter.is_some_and(|accounts| !accounts.contains(account_code)) {
            continue;
        }
        let account_info = accounts
            .get(account_code)
            .ok_or_else(|| format!("row {row_number}: unknown account {account_code}"))?;
        if account_info.kind == "X" || account_info.annex_type != selection.annex_type {
            continue;
        }
        if amounts.uses_bimonetary_amounts(&row) {
            if let Some(selected) = selection.currency {
                let other = if selected == "MN" { "US" } else { "MN" };
                if !amounts.has_amount_for_currency(&row, selected) {
                    if !amounts.has_amount_for_currency(&row, other) {
                        return Err(format!(
                            "row {row_number}: journal detail has no currency amount"
                        )
                        .into());
                    }
                    continue;
                }
            }
        } else {
            let Some(currency_column) = currency else {
                return Err(
                    format!("row {row_number}: journal detail has no currency amount").into(),
                );
            };
            let row_currency = row
                .get(currency_column)
                .ok_or_else(|| format!("row {row_number}: missing currency"))?;
            if !matches!(row_currency, "MN" | "US") {
                return Err(
                    format!("row {row_number}: unsupported currency {row_currency}").into(),
                );
            }
            if selection
                .currency
                .is_some_and(|selected| row_currency != selected)
            {
                continue;
            }
        }
        let identity_key = (selection.annex_type.to_owned(), annex_code.to_owned());
        let annex_identity = annex_identities.get(&identity_key).ok_or_else(|| {
            format!(
                "row {row_number}: unknown annex {}/{}",
                selection.annex_type, annex_code
            )
        })?;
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
        let (mn_amount, us_amount) = if let Some(selected) = selection.currency {
            let amount = amounts
                .amount_for_currency_if_present(&row, selected, row_number)?
                .ok_or_else(|| format!("row {row_number}: journal amount is missing"))?;
            if selected == "MN" {
                (amount, 0)
            } else {
                (0, amount)
            }
        } else {
            if !amounts.has_amount_for_currency(&row, "MN")
                && !amounts.has_amount_for_currency(&row, "US")
            {
                return Err(
                    format!("row {row_number}: journal detail has no currency amount").into(),
                );
            }
            amounts.both(&row, row_number)?
        };
        let (mn_debit, mn_credit, us_debit, us_credit) = match &row[side] {
            "D" | "+" => (mn_amount, 0, us_amount, 0),
            "H" | "-" => (0, mn_amount, 0, us_amount),
            _ => return Err(format!("row {row_number}: invalid debit/credit side").into()),
        };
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
            annex_type: selection.annex_type.to_owned(),
            annex: annex_code.to_owned(),
            annex_name: annex_names
                .get(annex_code)
                .unwrap_or(&annex_identity.name)
                .clone(),
            cost_center: value_at(&row, cost_center).to_owned(),
            mn_debit,
            mn_credit,
            us_debit,
            us_credit,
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
    let mut headers = HEADERS.to_vec();
    if selection.currency.is_some() {
        headers.push("filter_currency");
    }
    movements.sort_by(|left, right| {
        (
            &left.annex,
            &left.account,
            &left.date,
            &left.subjournal,
            &left.voucher,
            &left.sequence,
            left.source_row,
        )
            .cmp(&(
                &right.annex,
                &right.account,
                &right.date,
                &right.subjournal,
                &right.voucher,
                &right.sequence,
                right.source_row,
            ))
    });
    let mut groups: BTreeMap<(String, String), Vec<Movement>> = BTreeMap::new();
    for movement in movements {
        groups
            .entry((movement.annex.clone(), movement.account.clone()))
            .or_default()
            .push(movement);
    }

    let mut writer = csv::Writer::from_writer(Vec::new());
    writer.write_record(&headers)?;
    let mut criteria = vec![String::new(); headers.len()];
    criteria[0] = "criteria".to_owned();
    criteria[1] = "partial".to_owned();
    criteria[17] = selection.annex_type.to_owned();
    criteria[18] = selection.annex_start.to_owned();
    criteria[19] = selection.annex_end.to_owned();
    criteria[20] = selection.date_start.to_owned();
    criteria[21] = selection.date_end.to_owned();
    criteria[22] = selection.glosa_mode.to_owned();
    if let Some(currency) = selection.currency {
        criteria[23] = currency.to_owned();
    }
    writer.write_record(criteria)?;

    let mut current_annex: Option<(String, String, Totals)> = None;
    for ((annex, _), details) in groups {
        let first = details.first().expect("account group has movements");
        let annex_type = first.annex_type.clone();
        let annex_name = first.annex_name.clone();
        let account = first.account.clone();
        let account_name = first.account_name.clone();
        if let Some((current_code, current_name, total)) = current_annex.take() {
            if current_code != annex {
                write_annex_total(
                    &mut writer,
                    selection.annex_type,
                    &current_code,
                    &current_name,
                    total,
                    headers.len(),
                    selection.currency,
                )?;
                current_annex = Some((annex.clone(), annex_name.clone(), Totals::default()));
            } else {
                current_annex = Some((current_code, current_name, total));
            }
        } else {
            current_annex = Some((annex.clone(), annex_name.clone(), Totals::default()));
        }
        let mut account_total = Totals::default();
        for movement in details {
            account_total.add("MN", movement.mn_debit, movement.mn_credit)?;
            account_total.add("US", movement.us_debit, movement.us_credit)?;
            if let Some((_, _, annex_total)) = current_annex.as_mut() {
                annex_total.add("MN", movement.mn_debit, movement.mn_credit)?;
                annex_total.add("US", movement.us_debit, movement.us_credit)?;
            }
            let mut record = detail_record(&movement, headers.len());
            writer.write_record(&mut record)?;
        }
        let mut record = total_record(
            "account_total",
            &annex_type,
            &annex,
            &annex_name,
            &account,
            &account_name,
            account_total,
            headers.len(),
            selection.currency,
        );
        writer.write_record(&mut record)?;
    }
    if let Some((annex, name, total)) = current_annex {
        write_annex_total(
            &mut writer,
            selection.annex_type,
            &annex,
            &name,
            total,
            headers.len(),
            selection.currency,
        )?;
    }
    writer.flush()?;
    out.write_all(&writer.into_inner()?)?;
    Ok(())
}

fn detail_record(movement: &Movement, field_count: usize) -> Vec<String> {
    let mut record = vec![String::new(); field_count];
    record[0] = "detail".to_owned();
    record[1] = "partial".to_owned();
    record[2] = movement.annex_type.clone();
    record[3] = movement.annex.clone();
    record[4] = movement.annex_name.clone();
    record[5] = movement.account.clone();
    record[6] = movement.account_name.clone();
    record[7] = movement.date.clone();
    record[8] = movement.subjournal.clone();
    record[9] = movement.voucher.clone();
    record[10] = movement.sequence.clone();
    record[11] = movement.cost_center.clone();
    if movement.mn_debit != 0 {
        record[12] = money(movement.mn_debit);
    }
    if movement.mn_credit != 0 {
        record[13] = money(movement.mn_credit);
    }
    if movement.us_debit != 0 {
        record[14] = money(movement.us_debit);
    }
    if movement.us_credit != 0 {
        record[15] = money(movement.us_credit);
    }
    record[16] = movement.glosa.clone();
    record
}

fn total_record(
    record_type: &str,
    annex_type: &str,
    annex: &str,
    annex_name: &str,
    account: &str,
    account_name: &str,
    totals: Totals,
    field_count: usize,
    currency: Option<&str>,
) -> Vec<String> {
    let mut record = vec![String::new(); field_count];
    record[0] = record_type.to_owned();
    record[1] = "partial".to_owned();
    record[2] = annex_type.to_owned();
    record[3] = annex.to_owned();
    record[4] = annex_name.to_owned();
    record[5] = account.to_owned();
    record[6] = account_name.to_owned();
    if currency.is_none() || currency == Some("MN") {
        record[12] = money(totals.mn_debit);
        record[13] = money(totals.mn_credit);
    }
    if currency.is_none() || currency == Some("US") {
        record[14] = money(totals.us_debit);
        record[15] = money(totals.us_credit);
    }
    record
}

fn write_annex_total(
    writer: &mut csv::Writer<Vec<u8>>,
    annex_type: &str,
    annex: &str,
    annex_name: &str,
    totals: Totals,
    field_count: usize,
    currency: Option<&str>,
) -> Result<(), Box<dyn Error>> {
    let record = total_record(
        "annex_total",
        annex_type,
        annex,
        annex_name,
        "",
        "",
        totals,
        field_count,
        currency,
    );
    writer.write_record(record)?;
    Ok(())
}

fn value_at(row: &csv::StringRecord, index: Option<usize>) -> &str {
    index.map_or("", |index| &row[index])
}
