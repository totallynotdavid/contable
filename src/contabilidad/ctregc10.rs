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

const HEADERS: [&str; 37] = [
    "record_type",
    "parity",
    "language",
    "project_start",
    "project_end",
    "cost_center_start",
    "cost_center_end",
    "month_start",
    "month_end",
    "purchase_filter",
    "project",
    "project_name",
    "cost_center",
    "cost_center_name",
    "annex_type",
    "annex",
    "annex_name",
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
    "currency",
    "side",
    "amount",
    "mn_debit",
    "mn_credit",
    "us_debit",
    "us_credit",
    "project_type",
];

#[derive(Clone, Copy)]
pub struct Selection<'a> {
    pub project_start: &'a str,
    pub project_end: &'a str,
    pub cost_center_start: &'a str,
    pub cost_center_end: &'a str,
    pub month_start: &'a str,
    pub month_end: &'a str,
    pub language: &'a str,
}

struct State {
    date: String,
    status: String,
}

struct Account {
    name: String,
    kind: String,
    reference_annex_type: String,
}

struct Movement {
    source_row: usize,
    project_type: String,
    project: String,
    project_name: String,
    cost_center: String,
    cost_center_name: String,
    annex_type: String,
    annex: String,
    annex_name: String,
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
    currency: String,
    side: String,
    amount: i128,
}

#[derive(Clone, Copy, Default)]
struct Totals {
    mn_debit: i128,
    mn_credit: i128,
    us_debit: i128,
    us_credit: i128,
}

impl Totals {
    fn add(&mut self, movement: &Movement) -> Result<(), Box<dyn Error>> {
        let total = match (movement.currency.as_str(), movement.side.as_str()) {
            ("MN", "D") => &mut self.mn_debit,
            ("MN", "H") => &mut self.mn_credit,
            ("US", "D") => &mut self.us_debit,
            ("US", "H") => &mut self.us_credit,
            _ => return Err("movement currency/side must be MN|US and D|H".into()),
        };
        *total = total
            .checked_add(movement.amount)
            .ok_or("movement total overflow")?;
        Ok(())
    }

    fn add_totals(&mut self, other: Self) -> Result<(), Box<dyn Error>> {
        self.mn_debit = self
            .mn_debit
            .checked_add(other.mn_debit)
            .ok_or("MN debit total overflow")?;
        self.mn_credit = self
            .mn_credit
            .checked_add(other.mn_credit)
            .ok_or("MN credit total overflow")?;
        self.us_debit = self
            .us_debit
            .checked_add(other.us_debit)
            .ok_or("US debit total overflow")?;
        self.us_credit = self
            .us_credit
            .checked_add(other.us_credit)
            .ok_or("US credit total overflow")?;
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
    let journal_data = fs::read(journal_path)?;
    let accounts_data = fs::read(accounts_path)?;
    let annexes_data = fs::read(annexes_path)?;
    let centers_data = fs::read(cost_centers_path)?;
    let detail_data = comprobantes::translate_journal(&journal_data)?;
    let chart_data = comprobantes::translate_accounts(&accounts_data)?;
    if !vouchers::check_bytes(&detail_data, &chart_data, std::io::sink())? {
        return Err("unbalanced voucher; run journal-check for details".into());
    }

    let accounts = load_accounts(&accounts_data)?;
    let annexes = anexos::load_report_identities(&annexes_data)?;
    let centers = centros_costo::load_centers(&centers_data)?;
    let states = load_states(states_path)?;
    validate_source_vouchers(
        states_path,
        journal_path,
        &states,
        selection.month_start,
        selection.month_end,
    )?;

    let mut movements = load_movements(
        &journal_data,
        &accounts,
        &annexes,
        &centers,
        &states,
        selection,
    )?;
    movements.sort_by(|left, right| {
        (
            &left.project,
            &left.cost_center,
            &left.annex,
            &left.account,
            &left.date,
            &left.subjournal,
            &left.voucher,
            &left.sequence,
            left.source_row,
        )
            .cmp(&(
                &right.project,
                &right.cost_center,
                &right.annex,
                &right.account,
                &right.date,
                &right.subjournal,
                &right.voucher,
                &right.sequence,
                right.source_row,
            ))
    });
    write_report(&mut out, &movements, selection)
}

fn validate_selection(selection: Selection<'_>) -> Result<(), Box<dyn Error>> {
    for (value, label, max_len) in [
        (selection.project_start, "start project", 18),
        (selection.project_end, "end project", 18),
        (selection.cost_center_start, "start cost center", 6),
        (selection.cost_center_end, "end cost center", 6),
    ] {
        validate_bound(value, label, max_len)?;
    }
    for (start, end, label) in [
        (selection.project_start, selection.project_end, "project"),
        (
            selection.cost_center_start,
            selection.cost_center_end,
            "cost center",
        ),
    ] {
        if start != "-" && end != "-" && start > end {
            return Err(format!("{label} range start must not be after end").into());
        }
    }
    for (label, month) in [
        ("start month", selection.month_start),
        ("end month", selection.month_end),
    ] {
        if !comprobantes::valid_date(&format!("{month}-01")) {
            return Err(format!("{label} must use YYYY-MM format").into());
        }
    }
    if selection.month_start > selection.month_end {
        return Err("month range start must not be after end".into());
    }
    if !matches!(selection.language, "ES" | "EN") {
        return Err("language must be ES or EN".into());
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

fn load_states(path: &Path) -> Result<HashMap<(String, String, String), State>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let date = column(&headers, "date")?;
    let subjournal = column(&headers, "subjournal")?;
    let voucher = column(&headers, "voucher")?;
    let status = column(&headers, "status")?;
    let finalized_hash = column(&headers, "finalized_hash")?;
    let mut states = HashMap::new();
    for (index, record) in reader.records().enumerate() {
        let row = record?;
        let row_number = index + 2;
        if row.len() != headers.len() {
            return Err(
                format!("row {row_number}: state row has the wrong number of columns").into(),
            );
        }
        let key = (
            row[date].trim().to_owned(),
            row[subjournal].trim().to_owned(),
            row[voucher].trim().to_owned(),
        );
        let status_code = row[status].trim().to_owned();
        let hash = row[finalized_hash].trim();
        if key.0.is_empty()
            || key.1.is_empty()
            || key.2.is_empty()
            || !comprobantes::valid_date(&key.0)
            || !matches!(status_code.as_str(), "P" | "F")
            || (status_code == "P" && !hash.is_empty())
            || (status_code == "F" && hash.is_empty())
        {
            return Err(format!("row {row_number}: invalid voucher status row").into());
        }
        if states
            .insert(
                key.clone(),
                State {
                    date: key.0.clone(),
                    status: status_code,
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
    states: &HashMap<(String, String, String), State>,
    month_start: &str,
    month_end: &str,
) -> Result<(), Box<dyn Error>> {
    let mut ranges = BTreeMap::<String, (String, String)>::new();
    for ((_, _, voucher), state) in states {
        if state.status == "F"
            && state
                .date
                .get(..7)
                .is_some_and(|month| month >= month_start && month <= month_end)
        {
            extend_voucher_range(&mut ranges, &state.date[..7], voucher);
        }
    }
    let mut reader = csv::Reader::from_path(journal_path)?;
    let headers = reader.headers()?.clone();
    let date = column(&headers, "date")?;
    let voucher = column(&headers, "voucher")?;
    for (index, record) in reader.records().enumerate() {
        let row = record?;
        let row_number = index + 2;
        let row_date = row.get(date).ok_or("missing journal date")?.trim();
        if !comprobantes::valid_date(row_date) {
            return Err(format!("row {row_number}: invalid journal date").into());
        }
        let month = &row_date[..7];
        if month < month_start || month > month_end {
            continue;
        }
        let voucher_number = row.get(voucher).ok_or("missing voucher number")?.trim();
        if voucher_number.is_empty() {
            return Err(format!("row {row_number}: missing voucher number").into());
        }
        extend_voucher_range(&mut ranges, month, voucher_number);
    }
    for (month, (first, last)) in ranges {
        comprobantes::relacion::por_mes(
            states_path,
            journal_path,
            &month,
            "todos",
            &first,
            &last,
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

fn load_accounts(data: &[u8]) -> Result<BTreeMap<String, Account>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let code = column(&headers, "code")?;
    let name = column(&headers, "name")?;
    let kind = column(&headers, "type")?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let settings = plan_de_cuentas::load_account_settings(data)?;
    let mut accounts = BTreeMap::new();
    for (index, record) in reader.records().enumerate() {
        let row = record?;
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

fn load_movements(
    journal: &[u8],
    accounts: &BTreeMap<String, Account>,
    annexes: &BTreeMap<(String, String), anexos::ReportIdentity>,
    centers: &BTreeMap<String, String>,
    states: &HashMap<(String, String, String), State>,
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
    let project = column(&headers, "reference_annex")?;
    let cost_center = column(&headers, "cost_center")?;
    let sequence = optional_column(&headers, "sequence");
    let annex_type = optional_column(&headers, "annex_type");
    let annex = optional_column(&headers, "annex");
    let document_type = optional_column(&headers, "document_type");
    let document_number = optional_column(&headers, "document_number");
    let document_date = optional_column(&headers, "document_date");
    let due_date = optional_column(&headers, "due_date");
    let glosa = optional_column(&headers, "memo").or_else(|| optional_column(&headers, "glosa"));
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let mut movements = Vec::new();

    for (index, record) in reader.records().enumerate() {
        let row = record?;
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
        if !comprobantes::valid_date(posting_date) {
            return Err(format!("row {row_number}: invalid journal date").into());
        }
        let month = &posting_date[..7];
        if month < selection.month_start || month > selection.month_end {
            continue;
        }
        let project_code = row[project].trim();
        if project_code.is_empty()
            || !in_range(project_code, selection.project_start, selection.project_end)
        {
            continue;
        }
        let center_code = row[cost_center].trim();
        if center_code.is_empty()
            || !in_range(
                center_code,
                selection.cost_center_start,
                selection.cost_center_end,
            )
        {
            continue;
        }
        let account_code = row[account].trim();
        let account_info = accounts
            .get(account_code)
            .ok_or_else(|| format!("row {row_number}: unknown account {account_code}"))?;
        if account_info.kind == "X" {
            continue;
        }
        let project_type = &account_info.reference_annex_type;
        if project_type.is_empty() {
            continue;
        }
        let project_identity = annexes
            .get(&(project_type.clone(), project_code.to_owned()))
            .ok_or_else(|| {
                format!("row {row_number}: unknown project {project_type}/{project_code}")
            })?;
        let center_name = centers
            .get(center_code)
            .ok_or_else(|| format!("row {row_number}: unknown cost center {center_code}"))?;

        let subjournal_code = row[subjournal].trim().to_owned();
        let voucher_code = row[voucher].trim().to_owned();
        let state = states
            .get(&(
                posting_date.to_owned(),
                subjournal_code.clone(),
                voucher_code.clone(),
            ))
            .ok_or_else(|| format!("row {row_number}: missing voucher status"))?;
        if state.date != posting_date {
            return Err(
                format!("row {row_number}: voucher status date does not match detail").into(),
            );
        }
        if state.status != "F" {
            continue;
        }

        let raw_amount = cents(row[amount].trim())
            .map_err(|error| format!("row {row_number}: invalid amount: {error}"))?;
        if raw_amount < 0 {
            return Err(format!("row {row_number}: amount must not be negative").into());
        }
        let side_code = match row[side].trim() {
            "D" | "+" => "D",
            "H" | "-" => "H",
            _ => return Err(format!("row {row_number}: invalid debit/credit side").into()),
        };
        let currency_code = row[currency].trim();
        if !matches!(currency_code, "MN" | "US") {
            return Err(format!("row {row_number}: currency must be MN or US").into());
        }
        let regular_annex_type = value_at(&row, annex_type).trim();
        let regular_annex_code = value_at(&row, annex).trim();
        let regular_annex_name = if regular_annex_type.is_empty() || regular_annex_code.is_empty() {
            String::new()
        } else {
            annexes
                .get(&(regular_annex_type.to_owned(), regular_annex_code.to_owned()))
                .map(|identity| identity.name.clone())
                .unwrap_or_default()
        };
        movements.push(Movement {
            source_row: row_number,
            project_type: project_type.to_owned(),
            project: project_code.to_owned(),
            project_name: project_identity.name.clone(),
            cost_center: center_code.to_owned(),
            cost_center_name: center_name.clone(),
            annex_type: regular_annex_type.to_owned(),
            annex: regular_annex_code.to_owned(),
            annex_name: regular_annex_name,
            account: account_code.to_owned(),
            account_name: account_info.name.clone(),
            date: posting_date.to_owned(),
            subjournal: subjournal_code,
            voucher: voucher_code,
            sequence: value_at(&row, sequence).trim().to_owned(),
            document_type: value_at(&row, document_type).trim().to_owned(),
            document_number: value_at(&row, document_number).trim().to_owned(),
            document_date: value_at(&row, document_date).trim().to_owned(),
            due_date: value_at(&row, due_date).trim().to_owned(),
            glosa: value_at(&row, glosa).trim().to_owned(),
            currency: currency_code.to_owned(),
            side: side_code.to_owned(),
            amount: raw_amount,
        });
    }
    Ok(movements)
}

fn in_range(value: &str, start: &str, end: &str) -> bool {
    (start == "-" || value >= start) && (end == "-" || value <= end)
}

fn optional_column(headers: &csv::StringRecord, name: &str) -> Option<usize> {
    headers.iter().position(|header| header == name)
}

fn value_at(row: &csv::StringRecord, column: Option<usize>) -> &str {
    column.map(|index| &row[index]).unwrap_or_default()
}

fn write_report(
    out: &mut impl Write,
    movements: &[Movement],
    selection: Selection<'_>,
) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(Vec::new());
    writer.write_record(HEADERS)?;
    writer.write_record(criteria_row(selection))?;
    let mut groups =
        BTreeMap::<(String, String, String, String, String, String), Vec<&Movement>>::new();
    for movement in movements {
        groups
            .entry((
                movement.project_type.clone(),
                movement.project.clone(),
                movement.cost_center.clone(),
                movement.annex_type.clone(),
                movement.annex.clone(),
                movement.account.clone(),
            ))
            .or_default()
            .push(movement);
    }
    let mut grand = Totals::default();
    for (_key, entries) in groups {
        let first = entries.first().ok_or("empty report group")?;
        let mut totals = Totals::default();
        for movement in entries.iter().copied() {
            totals.add(movement)?;
            writer.write_record(detail_row(movement))?;
        }
        grand.add_totals(totals)?;
        writer.write_record(total_row("group_total", first, totals))?;
    }
    writer.write_record(grand_total_row(grand))?;
    writer.flush()?;
    out.write_all(&writer.into_inner()?)?;
    Ok(())
}

fn criteria_row(selection: Selection<'_>) -> Vec<String> {
    let mut row = vec![String::new(); HEADERS.len()];
    row[0] = "criteria".to_owned();
    row[1] = "partial".to_owned();
    row[2] = selection.language.to_owned();
    row[3] = selection.project_start.to_owned();
    row[4] = selection.project_end.to_owned();
    row[5] = selection.cost_center_start.to_owned();
    row[6] = selection.cost_center_end.to_owned();
    row[7] = selection.month_start.to_owned();
    row[8] = selection.month_end.to_owned();
    row[9] = "unverified".to_owned();
    row
}

fn detail_row(movement: &Movement) -> Vec<String> {
    let mut row = vec![String::new(); HEADERS.len()];
    row[0] = "detail".to_owned();
    row[1] = "partial".to_owned();
    row[10] = movement.project.clone();
    row[11] = movement.project_name.clone();
    row[12] = movement.cost_center.clone();
    row[13] = movement.cost_center_name.clone();
    row[14] = movement.annex_type.clone();
    row[15] = movement.annex.clone();
    row[16] = movement.annex_name.clone();
    row[17] = movement.account.clone();
    row[18] = movement.account_name.clone();
    row[19] = movement.date.clone();
    row[20] = movement.date[..7].to_owned();
    row[21] = movement.subjournal.clone();
    row[22] = movement.voucher.clone();
    row[23] = movement.sequence.clone();
    row[24] = movement.document_type.clone();
    row[25] = movement.document_number.clone();
    row[26] = movement.document_date.clone();
    row[27] = movement.due_date.clone();
    row[28] = movement.glosa.clone();
    row[29] = movement.currency.clone();
    row[30] = movement.side.clone();
    row[31] = money(movement.amount);
    if movement.currency == "MN" && movement.side == "D" {
        row[32] = money(movement.amount);
    } else if movement.currency == "MN" && movement.side == "H" {
        row[33] = money(movement.amount);
    } else if movement.currency == "US" && movement.side == "D" {
        row[34] = money(movement.amount);
    } else if movement.currency == "US" && movement.side == "H" {
        row[35] = money(movement.amount);
    }
    row[36] = movement.project_type.clone();
    row
}

fn total_row(kind: &str, first: &Movement, totals: Totals) -> Vec<String> {
    let mut row = vec![String::new(); HEADERS.len()];
    row[0] = kind.to_owned();
    row[1] = "partial".to_owned();
    row[10] = first.project.clone();
    row[11] = first.project_name.clone();
    row[12] = first.cost_center.clone();
    row[13] = first.cost_center_name.clone();
    row[14] = first.annex_type.clone();
    row[15] = first.annex.clone();
    row[16] = first.annex_name.clone();
    row[17] = first.account.clone();
    row[18] = first.account_name.clone();
    row[32] = money(totals.mn_debit);
    row[33] = money(totals.mn_credit);
    row[34] = money(totals.us_debit);
    row[35] = money(totals.us_credit);
    row[36] = first.project_type.clone();
    row
}

fn grand_total_row(totals: Totals) -> Vec<String> {
    let mut row = vec![String::new(); HEADERS.len()];
    row[0] = "grand_total".to_owned();
    row[1] = "partial".to_owned();
    row[11] = "TOTAL GENERAL".to_owned();
    row[32] = money(totals.mn_debit);
    row[33] = money(totals.mn_credit);
    row[34] = money(totals.us_debit);
    row[35] = money(totals.us_credit);
    row
}
