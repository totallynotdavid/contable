use crate::{
    contabilidad::importes::{cents, money},
    contabilidad::{balance_comprobacion, comprobantes},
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
    "period",
    "currency",
    "account_start",
    "account_end",
    "glosa",
    "extended_name",
    "print_date",
    "report_date",
    "account",
    "account_name",
    "date",
    "subjournal",
    "voucher",
    "memo",
    "contra_account",
    "contra_account_name",
    "debit",
    "credit",
    "opening_balance",
    "running_balance",
    "closing_balance",
    "scope",
];

#[derive(Clone, Copy)]
pub struct Selection<'a> {
    pub month: &'a str,
    pub account_start: &'a str,
    pub account_end: &'a str,
    pub currency: &'a str,
    pub glosa: &'a str,
    pub extended_name: &'a str,
    pub print_date: &'a str,
    pub report_date: &'a str,
    pub contra_summary: &'a str,
}

#[derive(Clone, Copy)]
enum Glosa {
    Principal,
    Movement,
}

impl Glosa {
    fn parse(value: &str) -> Result<Self, Box<dyn Error>> {
        match value {
            "principal" => Ok(Self::Principal),
            "movimientos" => Ok(Self::Movement),
            _ => Err("glosa must be principal or movimientos".into()),
        }
    }
}

struct Movement {
    source_row: usize,
    account: String,
    account_name: String,
    date: String,
    subjournal: String,
    voucher: String,
    memo: String,
    debit: i128,
    credit: i128,
}

#[derive(Default)]
struct Totals {
    opening: i128,
    debit: i128,
    credit: i128,
    closing: i128,
}

impl Totals {
    fn add_movement(&mut self, movement: &Movement) -> Result<(), Box<dyn Error>> {
        self.debit = self
            .debit
            .checked_add(movement.debit)
            .ok_or("debit total overflow")?;
        self.credit = self
            .credit
            .checked_add(movement.credit)
            .ok_or("credit total overflow")?;
        self.closing = self
            .closing
            .checked_add(movement.debit)
            .and_then(|value| value.checked_sub(movement.credit))
            .ok_or("running balance overflow")?;
        Ok(())
    }
}

type VoucherKey = (String, String, String);

pub fn emitir(
    periods: &Path,
    states: &Path,
    journal: &Path,
    accounts: &Path,
    rates: &Path,
    selection: Selection<'_>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    emitir_con_referencias(
        periods, states, journal, accounts, rates, None, None, selection, out,
    )
}

pub fn emitir_con_referencias(
    periods: &Path,
    states: &Path,
    journal: &Path,
    accounts: &Path,
    rates: &Path,
    annexes: Option<&Path>,
    document_types: Option<&Path>,
    selection: Selection<'_>,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate_selection(selection)?;
    let glosa = Glosa::parse(selection.glosa)?;
    let print_date = selection.print_date == "S";
    let report_date = if print_date {
        selection.report_date
    } else {
        ""
    };

    balance_comprobacion::emitir(
        periods,
        states,
        journal,
        accounts,
        rates,
        selection.month,
        balance_comprobacion::Filters {
            currency: Some(selection.currency),
            ..balance_comprobacion::Filters::default()
        },
        None,
        annexes,
        document_types,
        std::io::sink(),
    )?;

    let account_names = load_account_names(&fs::read(accounts)?)?;
    for code in [selection.account_start, selection.account_end] {
        if !account_names.contains_key(code) {
            return Err(format!("unknown account {code}").into());
        }
    }
    let selected_accounts = account_names
        .iter()
        .filter(|(code, _)| {
            code.starts_with("10")
                && code.as_str() >= selection.account_start
                && code.as_str() <= selection.account_end
        })
        .map(|(code, name)| (code.clone(), name.clone()))
        .collect::<BTreeMap<_, _>>();
    if selected_accounts.is_empty() {
        return Err("account range contains no class-10 cash accounts".into());
    }

    let descriptions = match glosa {
        Glosa::Principal => load_descriptions(&fs::read(states)?)?,
        Glosa::Movement => HashMap::new(),
    };
    let mut opening = BTreeMap::<String, i128>::new();
    let mut movements = Vec::new();
    let mut selected_vouchers = BTreeSet::new();
    select_movements(
        &fs::read(journal)?,
        selection,
        glosa,
        &descriptions,
        &selected_accounts,
        &mut opening,
        &mut movements,
        &mut selected_vouchers,
    )?;
    movements.sort_by(|left, right| {
        (
            &left.account,
            &left.date,
            &left.subjournal,
            &left.voucher,
            left.source_row,
        )
            .cmp(&(
                &right.account,
                &right.date,
                &right.subjournal,
                &right.voucher,
                right.source_row,
            ))
    });
    let contra_totals = if selection.contra_summary == "S" {
        load_contra_totals(journal, selection, &selected_vouchers, &account_names)?
    } else {
        BTreeMap::new()
    };

    let mut writer = csv::Writer::from_writer(Vec::new());
    writer.write_record(HEADERS)?;
    write_criteria(&mut writer, selection, report_date)?;

    let mut movements_by_account = BTreeMap::<String, Vec<&Movement>>::new();
    for movement in &movements {
        movements_by_account
            .entry(movement.account.clone())
            .or_default()
            .push(movement);
    }
    let mut general = Totals::default();
    for (account, name) in &selected_accounts {
        let account_movements = movements_by_account
            .get(account)
            .cloned()
            .unwrap_or_default();
        let opening_balance = opening.get(account).copied().unwrap_or_default();
        if opening_balance == 0 && account_movements.is_empty() {
            continue;
        }
        let mut total = Totals {
            opening: opening_balance,
            closing: opening_balance,
            ..Totals::default()
        };
        write_opening(&mut writer, selection, account, name, opening_balance)?;
        for movement in account_movements {
            total.add_movement(movement)?;
            write_movement(&mut writer, selection, movement, total.closing)?;
        }
        write_account_total(&mut writer, account, name, &total)?;
        general.opening = general
            .opening
            .checked_add(total.opening)
            .ok_or("opening balance total overflow")?;
        general.debit = general
            .debit
            .checked_add(total.debit)
            .ok_or("debit total overflow")?;
        general.credit = general
            .credit
            .checked_add(total.credit)
            .ok_or("credit total overflow")?;
        general.closing = general
            .closing
            .checked_add(total.closing)
            .ok_or("closing balance total overflow")?;
    }
    for (account, (debit, credit)) in &contra_totals {
        let name = account_names
            .get(account)
            .ok_or_else(|| format!("unknown contra account {account}"))?;
        write_contra_total(&mut writer, account, name, *debit, *credit)?;
    }
    write_general_total(&mut writer, selection, &general)?;
    writer.flush()?;
    out.write_all(&writer.into_inner()?)?;
    Ok(())
}

fn validate_selection(selection: Selection<'_>) -> Result<(), Box<dyn Error>> {
    if !comprobantes::valid_date(&format!("{}-01", selection.month)) {
        return Err("month must be YYYY-MM".into());
    }
    if !valid_account_bound(selection.account_start)
        || !valid_account_bound(selection.account_end)
        || selection.account_start > selection.account_end
        || !selection.account_start.starts_with("10")
        || !selection.account_end.starts_with("10")
    {
        return Err(
            "account range must be ordered class-10 account codes of one to eight digits".into(),
        );
    }
    if !matches!(selection.currency, "MN" | "US") {
        return Err("currency must be MN or US".into());
    }
    flag(selection.extended_name, "extended-name")?;
    let print_date = flag(selection.print_date, "print-date")?;
    flag(selection.contra_summary, "contra-summary")?;
    if print_date {
        if !comprobantes::valid_date(selection.report_date) {
            return Err("report date must be YYYY-MM-DD when print-date is S".into());
        }
    } else if selection.report_date != "-" {
        return Err("report date must be - when print-date is N".into());
    }
    Ok(())
}

fn flag(value: &str, name: &str) -> Result<bool, Box<dyn Error>> {
    match value {
        "S" => Ok(true),
        "N" => Ok(false),
        _ => Err(format!("{name} must be S or N").into()),
    }
}

fn valid_account_bound(value: &str) -> bool {
    !value.is_empty() && value.len() <= 8 && value.bytes().all(|byte| byte.is_ascii_digit())
}

fn load_account_names(data: &[u8]) -> Result<BTreeMap<String, String>, Box<dyn Error>> {
    Ok(
        crate::contabilidad::plan_de_cuentas::load_active_account_names(data)?
            .into_iter()
            .collect(),
    )
}

fn load_descriptions(data: &[u8]) -> Result<HashMap<VoucherKey, String>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let Some(description) = optional_column(&headers, "description")? else {
        return Ok(HashMap::new());
    };
    let date = column(&headers, "date")?;
    let subjournal = column(&headers, "subjournal")?;
    let voucher = column(&headers, "voucher")?;
    let mut descriptions = HashMap::new();
    for row in reader.records() {
        let row = row?;
        descriptions.insert(
            (
                row[date].to_owned(),
                row[subjournal].to_owned(),
                row[voucher].to_owned(),
            ),
            row[description].to_owned(),
        );
    }
    Ok(descriptions)
}

fn select_movements(
    data: &[u8],
    selection: Selection<'_>,
    glosa: Glosa,
    descriptions: &HashMap<VoucherKey, String>,
    accounts: &BTreeMap<String, String>,
    opening: &mut BTreeMap<String, i128>,
    movements: &mut Vec<Movement>,
    selected_vouchers: &mut BTreeSet<VoucherKey>,
) -> Result<(), Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let date = column(&headers, "date")?;
    let subjournal = column(&headers, "subjournal")?;
    let voucher = column(&headers, "voucher")?;
    let amounts = comprobantes::JournalAmounts::from_headers(&headers)?;
    let (currency, amount) = if amounts.has_bimonetary_columns() {
        (
            headers.iter().position(|header| header == "currency"),
            headers.iter().position(|header| header == "amount"),
        )
    } else {
        (
            Some(column(&headers, "currency")?),
            Some(column(&headers, "amount")?),
        )
    };
    let account = column(&headers, "account")?;
    let side = column(&headers, "side")?;
    let memo = optional_column(&headers, "memo")?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let row_number = index + 2;
        if vouchers::journal_row_is_deleted(&row, deleted_column, row_number)? {
            continue;
        }
        let movement_date = &row[date];
        if !comprobantes::valid_date(movement_date) {
            return Err(format!("row {row_number}: invalid voucher date").into());
        }
        let row_month = &movement_date[..7];
        if row_month > selection.month {
            continue;
        }
        let bimonetary = amounts.uses_bimonetary_amounts(&row);
        if bimonetary {
            if !amounts.has_amount_for_currency(&row, selection.currency) {
                continue;
            }
        } else if let Some(currency) = currency {
            if row.get(currency) != Some(selection.currency) {
                continue;
            }
        } else {
            return Err(
                format!("journal row {row_number}: journal detail has no currency amount").into(),
            );
        }
        let account_code = row[account].trim();
        let Some(account_name) = accounts.get(account_code) else {
            continue;
        };
        let Some(subjournal_code) = row.get(subjournal) else {
            return Err(format!("row {row_number}: missing subjournal").into());
        };
        let Some(voucher_code) = row.get(voucher) else {
            return Err(format!("row {row_number}: missing voucher").into());
        };
        if subjournal_code.trim().is_empty() || voucher_code.trim().is_empty() {
            return Err(format!("row {row_number}: missing voucher key").into());
        }
        let voucher_key = (
            movement_date.to_owned(),
            subjournal_code.trim().to_owned(),
            voucher_code.trim().to_owned(),
        );
        let value = if bimonetary {
            amounts
                .amount_for_currency_if_present(&row, selection.currency, row_number)?
                .ok_or_else(|| format!("row {row_number}: selected currency amount is missing"))?
        } else {
            let amount = amount.ok_or("journal has no amount column")?;
            cents(&row[amount]).map_err(|error| format!("row {row_number}: {error}"))?
        };
        let (debit, credit) = match &row[side] {
            "D" | "+" => (value, 0),
            "H" | "-" => (0, value),
            _ => return Err(format!("row {row_number}: invalid debit/credit side").into()),
        };
        if row_month < selection.month {
            let balance = opening.entry(account_code.to_owned()).or_default();
            *balance = balance
                .checked_add(debit)
                .and_then(|value| value.checked_sub(credit))
                .ok_or("opening balance overflow")?;
            continue;
        }
        let description = match glosa {
            Glosa::Principal => descriptions.get(&voucher_key).cloned().unwrap_or_default(),
            Glosa::Movement => value_at(&row, memo).to_owned(),
        };
        selected_vouchers.insert(voucher_key);
        movements.push(Movement {
            source_row: row_number,
            account: account_code.to_owned(),
            account_name: account_name.clone(),
            date: movement_date.to_owned(),
            subjournal: subjournal_code.trim().to_owned(),
            voucher: voucher_code.trim().to_owned(),
            memo: description,
            debit,
            credit,
        });
    }
    Ok(())
}

fn load_contra_totals(
    journal: &Path,
    selection: Selection<'_>,
    selected_vouchers: &BTreeSet<VoucherKey>,
    accounts: &BTreeMap<String, String>,
) -> Result<BTreeMap<String, (i128, i128)>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(journal)?;
    let headers = reader.headers()?.clone();
    let date = column(&headers, "date")?;
    let subjournal = column(&headers, "subjournal")?;
    let voucher = column(&headers, "voucher")?;
    let amounts = comprobantes::JournalAmounts::from_headers(&headers)?;
    let (currency, amount) = if amounts.has_bimonetary_columns() {
        (
            headers.iter().position(|header| header == "currency"),
            headers.iter().position(|header| header == "amount"),
        )
    } else {
        (
            Some(column(&headers, "currency")?),
            Some(column(&headers, "amount")?),
        )
    };
    let account = column(&headers, "account")?;
    let side = column(&headers, "side")?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let mut totals = BTreeMap::<String, (i128, i128)>::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let row_number = index + 2;
        if vouchers::journal_row_is_deleted(&row, deleted_column, row_number)? {
            continue;
        }
        let movement_date = &row[date];
        if !comprobantes::valid_date(movement_date) {
            return Err(format!("row {row_number}: invalid voucher date").into());
        }
        if movement_date.get(..7) != Some(selection.month) {
            continue;
        }
        let bimonetary = amounts.uses_bimonetary_amounts(&row);
        if bimonetary {
            if !amounts.has_amount_for_currency(&row, selection.currency) {
                continue;
            }
        } else if let Some(currency) = currency {
            if row.get(currency) != Some(selection.currency) {
                continue;
            }
        } else {
            return Err(
                format!("journal row {row_number}: journal detail has no currency amount").into(),
            );
        }
        let voucher_key = (
            movement_date.to_owned(),
            row[subjournal].trim().to_owned(),
            row[voucher].trim().to_owned(),
        );
        if !selected_vouchers.contains(&voucher_key) {
            continue;
        }
        let account_code = row[account].trim();
        if account_code.starts_with("10") {
            continue;
        }
        if !accounts.contains_key(account_code) {
            return Err(format!("row {row_number}: unknown contra account {account_code}").into());
        }
        let value = if bimonetary {
            amounts
                .amount_for_currency_if_present(&row, selection.currency, row_number)?
                .ok_or_else(|| format!("row {row_number}: selected currency amount is missing"))?
        } else {
            let amount = amount.ok_or("journal has no amount column")?;
            cents(&row[amount]).map_err(|error| format!("row {row_number}: {error}"))?
        };
        let total = totals.entry(account_code.to_owned()).or_default();
        match &row[side] {
            "D" | "+" => {
                total.0 = total.0.checked_add(value).ok_or("contra debit overflow")?;
            }
            "H" | "-" => {
                total.1 = total.1.checked_add(value).ok_or("contra credit overflow")?;
            }
            _ => return Err(format!("row {row_number}: invalid debit/credit side").into()),
        }
    }
    Ok(totals)
}

fn write_criteria(
    writer: &mut csv::Writer<Vec<u8>>,
    selection: Selection<'_>,
    report_date: &str,
) -> Result<(), Box<dyn Error>> {
    let mut row = vec![String::new(); HEADERS.len()];
    row[0] = "criteria".to_owned();
    row[1] = selection.month.to_owned();
    row[2] = selection.currency.to_owned();
    row[3] = selection.account_start.to_owned();
    row[4] = selection.account_end.to_owned();
    row[5] = selection.glosa.to_owned();
    row[6] = selection.extended_name.to_owned();
    row[7] = selection.print_date.to_owned();
    row[8] = report_date.to_owned();
    row[22] = "partial".to_owned();
    writer.write_record(row)?;
    Ok(())
}

fn write_opening(
    writer: &mut csv::Writer<Vec<u8>>,
    selection: Selection<'_>,
    account: &str,
    name: &str,
    opening: i128,
) -> Result<(), Box<dyn Error>> {
    let mut row = report_row("opening_balance", selection);
    row[9] = account.to_owned();
    row[10] = name.to_owned();
    row[19] = money(opening);
    row[20] = money(opening);
    row[21] = money(opening);
    writer.write_record(row)?;
    Ok(())
}

fn write_movement(
    writer: &mut csv::Writer<Vec<u8>>,
    selection: Selection<'_>,
    movement: &Movement,
    running_balance: i128,
) -> Result<(), Box<dyn Error>> {
    let mut row = report_row("movement", selection);
    row[9] = movement.account.clone();
    row[10] = movement.account_name.clone();
    row[11] = movement.date.clone();
    row[12] = movement.subjournal.clone();
    row[13] = movement.voucher.clone();
    row[14] = movement.memo.clone();
    row[17] = money(movement.debit);
    row[18] = money(movement.credit);
    row[20] = money(running_balance);
    writer.write_record(row)?;
    Ok(())
}

fn write_account_total(
    writer: &mut csv::Writer<Vec<u8>>,
    account: &str,
    name: &str,
    total: &Totals,
) -> Result<(), Box<dyn Error>> {
    let mut row = vec![String::new(); HEADERS.len()];
    row[0] = "account_total".to_owned();
    row[9] = account.to_owned();
    row[10] = name.to_owned();
    row[17] = money(total.debit);
    row[18] = money(total.credit);
    row[19] = money(total.opening);
    row[21] = money(total.closing);
    row[22] = "partial".to_owned();
    writer.write_record(row)?;
    Ok(())
}

fn write_contra_total(
    writer: &mut csv::Writer<Vec<u8>>,
    account: &str,
    name: &str,
    debit: i128,
    credit: i128,
) -> Result<(), Box<dyn Error>> {
    let mut row = vec![String::new(); HEADERS.len()];
    row[0] = "contra_account_total".to_owned();
    row[15] = account.to_owned();
    row[16] = name.to_owned();
    row[17] = money(debit);
    row[18] = money(credit);
    row[22] = "partial".to_owned();
    writer.write_record(row)?;
    Ok(())
}

fn write_general_total(
    writer: &mut csv::Writer<Vec<u8>>,
    selection: Selection<'_>,
    total: &Totals,
) -> Result<(), Box<dyn Error>> {
    let mut row = report_row("general_total", selection);
    row[17] = money(total.debit);
    row[18] = money(total.credit);
    row[19] = money(total.opening);
    row[21] = money(total.closing);
    writer.write_record(row)?;
    Ok(())
}

fn report_row(record_type: &str, selection: Selection<'_>) -> Vec<String> {
    let mut row = vec![String::new(); HEADERS.len()];
    row[0] = record_type.to_owned();
    row[1] = selection.month.to_owned();
    row[2] = selection.currency.to_owned();
    row[3] = selection.account_start.to_owned();
    row[4] = selection.account_end.to_owned();
    row[5] = selection.glosa.to_owned();
    row[6] = selection.extended_name.to_owned();
    row[7] = selection.print_date.to_owned();
    row[8] = if selection.print_date == "S" {
        selection.report_date.to_owned()
    } else {
        String::new()
    };
    row[22] = "partial".to_owned();
    row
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
    let column = matches.next();
    if matches.next().is_some() {
        return Err(format!("duplicate CSV column {name}").into());
    }
    Ok(column)
}

fn value_at(row: &csv::StringRecord, column: Option<usize>) -> &str {
    column.and_then(|index| row.get(index)).unwrap_or_default()
}
