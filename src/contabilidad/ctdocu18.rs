use crate::{
    contabilidad::{comprobantes, plan_de_cuentas},
    vouchers::{self, cents, column, money},
};
use std::{
    collections::{BTreeMap, HashMap},
    error::Error,
    fs,
    io::Write,
    path::Path,
};
use time::{OffsetDateTime, format_description};

const HEADERS: [&str; 29] = [
    "record_type",
    "parity",
    "balance_level",
    "form",
    "glosa_mode",
    "page_by_account",
    "print_datetime",
    "printed_at",
    "date_start",
    "date_end",
    "account_start",
    "account_end",
    "account",
    "account_name",
    "date",
    "subjournal",
    "voucher",
    "sequence",
    "document_type",
    "document_number",
    "document_date",
    "due_date",
    "glosa",
    "mn_debit",
    "mn_credit",
    "mn_balance",
    "us_debit",
    "us_credit",
    "us_balance",
];

#[derive(Clone, Copy)]
pub struct Selection<'a> {
    pub balance_level: &'a str,
    pub account_start: &'a str,
    pub account_end: &'a str,
    pub date_start: &'a str,
    pub date_end: &'a str,
    pub glosa_mode: &'a str,
    pub form: &'a str,
    pub page_by_account: &'a str,
    pub print_datetime: &'a str,
}

struct Movement {
    source_row: usize,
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
    debit: i128,
    credit: i128,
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
    states_path: Option<&Path>,
    journal: &Path,
    accounts: &Path,
    cost_centers_path: Option<&Path>,
    selection: Selection<'_>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate_selection(selection)?;
    let journal_data = fs::read(journal)?;
    let account_data = fs::read(accounts)?;
    let cost_center_data = cost_centers_path.map(fs::read).transpose()?;
    comprobantes::validate_account_types_with_cost_centers(
        &account_data,
        &journal_data,
        cost_center_data.as_deref(),
    )?;
    let details = comprobantes::translate_journal(&journal_data)?;
    let chart = comprobantes::translate_accounts(&account_data)?;
    if !vouchers::check_bytes(&details, &chart, std::io::sink())? {
        return Err("unbalanced voucher; run journal-check for details".into());
    }

    let account_names = load_account_names(&account_data)?;
    for account in [selection.account_start, selection.account_end] {
        if !account_names.contains_key(account) {
            return Err(format!("unknown account {account}").into());
        }
    }
    let settings = plan_de_cuentas::load_account_settings(&account_data)?;
    let principal_descriptions = if selection.glosa_mode == "principal" {
        Some(load_principal_descriptions(&fs::read(
            states_path.ok_or("states CSV is required for principal glosa")?,
        )?)?)
    } else {
        None
    };
    let (openings, mut movements) = load_movements(
        &journal_data,
        &account_names,
        &settings,
        principal_descriptions.as_ref(),
        selection,
    )?;
    movements.sort_by(|left, right| {
        (
            &left.account,
            &left.date,
            &left.subjournal,
            &left.voucher,
            &left.sequence,
            left.source_row,
        )
            .cmp(&(
                &right.account,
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
    write_report(
        &openings,
        &movements,
        &account_names,
        selection,
        &printed_at,
        out,
    )
}

fn validate_selection(selection: Selection<'_>) -> Result<(), Box<dyn Error>> {
    if !matches!(selection.balance_level, "2" | "3") {
        return Err("balance level must be 2 or 3".into());
    }
    if selection.account_start.is_empty()
        || selection.account_end.is_empty()
        || selection.account_start > selection.account_end
    {
        return Err("account range must be non-empty and ordered".into());
    }
    if !comprobantes::valid_date(selection.date_start)
        || !comprobantes::valid_date(selection.date_end)
        || selection.date_start > selection.date_end
    {
        return Err("date range must be ordered YYYY-MM-DD dates".into());
    }
    if !matches!(selection.glosa_mode, "principal" | "movimiento") {
        return Err("glosa mode must be principal or movimiento".into());
    }
    if !matches!(selection.form, "chico" | "grande") {
        return Err("form must be chico or grande".into());
    }
    if !matches!(selection.page_by_account, "S" | "N") {
        return Err("page-by-account must be S or N".into());
    }
    if !matches!(selection.print_datetime, "S" | "N") {
        return Err("print-datetime must be S or N".into());
    }
    Ok(())
}

fn load_account_names(data: &[u8]) -> Result<BTreeMap<String, String>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let code = column(&headers, "code")?;
    let name = column(&headers, "name")?;
    let mut accounts = BTreeMap::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let account = row[code].trim();
        let account_name = row[name].trim();
        if account.is_empty() || account_name.is_empty() {
            return Err(format!("account row {} has no code or name", index + 2).into());
        }
        if accounts
            .insert(account.to_owned(), account_name.to_owned())
            .is_some()
        {
            return Err(format!("duplicate account {account}").into());
        }
    }
    Ok(accounts)
}

fn load_principal_descriptions(
    data: &[u8],
) -> Result<HashMap<(String, String, String), String>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let date = column(&headers, "date")?;
    let subjournal = column(&headers, "subjournal")?;
    let voucher = column(&headers, "voucher")?;
    let description = column(&headers, "description")?;
    let mut descriptions = HashMap::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let key = (
            row[date].trim().to_owned(),
            row[subjournal].trim().to_owned(),
            row[voucher].trim().to_owned(),
        );
        if descriptions
            .insert(key, row[description].trim().to_owned())
            .is_some()
        {
            return Err(format!("duplicate state row {}", index + 2).into());
        }
    }
    Ok(descriptions)
}

fn load_movements(
    journal: &[u8],
    account_names: &BTreeMap<String, String>,
    settings: &HashMap<String, plan_de_cuentas::AccountSettings>,
    principal_descriptions: Option<&HashMap<(String, String, String), String>>,
    selection: Selection<'_>,
) -> Result<(BTreeMap<String, Totals>, Vec<Movement>), Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(journal);
    let headers = reader.headers()?.clone();
    let date = column(&headers, "date")?;
    let subjournal = column(&headers, "subjournal")?;
    let voucher = column(&headers, "voucher")?;
    let account = column(&headers, "account")?;
    let currency = column(&headers, "currency")?;
    let side = column(&headers, "side")?;
    let amount = column(&headers, "amount")?;
    let sequence = optional_column(&headers, "sequence");
    let document_type = optional_column(&headers, "document_type");
    let document_number = optional_column(&headers, "document_number");
    let document_date = optional_column(&headers, "document_date");
    let due_date = optional_column(&headers, "due_date");
    let movement_glosa =
        optional_column(&headers, "memo").or_else(|| optional_column(&headers, "glosa"));
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    if selection.glosa_mode == "movimiento" && movement_glosa.is_none() {
        return Err("journal CSV needs memo or glosa for movement glosa".into());
    }
    let mut openings = BTreeMap::<String, Totals>::new();
    let mut movements = Vec::new();

    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let source_row = index + 2;
        if vouchers::journal_row_is_deleted(&row, deleted_column, source_row)? {
            continue;
        }
        let account_code = row[account].trim();
        if account_code < selection.account_start || account_code > selection.account_end {
            continue;
        }
        let account_settings = settings
            .get(account_code)
            .ok_or_else(|| format!("row {source_row}: unknown account {account_code}"))?;
        if account_settings.balance_level != selection.balance_level {
            continue;
        }
        let posting_date = row[date].trim();
        if !comprobantes::valid_date(posting_date) {
            return Err(format!("row {source_row}: invalid voucher date").into());
        }
        if posting_date > selection.date_end {
            continue;
        }
        let account_name = account_names
            .get(account_code)
            .ok_or_else(|| format!("row {source_row}: unknown account {account_code}"))?
            .clone();
        let value = cents(&row[amount]).map_err(|error| format!("row {source_row}: {error}"))?;
        let (debit, credit) = match row[side].trim() {
            "D" | "+" => (value, 0),
            "H" | "-" => (0, value),
            _ => return Err(format!("row {source_row}: invalid debit/credit side").into()),
        };
        let currency_code = row[currency].trim();
        if !matches!(currency_code, "MN" | "US") {
            return Err(format!("row {source_row}: currency must be MN or US").into());
        }
        let subjournal_code = row[subjournal].trim().to_owned();
        let voucher_code = row[voucher].trim().to_owned();
        let glosa = if selection.glosa_mode == "principal" {
            principal_descriptions
                .and_then(|descriptions| {
                    descriptions.get(&(
                        posting_date.to_owned(),
                        subjournal_code.clone(),
                        voucher_code.clone(),
                    ))
                })
                .cloned()
                .unwrap_or_default()
        } else {
            value_at(&row, movement_glosa).trim().to_owned()
        };

        if posting_date < selection.date_start {
            openings
                .entry(account_code.to_owned())
                .or_default()
                .add_amount(currency_code, debit, credit)?;
            continue;
        }

        movements.push(Movement {
            source_row,
            account: account_code.to_owned(),
            account_name,
            date: posting_date.to_owned(),
            subjournal: subjournal_code,
            voucher: voucher_code,
            sequence: value_at(&row, sequence).trim().to_owned(),
            document_type: value_at(&row, document_type).trim().to_owned(),
            document_number: value_at(&row, document_number).trim().to_owned(),
            document_date: value_at(&row, document_date).trim().to_owned(),
            due_date: value_at(&row, due_date).trim().to_owned(),
            glosa,
            currency: currency_code.to_owned(),
            debit,
            credit,
        });
    }
    Ok((openings, movements))
}

impl Totals {
    fn add_amount(
        &mut self,
        currency: &str,
        debit: i128,
        credit: i128,
    ) -> Result<(), Box<dyn Error>> {
        match currency {
            "MN" => self.mn.add(debit, credit),
            "US" => self.us.add(debit, credit),
            _ => Err("currency must be MN or US".into()),
        }
    }
}

fn write_report(
    openings: &BTreeMap<String, Totals>,
    movements: &[Movement],
    account_names: &BTreeMap<String, String>,
    selection: Selection<'_>,
    printed_at: &str,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut accounts = BTreeMap::<String, Vec<&Movement>>::new();
    for movement in movements {
        accounts
            .entry(movement.account.clone())
            .or_default()
            .push(movement);
    }
    let account_codes: std::collections::BTreeSet<_> =
        openings.keys().chain(accounts.keys()).cloned().collect();
    let mut writer = csv::Writer::from_writer(Vec::new());
    writer.write_record(HEADERS)?;
    writer.write_record(criteria_row(selection, printed_at))?;
    let mut grand_period = Totals::default();
    let mut grand_closing = Totals::default();

    for account in account_codes {
        let account_name = account_names
            .get(&account)
            .map(String::as_str)
            .unwrap_or("");
        let opening = openings.get(&account).copied().unwrap_or_default();
        let entries = accounts
            .get(&account)
            .map(Vec::as_slice)
            .unwrap_or_default();
        let mut running = opening;
        let mut period = Totals::default();
        if openings.contains_key(&account) {
            writer.write_record(summary_row(
                "account_opening",
                &account,
                account_name,
                Totals::default(),
                opening,
            ))?;
        }
        for movement in entries {
            running.add_movement(movement)?;
            period.add_movement(movement)?;
            writer.write_record(detail_row(movement, selection, running))?;
        }
        grand_period.add_totals(period)?;
        grand_closing.add_totals(running)?;
        writer.write_record(summary_row(
            "account_total",
            &account,
            account_name,
            period,
            running,
        ))?;
    }
    writer.write_record(summary_row(
        "grand_total",
        "",
        "TOTAL GENERAL",
        grand_period,
        grand_closing,
    ))?;
    writer.flush()?;
    out.write_all(&writer.into_inner()?)?;
    Ok(())
}

fn criteria_row(selection: Selection<'_>, printed_at: &str) -> Vec<String> {
    let mut row = vec![String::new(); HEADERS.len()];
    row[0] = "criteria".to_owned();
    row[1] = "partial".to_owned();
    row[2] = selection.balance_level.to_owned();
    row[3] = selection.form.to_owned();
    row[4] = selection.glosa_mode.to_owned();
    row[5] = selection.page_by_account.to_owned();
    row[6] = selection.print_datetime.to_owned();
    row[7] = printed_at.to_owned();
    row[8] = selection.date_start.to_owned();
    row[9] = selection.date_end.to_owned();
    row[10] = selection.account_start.to_owned();
    row[11] = selection.account_end.to_owned();
    row
}

fn detail_row(movement: &Movement, selection: Selection<'_>, running: Totals) -> Vec<String> {
    let mut row = vec![String::new(); HEADERS.len()];
    row[0] = "detail".to_owned();
    row[1] = "partial".to_owned();
    row[2] = selection.balance_level.to_owned();
    row[3] = selection.form.to_owned();
    row[4] = selection.glosa_mode.to_owned();
    row[5] = selection.page_by_account.to_owned();
    row[6] = selection.print_datetime.to_owned();
    row[12] = movement.account.clone();
    row[13] = movement.account_name.clone();
    row[14] = movement.date.clone();
    row[15] = movement.subjournal.clone();
    row[16] = movement.voucher.clone();
    row[17] = movement.sequence.clone();
    row[18] = movement.document_type.clone();
    row[19] = movement.document_number.clone();
    row[20] = movement.document_date.clone();
    row[21] = movement.due_date.clone();
    row[22] = movement.glosa.clone();
    row[23] = money(if movement.currency == "MN" {
        movement.debit
    } else {
        0
    });
    row[24] = money(if movement.currency == "MN" {
        movement.credit
    } else {
        0
    });
    row[25] = money(running.mn.balance);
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
    row[28] = money(running.us.balance);
    row
}

fn summary_row(
    record_type: &str,
    account: &str,
    account_name: &str,
    period: Totals,
    closing: Totals,
) -> Vec<String> {
    let mut row = vec![String::new(); HEADERS.len()];
    row[0] = record_type.to_owned();
    row[1] = "partial".to_owned();
    row[12] = account.to_owned();
    row[13] = account_name.to_owned();
    row[23] = money(period.mn.debit);
    row[24] = money(period.mn.credit);
    row[25] = money(closing.mn.balance);
    row[26] = money(period.us.debit);
    row[27] = money(period.us.credit);
    row[28] = money(closing.us.balance);
    row
}

fn optional_column(headers: &csv::StringRecord, name: &str) -> Option<usize> {
    headers.iter().position(|header| header == name)
}

fn value_at(row: &csv::StringRecord, index: Option<usize>) -> &str {
    index.map(|index| row[index].trim()).unwrap_or("")
}
