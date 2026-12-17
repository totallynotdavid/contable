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
use time::{OffsetDateTime, format_description};

const HEADERS: [&str; 32] = [
    "record_type",
    "parity",
    "account",
    "account_name",
    "annex_type",
    "annex_selected",
    "annex_start",
    "annex_end",
    "date_start",
    "date_end",
    "glosa_mode",
    "print_datetime",
    "printed_at",
    "annex",
    "annex_name",
    "date",
    "subjournal",
    "voucher",
    "sequence",
    "document_type",
    "document_number",
    "document_date",
    "principal_glosa",
    "movement_glosa",
    "glosa",
    "currency",
    "mn_debit",
    "mn_credit",
    "mn_balance",
    "us_debit",
    "us_credit",
    "us_balance",
];

#[derive(Clone, Copy)]
pub struct Selection<'a> {
    pub account: &'a str,
    pub annex_selected: &'a str,
    pub annex_start: &'a str,
    pub annex_end: &'a str,
    pub date_start: &'a str,
    pub date_end: &'a str,
    pub glosa_mode: &'a str,
    pub print_datetime: &'a str,
}

struct Account {
    name: String,
    annex_type: String,
}

struct VoucherState {
    date: String,
    status: String,
    description: String,
}

struct Movement {
    source_row: usize,
    annex: String,
    annex_name: String,
    date: String,
    subjournal: String,
    voucher: String,
    sequence: String,
    document_type: String,
    document_number: String,
    document_date: String,
    principal_glosa: String,
    movement_glosa: String,
    glosa: String,
    currency: String,
    debit: i128,
    credit: i128,
}

#[derive(Default)]
struct Opening {
    annex_name: String,
    totals: Totals,
}

#[derive(Clone, Copy, Default)]
struct CurrencyTotals {
    debit: i128,
    credit: i128,
    balance: i128,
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
        self.balance = self
            .balance
            .checked_add(debit)
            .and_then(|balance| balance.checked_sub(credit))
            .ok_or("running balance overflow")?;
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
    out: impl Write,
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

    let account = load_account(&accounts_data, selection.account)?;
    let annex_identities = anexos::load_report_identities(&annexes_data)?;
    validate_annex_range(selection, &account, &annex_identities)?;
    let states = load_states(
        states_path,
        matches!(selection.glosa_mode, "principal" | "ambas"),
    )?;
    comprobantes::relacion::validar_hasta(states_path, journal_path, selection.date_end)?;
    let (openings, mut movements) = load_movements(
        &journal_data,
        &account,
        &annex_identities,
        &states,
        selection,
    )?;
    movements.sort_by(|left, right| {
        (
            &left.annex,
            &left.date,
            &left.subjournal,
            &left.voucher,
            &left.sequence,
            left.source_row,
        )
            .cmp(&(
                &right.annex,
                &right.date,
                &right.subjournal,
                &right.voucher,
                &right.sequence,
                right.source_row,
            ))
    });
    let printed_at = if selection.print_datetime == "S" {
        let format = format_description::parse_borrowed::<3>(
            "[year]-[month]-[day] [hour]:[minute]:[second] UTC",
        )?;
        OffsetDateTime::now_utc().format(&format)?
    } else {
        String::new()
    };
    write_report(&account, &openings, &movements, selection, &printed_at, out)
}

fn validate_selection(selection: Selection<'_>) -> Result<(), Box<dyn Error>> {
    if selection.account.is_empty()
        || selection.account.trim() != selection.account
        || selection.account.chars().count() > 8
        || selection.account.chars().any(char::is_control)
    {
        return Err("account must be an unpadded code of at most eight characters".into());
    }
    if !matches!(selection.annex_selected, "S" | "N") {
        return Err("annex selection must be S or N".into());
    }
    if selection.annex_selected == "N" {
        if selection.annex_start != "-" || selection.annex_end != "-" {
            return Err("annex bounds must be - when annex selection is N".into());
        }
    } else {
        for (value, label) in [
            (selection.annex_start, "start annex"),
            (selection.annex_end, "end annex"),
        ] {
            validate_annex_code(value, label)?;
        }
        if selection.annex_start > selection.annex_end {
            return Err("annex range start must not be after end".into());
        }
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
    if !matches!(selection.glosa_mode, "principal" | "movimiento" | "ambas") {
        return Err("glosa mode must be principal, movimiento, or ambas".into());
    }
    if !matches!(selection.print_datetime, "S" | "N") {
        return Err("print-datetime must be S or N".into());
    }
    Ok(())
}

fn validate_annex_code(value: &str, label: &str) -> Result<(), Box<dyn Error>> {
    if value.is_empty()
        || value.trim() != value
        || value.chars().count() > 18
        || value.chars().any(char::is_control)
    {
        return Err(format!("{label} must be an unpadded code of at most 18 characters").into());
    }
    Ok(())
}

fn load_account(data: &[u8], selected_code: &str) -> Result<Account, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let code = column(&headers, "code")?;
    let name = column(&headers, "name")?;
    let settings = plan_de_cuentas::load_account_settings(data)?;
    let mut selected = None;
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let row_number = index + 2;
        let account_code = row[code].trim();
        let account_name = row[name].trim();
        if account_code.is_empty() || account_name.is_empty() {
            return Err(format!("row {row_number}: account code and name are required").into());
        }
        if account_code == selected_code {
            let account_settings = settings
                .get(account_code)
                .ok_or_else(|| format!("row {row_number}: missing settings for {account_code}"))?;
            selected = Some(Account {
                name: account_name.to_owned(),
                annex_type: account_settings.annex_type.clone(),
            });
        }
    }
    selected.ok_or_else(|| format!("unknown account {selected_code}").into())
}

fn validate_annex_range(
    selection: Selection<'_>,
    account: &Account,
    annexes: &BTreeMap<(String, String), anexos::ReportIdentity>,
) -> Result<(), Box<dyn Error>> {
    if selection.annex_selected == "N" {
        return Ok(());
    }
    if account.annex_type.is_empty() {
        return Err("selected account has no annex type".into());
    }
    for annex in [selection.annex_start, selection.annex_end] {
        if !annexes.contains_key(&(account.annex_type.clone(), annex.to_owned())) {
            return Err(format!("unknown annex {}/{annex}", account.annex_type).into());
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
    let description = headers.iter().position(|header| header == "description");
    if require_description && description.is_none() {
        return Err("state CSV needs description for principal glosa".into());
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
            || !comprobantes::valid_date(&key.0)
            || !matches!(state_code.as_str(), "P" | "F")
            || (state_code == "P" && !hash.is_empty())
            || (state_code == "F" && hash.is_empty())
        {
            return Err(format!("row {row_number}: invalid voucher status row").into());
        }
        let state = VoucherState {
            date: key.0.clone(),
            status: state_code,
            description: description
                .map(|index| row[index].to_owned())
                .unwrap_or_default(),
        };
        if states.insert(key.clone(), state).is_some() {
            return Err(format!("duplicate voucher status {}/{}/{}", key.0, key.1, key.2).into());
        }
    }
    Ok(states)
}

fn load_movements(
    journal: &[u8],
    account: &Account,
    annex_identities: &BTreeMap<(String, String), anexos::ReportIdentity>,
    states: &HashMap<(String, String, String), VoucherState>,
    selection: Selection<'_>,
) -> Result<(BTreeMap<String, Opening>, Vec<Movement>), Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(journal);
    let headers = reader.headers()?.clone();
    let date = column(&headers, "date")?;
    let subjournal = column(&headers, "subjournal")?;
    let voucher = column(&headers, "voucher")?;
    let account_code = column(&headers, "account")?;
    let currency = column(&headers, "currency")?;
    let side = column(&headers, "side")?;
    let amount = column(&headers, "amount")?;
    let annex = column(&headers, "annex")?;
    let sequence = optional_column(&headers, "sequence");
    let document_type = optional_column(&headers, "document_type");
    let document_number = optional_column(&headers, "document_number");
    let document_date = optional_column(&headers, "document_date");
    let movement_glosa =
        optional_column(&headers, "memo").or_else(|| optional_column(&headers, "glosa"));
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    if matches!(selection.glosa_mode, "movimiento" | "ambas") && movement_glosa.is_none() {
        return Err("journal CSV needs memo or glosa for movement glosa".into());
    }
    let selected_start = selection.annex_selected == "S";
    let mut openings = BTreeMap::<String, Opening>::new();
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
        if row[account_code].trim() != selection.account {
            continue;
        }
        let posting_date = row[date].trim();
        if !comprobantes::valid_date(posting_date) {
            return Err(format!("row {row_number}: invalid voucher date").into());
        }
        if posting_date > selection.date_end {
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
        if state.date != posting_date {
            return Err(
                format!("row {row_number}: voucher status date does not match detail").into(),
            );
        }
        if state.status != "F" {
            continue;
        }
        let annex_code = row[annex].trim();
        if selected_start
            && (annex_code.is_empty()
                || annex_code < selection.annex_start
                || annex_code > selection.annex_end)
        {
            continue;
        }
        let annex_name = if annex_code.is_empty() {
            String::new()
        } else {
            if account.annex_type.is_empty() {
                return Err(format!(
                    "row {row_number}: account {} has an annex but no annex type",
                    selection.account
                )
                .into());
            }
            annex_identities
                .get(&(account.annex_type.clone(), annex_code.to_owned()))
                .ok_or_else(|| {
                    format!(
                        "row {row_number}: unknown annex {}/{annex_code}",
                        account.annex_type
                    )
                })?
                .name
                .clone()
        };
        let raw_amount = cents(row[amount].trim())
            .map_err(|error| format!("row {row_number}: invalid amount: {error}"))?;
        let (debit, credit) = match row[side].trim() {
            "D" | "+" => (raw_amount, 0),
            "H" | "-" => (0, raw_amount),
            _ => return Err(format!("row {row_number}: invalid debit/credit side").into()),
        };
        let currency_code = row[currency].trim();
        if !matches!(currency_code, "MN" | "US") {
            return Err(format!("row {row_number}: currency must be MN or US").into());
        }
        if posting_date < selection.date_start {
            let opening = openings.entry(annex_code.to_owned()).or_default();
            if opening.annex_name.is_empty() {
                opening.annex_name = annex_name;
            }
            match currency_code {
                "MN" => opening.totals.mn.add(debit, credit)?,
                "US" => opening.totals.us.add(debit, credit)?,
                _ => unreachable!("currency was validated above"),
            }
            continue;
        }
        let document_date = value_at(&row, document_date).to_owned();
        if !document_date.is_empty() && !comprobantes::valid_date(&document_date) {
            return Err(format!("row {row_number}: invalid document date").into());
        }
        let principal_glosa = state.description.trim().to_owned();
        let movement_glosa = value_at(&row, movement_glosa).trim().to_owned();
        let glosa = match selection.glosa_mode {
            "principal" => principal_glosa.clone(),
            "movimiento" => movement_glosa.clone(),
            "ambas" if principal_glosa.is_empty() => movement_glosa.clone(),
            "ambas" if movement_glosa.is_empty() => principal_glosa.clone(),
            "ambas" => format!("{principal_glosa} / {movement_glosa}"),
            _ => unreachable!("selection is validated before loading movements"),
        };
        movements.push(Movement {
            source_row: row_number,
            annex: annex_code.to_owned(),
            annex_name,
            date: posting_date.to_owned(),
            subjournal: subjournal_code,
            voucher: voucher_code,
            sequence: value_at(&row, sequence).trim().to_owned(),
            document_type: value_at(&row, document_type).trim().to_owned(),
            document_number: value_at(&row, document_number).trim().to_owned(),
            document_date,
            principal_glosa,
            movement_glosa,
            glosa,
            currency: currency_code.to_owned(),
            debit,
            credit,
        });
    }
    Ok((openings, movements))
}

fn write_report(
    account: &Account,
    openings: &BTreeMap<String, Opening>,
    movements: &[Movement],
    selection: Selection<'_>,
    printed_at: &str,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut groups = BTreeMap::<String, (String, Totals, Vec<&Movement>)>::new();
    for (annex, opening) in openings {
        groups.insert(
            annex.clone(),
            (opening.annex_name.clone(), opening.totals, Vec::new()),
        );
    }
    for movement in movements {
        let group = groups
            .entry(movement.annex.clone())
            .or_insert_with(|| (movement.annex_name.clone(), Totals::default(), Vec::new()));
        if group.0.is_empty() {
            group.0.clone_from(&movement.annex_name);
        }
        group.2.push(movement);
    }
    let mut writer = csv::Writer::from_writer(Vec::new());
    writer.write_record(HEADERS)?;
    writer.write_record(criteria_row(account, selection, printed_at))?;
    let mut grand_period = Totals::default();
    let mut grand_closing = Totals::default();
    for (annex, (annex_name, opening, entries)) in groups {
        let mut period = Totals::default();
        let mut running = opening;
        if opening.mn.debit != 0
            || opening.mn.credit != 0
            || opening.us.debit != 0
            || opening.us.credit != 0
        {
            writer.write_record(summary_row(
                "opening",
                account,
                selection,
                &annex,
                &annex_name,
                "SALDO ANTERIOR",
                Totals::default(),
                opening,
            ))?;
        }
        for movement in entries {
            period.add_movement(movement)?;
            running.add_movement(movement)?;
            writer.write_record(detail_row(movement, account, selection, running))?;
        }
        grand_period.add_totals(period)?;
        grand_closing.add_totals(running)?;
        writer.write_record(summary_row(
            "subtotal",
            account,
            selection,
            &annex,
            &annex_name,
            "TOTAL ANEXO",
            period,
            running,
        ))?;
    }
    writer.write_record(summary_row(
        "grand_total",
        account,
        selection,
        "",
        "TOTAL GENERAL",
        "TOTAL GENERAL",
        grand_period,
        grand_closing,
    ))?;
    writer.flush()?;
    out.write_all(&writer.into_inner()?)?;
    Ok(())
}

fn criteria_row(account: &Account, selection: Selection<'_>, printed_at: &str) -> Vec<String> {
    let mut row = vec![String::new(); HEADERS.len()];
    row[0] = "criteria".to_owned();
    row[1] = "partial".to_owned();
    row[2] = selection.account.to_owned();
    row[3] = account.name.clone();
    row[4] = account.annex_type.clone();
    row[5] = selection.annex_selected.to_owned();
    row[6] = selection.annex_start.to_owned();
    row[7] = selection.annex_end.to_owned();
    row[8] = selection.date_start.to_owned();
    row[9] = selection.date_end.to_owned();
    row[10] = selection.glosa_mode.to_owned();
    row[11] = selection.print_datetime.to_owned();
    row[12] = printed_at.to_owned();
    row
}

fn detail_row(
    movement: &Movement,
    account: &Account,
    selection: Selection<'_>,
    running: Totals,
) -> Vec<String> {
    let mut row = vec![String::new(); HEADERS.len()];
    row[0] = "detail".to_owned();
    row[1] = "partial".to_owned();
    row[2] = selection.account.to_owned();
    row[3] = account.name.clone();
    row[4] = account.annex_type.clone();
    row[5] = selection.annex_selected.to_owned();
    row[10] = selection.glosa_mode.to_owned();
    row[11] = selection.print_datetime.to_owned();
    row[13] = movement.annex.clone();
    row[14] = movement.annex_name.clone();
    row[15] = movement.date.clone();
    row[16] = movement.subjournal.clone();
    row[17] = movement.voucher.clone();
    row[18] = movement.sequence.clone();
    row[19] = movement.document_type.clone();
    row[20] = movement.document_number.clone();
    row[21] = movement.document_date.clone();
    row[22] = movement.principal_glosa.clone();
    row[23] = movement.movement_glosa.clone();
    row[24] = movement.glosa.clone();
    row[25] = movement.currency.clone();
    row[26] = money(if movement.currency == "MN" {
        movement.debit
    } else {
        0
    });
    row[27] = money(if movement.currency == "MN" {
        movement.credit
    } else {
        0
    });
    row[28] = money(running.mn.balance);
    row[29] = money(if movement.currency == "US" {
        movement.debit
    } else {
        0
    });
    row[30] = money(if movement.currency == "US" {
        movement.credit
    } else {
        0
    });
    row[31] = money(running.us.balance);
    row
}

fn summary_row(
    record_type: &str,
    account: &Account,
    selection: Selection<'_>,
    annex: &str,
    annex_name: &str,
    label: &str,
    period: Totals,
    closing: Totals,
) -> Vec<String> {
    let mut row = vec![String::new(); HEADERS.len()];
    row[0] = record_type.to_owned();
    row[1] = "partial".to_owned();
    row[2] = selection.account.to_owned();
    row[3] = account.name.clone();
    row[4] = account.annex_type.clone();
    row[5] = selection.annex_selected.to_owned();
    row[10] = selection.glosa_mode.to_owned();
    row[13] = annex.to_owned();
    row[14] = annex_name.to_owned();
    row[24] = label.to_owned();
    row[26] = money(period.mn.debit);
    row[27] = money(period.mn.credit);
    row[28] = money(closing.mn.balance);
    row[29] = money(period.us.debit);
    row[30] = money(period.us.credit);
    row[31] = money(closing.us.balance);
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
