use crate::{
    contabilidad::{comprobantes, periodos},
    vouchers::{cents, column, journal_row_is_deleted, money},
};
use std::{
    collections::{BTreeMap, HashMap},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

const HEADERS: [&str; 19] = [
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
    "debit",
    "credit",
    "running_balance",
    "scope",
];

#[derive(Clone, Copy)]
pub struct Selection<'a> {
    pub currency: &'a str,
    pub account_start: &'a str,
    pub account_end: &'a str,
    pub glosa: &'a str,
    pub extended_name: &'a str,
    pub print_date: &'a str,
    pub report_date: &'a str,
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
    debit: i128,
    credit: i128,
    balance: i128,
}

impl Totals {
    fn add(&mut self, movement: &Movement) -> Result<(), Box<dyn Error>> {
        self.debit = self
            .debit
            .checked_add(movement.debit)
            .ok_or("debit total overflow")?;
        self.credit = self
            .credit
            .checked_add(movement.credit)
            .ok_or("credit total overflow")?;
        self.balance = self
            .balance
            .checked_add(movement.debit)
            .and_then(|value| value.checked_sub(movement.credit))
            .ok_or("running balance overflow")?;
        Ok(())
    }
}

pub fn emitir(
    journal: &Path,
    accounts: &Path,
    periods: &Path,
    states: Option<&Path>,
    selection: Selection<'_>,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    if !matches!(selection.currency, "MN" | "US") {
        return Err("currency must be MN or US".into());
    }
    if selection.account_start.is_empty()
        || selection.account_end.is_empty()
        || selection.account_start > selection.account_end
    {
        return Err("account range must be non-empty and ordered".into());
    }
    let glosa = Glosa::parse(selection.glosa)?;
    flag(selection.extended_name, "extended-name")?;
    let print_date = flag(selection.print_date, "print-date")?;
    let report_date = if print_date {
        if !comprobantes::valid_date(selection.report_date) {
            return Err("report date must be YYYY-MM-DD when print-date is S".into());
        }
        selection.report_date
    } else {
        if selection.report_date != "-" {
            return Err("report date must be - when print-date is N".into());
        }
        ""
    };
    let month = periodos::ultimo_procesado(periods)?;
    let account_names = load_account_names(&fs::read(accounts)?)?;
    for code in [selection.account_start, selection.account_end] {
        if !account_names.contains_key(code) {
            return Err(format!("unknown account {code}").into());
        }
    }
    let descriptions = match glosa {
        Glosa::Principal => load_descriptions(&fs::read(
            states.ok_or("states CSV is required for the principal glosa")?,
        )?)?,
        Glosa::Movement => HashMap::new(),
    };
    let mut movements = select_movements(
        &fs::read(journal)?,
        &month,
        selection,
        glosa,
        &descriptions,
        &account_names,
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

    let mut writer = csv::Writer::from_writer(Vec::new());
    writer.write_record(HEADERS)?;
    write_criteria(&mut writer, &month, selection, report_date)?;
    let mut totals = BTreeMap::<String, Totals>::new();
    let mut running = BTreeMap::<String, i128>::new();
    for movement in &movements {
        let balance = running.entry(movement.account.clone()).or_default();
        *balance = balance
            .checked_add(movement.debit)
            .and_then(|value| value.checked_sub(movement.credit))
            .ok_or("running balance overflow")?;
        write_movement(
            &mut writer,
            &month,
            selection,
            report_date,
            movement,
            *balance,
        )?;
        totals
            .entry(movement.account.clone())
            .or_default()
            .add(movement)?;
    }
    let mut general = Totals::default();
    for (account, total) in &totals {
        write_total(
            &mut writer,
            "account_total",
            account,
            &account_names[account],
            total,
        )?;
        general.debit = general
            .debit
            .checked_add(total.debit)
            .ok_or("debit total overflow")?;
        general.credit = general
            .credit
            .checked_add(total.credit)
            .ok_or("credit total overflow")?;
        general.balance = general
            .balance
            .checked_add(total.balance)
            .ok_or("running balance overflow")?;
    }
    write_total(&mut writer, "general_total", "", "", &general)?;
    writer.flush()?;
    out.write_all(&writer.into_inner()?)?;
    Ok(())
}

fn flag(value: &str, name: &str) -> Result<bool, Box<dyn Error>> {
    match value {
        "S" => Ok(true),
        "N" => Ok(false),
        _ => Err(format!("{name} must be S or N").into()),
    }
}

fn load_account_names(data: &[u8]) -> Result<BTreeMap<String, String>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let code = column(&headers, "code")?;
    let name = column(&headers, "name")?;
    let mut names = BTreeMap::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        if row[code].is_empty() || row[name].is_empty() {
            return Err(format!("account row {} has no code or name", index + 2).into());
        }
        if names
            .insert(row[code].to_owned(), row[name].to_owned())
            .is_some()
        {
            return Err(format!("duplicate account {}", &row[code]).into());
        }
    }
    Ok(names)
}

fn load_descriptions(
    data: &[u8],
) -> Result<HashMap<(String, String, String), String>, Box<dyn Error>> {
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
    month: &str,
    selection: Selection<'_>,
    glosa: Glosa,
    descriptions: &HashMap<(String, String, String), String>,
    accounts: &BTreeMap<String, String>,
) -> Result<Vec<Movement>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let date = column(&headers, "date")?;
    let subjournal = column(&headers, "subjournal")?;
    let voucher = column(&headers, "voucher")?;
    let currency = column(&headers, "currency")?;
    let account = column(&headers, "account")?;
    let side = column(&headers, "side")?;
    let amount = column(&headers, "amount")?;
    let memo = optional_column(&headers, "memo")?;
    let deleted_column = headers.iter().position(|name| name == "_deleted");
    let mut movements = Vec::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let row_number = index + 2;
        if journal_row_is_deleted(&row, deleted_column, row_number)? {
            continue;
        }
        if row.get(currency) != Some(selection.currency) {
            continue;
        }
        let row_month = row[date]
            .get(..7)
            .ok_or_else(|| format!("row {}: invalid voucher date", index + 2))?;
        if row_month > month {
            continue;
        }
        if !comprobantes::valid_date(&row[date]) {
            return Err(format!("row {}: invalid voucher date", index + 2).into());
        }
        let account_code = row[account].trim();
        if account_code < selection.account_start || account_code > selection.account_end {
            continue;
        }
        let account_name = accounts
            .get(account_code)
            .ok_or_else(|| format!("row {}: unknown account {account_code}", index + 2))?;
        let subjournal_code = row[subjournal].trim();
        let voucher_code = row[voucher].trim();
        if subjournal_code.is_empty() || voucher_code.is_empty() {
            return Err(format!("row {}: missing voucher key", index + 2).into());
        }
        let amount = cents(&row[amount]).map_err(|error| format!("row {}: {error}", index + 2))?;
        let (debit, credit) = match &row[side] {
            "D" | "+" => (amount, 0),
            "H" | "-" => (0, amount),
            _ => return Err(format!("row {}: invalid debit/credit side", index + 2).into()),
        };
        let memo = match glosa {
            Glosa::Principal => descriptions
                .get(&(
                    row[date].to_owned(),
                    subjournal_code.to_owned(),
                    voucher_code.to_owned(),
                ))
                .cloned()
                .unwrap_or_default(),
            Glosa::Movement => value_at(&row, memo).to_owned(),
        };
        movements.push(Movement {
            source_row: index + 2,
            account: account_code.to_owned(),
            account_name: account_name.clone(),
            date: row[date].to_owned(),
            subjournal: subjournal_code.to_owned(),
            voucher: voucher_code.to_owned(),
            memo,
            debit,
            credit,
        });
    }
    Ok(movements)
}

fn write_criteria(
    writer: &mut csv::Writer<Vec<u8>>,
    month: &str,
    selection: Selection<'_>,
    report_date: &str,
) -> Result<(), Box<dyn Error>> {
    let mut row = vec![String::new(); HEADERS.len()];
    row[0] = "criteria".to_owned();
    row[1] = month.to_owned();
    row[2] = selection.currency.to_owned();
    row[3] = selection.account_start.to_owned();
    row[4] = selection.account_end.to_owned();
    row[5] = selection.glosa.to_owned();
    row[6] = selection.extended_name.to_owned();
    row[7] = selection.print_date.to_owned();
    row[8] = report_date.to_owned();
    row[18] = "partial".to_owned();
    writer.write_record(row)?;
    Ok(())
}

fn write_movement(
    writer: &mut csv::Writer<Vec<u8>>,
    month: &str,
    selection: Selection<'_>,
    report_date: &str,
    movement: &Movement,
    running_balance: i128,
) -> Result<(), Box<dyn Error>> {
    let mut row = vec![String::new(); HEADERS.len()];
    row[0] = "movement".to_owned();
    row[1] = month.to_owned();
    row[2] = selection.currency.to_owned();
    row[3] = selection.account_start.to_owned();
    row[4] = selection.account_end.to_owned();
    row[5] = selection.glosa.to_owned();
    row[6] = selection.extended_name.to_owned();
    row[7] = selection.print_date.to_owned();
    row[8] = report_date.to_owned();
    row[9] = movement.account.clone();
    row[10] = movement.account_name.clone();
    row[11] = movement.date.clone();
    row[12] = movement.subjournal.clone();
    row[13] = movement.voucher.clone();
    row[14] = movement.memo.clone();
    row[15] = money(movement.debit);
    row[16] = money(movement.credit);
    row[17] = money(running_balance);
    row[18] = "partial".to_owned();
    writer.write_record(row)?;
    Ok(())
}

fn write_total(
    writer: &mut csv::Writer<Vec<u8>>,
    record_type: &str,
    account: &str,
    name: &str,
    total: &Totals,
) -> Result<(), Box<dyn Error>> {
    let mut row = vec![String::new(); HEADERS.len()];
    row[0] = record_type.to_owned();
    row[9] = account.to_owned();
    row[10] = name.to_owned();
    row[15] = money(total.debit);
    row[16] = money(total.credit);
    row[17] = money(total.balance);
    row[18] = "partial".to_owned();
    writer.write_record(row)?;
    Ok(())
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
        return Err(format!("CSV has more than one {name} column").into());
    }
    Ok(column)
}

fn value_at(row: &csv::StringRecord, index: Option<usize>) -> &str {
    index.map(|index| &row[index]).unwrap_or("")
}
