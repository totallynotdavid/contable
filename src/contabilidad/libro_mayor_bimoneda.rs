use crate::{
    contabilidad::comprobantes::{self, JournalAmounts},
    contabilidad::importes::money,
    vouchers::{self, column},
};
use std::{
    collections::{BTreeMap, HashMap},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

const HEADERS: [&str; 21] = [
    "record_type",
    "scope",
    "account_start",
    "account_end",
    "glosa",
    "print_date",
    "report_date",
    "account",
    "account_name",
    "date",
    "currency",
    "exchange_rate",
    "subjournal",
    "voucher",
    "memo",
    "mn_debit",
    "mn_credit",
    "mn_balance",
    "us_debit",
    "us_credit",
    "us_balance",
];

#[derive(Clone, Copy)]
pub struct Selection<'a> {
    pub account_start: &'a str,
    pub account_end: &'a str,
    pub glosa: &'a str,
    pub print_date: &'a str,
    pub report_date: &'a str,
}

pub(crate) fn row_includes_currency(row_currency: &str, selected_currency: &str) -> bool {
    let row_currency = row_currency.trim();
    row_currency == selected_currency || row_currency == "MN/US"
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
    currency: String,
    exchange_rate: String,
    mn_debit: i128,
    mn_credit: i128,
    us_debit: i128,
    us_credit: i128,
}

#[derive(Default)]
struct VoucherMetadata {
    description: String,
    exchange_rate: String,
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
            .and_then(|value| value.checked_sub(credit))
            .ok_or("running balance overflow")?;
        Ok(())
    }
}

impl Totals {
    fn add_movement(&mut self, movement: &Movement) -> Result<(), Box<dyn Error>> {
        self.mn.add(movement.mn_debit, movement.mn_credit)?;
        self.us.add(movement.us_debit, movement.us_credit)
    }

    fn add_totals(&mut self, other: Self) -> Result<(), Box<dyn Error>> {
        self.mn.add(other.mn.debit, other.mn.credit)?;
        self.us.add(other.us.debit, other.us.credit)
    }
}

pub fn emitir(
    journal: &Path,
    accounts: &Path,
    states: Option<&Path>,
    cost_centers: Option<&Path>,
    annexes: Option<&Path>,
    document_types: Option<&Path>,
    selection: Selection<'_>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate_selection(selection)?;
    let glosa = Glosa::parse(selection.glosa)?;
    let report_date = if selection.print_date == "S" {
        selection.report_date
    } else {
        ""
    };

    let journal_data = fs::read(journal)?;
    let account_data = fs::read(accounts)?;
    let cost_center_data = cost_centers.map(fs::read).transpose()?;
    let annex_data = annexes.map(fs::read).transpose()?;
    let document_type_data = document_types.map(fs::read).transpose()?;
    comprobantes::validate_account_types_with_references(
        &account_data,
        &journal_data,
        cost_center_data.as_deref(),
        annex_data.as_deref(),
        document_type_data.as_deref(),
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
    let voucher_metadata = match states {
        Some(path) => load_voucher_metadata(&fs::read(path)?)?,
        None if matches!(glosa, Glosa::Principal) => {
            return Err("states CSV is required for the principal glosa".into());
        }
        None => HashMap::new(),
    };
    let mut movements = select_movements(
        &journal_data,
        selection,
        glosa,
        &voucher_metadata,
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

    write_workpaper(&movements, selection, report_date, out)
}

fn validate_selection(selection: Selection<'_>) -> Result<(), Box<dyn Error>> {
    if selection.account_start.is_empty()
        || selection.account_end.is_empty()
        || selection.account_start > selection.account_end
    {
        return Err("account range must be non-empty and ordered".into());
    }
    match selection.print_date {
        "S" if comprobantes::valid_date(selection.report_date) => Ok(()),
        "S" => Err("report date must be YYYY-MM-DD when print-date is S".into()),
        "N" if selection.report_date == "-" => Ok(()),
        "N" => Err("report date must be - when print-date is N".into()),
        _ => Err("print-date must be S or N".into()),
    }
}

fn load_account_names(data: &[u8]) -> Result<BTreeMap<String, String>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let code = column(&headers, "code")?;
    let name = column(&headers, "name")?;
    let is_deleted = headers.iter().position(|header| header == "_deleted");
    let mut accounts = BTreeMap::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        if let Some(column) = is_deleted {
            if vouchers::deleted(&row[column])
                .map_err(|error| format!("account row {}: {error}", index + 2))?
            {
                continue;
            }
        }
        let account = row[code].trim();
        if account.is_empty() || row[name].trim().is_empty() {
            return Err(format!("account row {} has no code or name", index + 2).into());
        }
        if accounts
            .insert(account.to_owned(), row[name].trim().to_owned())
            .is_some()
        {
            return Err(format!("duplicate account {account}").into());
        }
    }
    Ok(accounts)
}

fn load_voucher_metadata(
    data: &[u8],
) -> Result<HashMap<(String, String, String), VoucherMetadata>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let description = optional_column(&headers, "description")?;
    let exchange_rate = optional_column(&headers, "exchange_rate")?;
    if description.is_none() && exchange_rate.is_none() {
        return Ok(HashMap::new());
    }
    let date = column(&headers, "date")?;
    let subjournal = column(&headers, "subjournal")?;
    let voucher = column(&headers, "voucher")?;
    let mut metadata = HashMap::new();
    for row in reader.records() {
        let row = row?;
        let entry = metadata
            .entry((
                row[date].to_owned(),
                row[subjournal].to_owned(),
                row[voucher].to_owned(),
            ))
            .or_insert_with(VoucherMetadata::default);
        if let Some(description) = description {
            entry.description = row[description].to_owned();
        }
        if let Some(exchange_rate) = exchange_rate {
            entry.exchange_rate = row[exchange_rate].to_owned();
        }
    }
    Ok(metadata)
}

fn select_movements(
    data: &[u8],
    selection: Selection<'_>,
    glosa: Glosa,
    voucher_metadata: &HashMap<(String, String, String), VoucherMetadata>,
    accounts: &BTreeMap<String, String>,
) -> Result<Vec<Movement>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let date = column(&headers, "date")?;
    let subjournal = column(&headers, "subjournal")?;
    let voucher = column(&headers, "voucher")?;
    let account = column(&headers, "account")?;
    let side = column(&headers, "side")?;
    let journal_amounts = JournalAmounts::from_headers(&headers)?;
    let memo = optional_column(&headers, "memo")?;
    let exchange_rate = optional_column(&headers, "exchange_rate")?;
    let is_deleted = headers.iter().position(|header| header == "_deleted");
    let mut movements = Vec::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let row_number = index + 2;
        if let Some(column) = is_deleted {
            if vouchers::deleted(&row[column])
                .map_err(|error| format!("row {row_number}: {error}"))?
            {
                continue;
            }
        }
        if !comprobantes::valid_date(&row[date]) {
            return Err(format!("row {row_number}: invalid voucher date").into());
        }
        let account_code = row[account].trim();
        if account_code < selection.account_start || account_code > selection.account_end {
            continue;
        }
        let account_name = accounts
            .get(account_code)
            .ok_or_else(|| format!("row {row_number}: unknown account {account_code}"))?;
        let subjournal_code = row[subjournal].trim();
        let voucher_code = row[voucher].trim();
        if subjournal_code.is_empty() || voucher_code.is_empty() {
            return Err(format!("row {row_number}: missing voucher key").into());
        }
        let [mn_amount, us_amount] = journal_amounts.amounts_by_currency(&row, row_number)?;
        let (currency, mn_amount, us_amount) = match (mn_amount, us_amount) {
            (Some(mn), Some(us)) => ("MN/US", mn, us),
            (Some(mn), None) => ("MN", mn, 0),
            (None, Some(us)) => ("US", 0, us),
            (None, None) => {
                return Err(
                    format!("row {row_number}: journal detail has no currency amount").into(),
                );
            }
        };
        let (mn_debit, mn_credit, us_debit, us_credit) = match &row[side] {
            "D" | "+" => (mn_amount, 0, us_amount, 0),
            "H" | "-" => (0, mn_amount, 0, us_amount),
            _ => return Err(format!("row {row_number}: invalid debit/credit side").into()),
        };
        let voucher_key = (
            row[date].to_owned(),
            subjournal_code.to_owned(),
            voucher_code.to_owned(),
        );
        let metadata = voucher_metadata.get(&voucher_key);
        let memo = match glosa {
            Glosa::Principal => metadata
                .map(|values| values.description.clone())
                .unwrap_or_default(),
            Glosa::Movement => value_at(&row, memo).to_owned(),
        };
        let detail_rate = value_at(&row, exchange_rate);
        let exchange_rate = if detail_rate.is_empty() {
            metadata
                .map(|values| values.exchange_rate.as_str())
                .unwrap_or("")
        } else {
            detail_rate
        };
        movements.push(Movement {
            source_row: row_number,
            account: account_code.to_owned(),
            account_name: account_name.clone(),
            date: row[date].to_owned(),
            subjournal: subjournal_code.to_owned(),
            voucher: voucher_code.to_owned(),
            memo,
            currency: currency.to_owned(),
            exchange_rate: exchange_rate.to_owned(),
            mn_debit,
            mn_credit,
            us_debit,
            us_credit,
        });
    }
    Ok(movements)
}

fn write_workpaper(
    movements: &[Movement],
    selection: Selection<'_>,
    report_date: &str,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(Vec::new());
    writer.write_record(HEADERS)?;
    let mut criteria = vec![String::new(); HEADERS.len()];
    criteria[0] = "criteria".to_owned();
    criteria[1] = "partial".to_owned();
    criteria[2] = selection.account_start.to_owned();
    criteria[3] = selection.account_end.to_owned();
    criteria[4] = selection.glosa.to_owned();
    criteria[5] = selection.print_date.to_owned();
    criteria[6] = report_date.to_owned();
    writer.write_record(criteria)?;

    let mut balances = BTreeMap::<(String, String), i128>::new();
    let mut totals = BTreeMap::<String, Totals>::new();
    let mut account_names = BTreeMap::<String, String>::new();
    for movement in movements {
        account_names
            .entry(movement.account.clone())
            .or_insert_with(|| movement.account_name.clone());
        for (currency, debit, credit) in [
            ("MN", movement.mn_debit, movement.mn_credit),
            ("US", movement.us_debit, movement.us_credit),
        ] {
            let key = (movement.account.clone(), currency.to_owned());
            let balance = balances.entry(key).or_default();
            *balance = balance
                .checked_add(debit)
                .and_then(|value| value.checked_sub(credit))
                .ok_or("running balance overflow")?;
        }
        let account_total = totals.entry(movement.account.clone()).or_default();
        account_total.add_movement(movement)?;
        write_movement(&mut writer, movement, selection, report_date, &balances)?;
    }

    let mut general = Totals::default();
    for (account, account_totals) in &totals {
        general.add_totals(*account_totals)?;
        write_total(
            &mut writer,
            "account_total",
            account,
            &account_names[account],
            &account_totals,
        )?;
    }
    write_total(&mut writer, "general_total", "", "TOTAL GENERAL", &general)?;
    writer.flush()?;
    out.write_all(&writer.into_inner()?)?;
    Ok(())
}

fn write_movement(
    writer: &mut csv::Writer<Vec<u8>>,
    movement: &Movement,
    selection: Selection<'_>,
    report_date: &str,
    balances: &BTreeMap<(String, String), i128>,
) -> Result<(), Box<dyn Error>> {
    let mn_balance = balances
        .get(&(movement.account.clone(), "MN".to_owned()))
        .copied()
        .unwrap_or_default();
    let us_balance = balances
        .get(&(movement.account.clone(), "US".to_owned()))
        .copied()
        .unwrap_or_default();
    writer.write_record([
        "movement".to_owned(),
        "partial".to_owned(),
        selection.account_start.to_owned(),
        selection.account_end.to_owned(),
        selection.glosa.to_owned(),
        selection.print_date.to_owned(),
        report_date.to_owned(),
        movement.account.clone(),
        movement.account_name.clone(),
        movement.date.clone(),
        movement.currency.clone(),
        movement.exchange_rate.clone(),
        movement.subjournal.clone(),
        movement.voucher.clone(),
        movement.memo.clone(),
        money(movement.mn_debit),
        money(movement.mn_credit),
        money(mn_balance),
        money(movement.us_debit),
        money(movement.us_credit),
        money(us_balance),
    ])?;
    Ok(())
}

fn write_total(
    writer: &mut csv::Writer<Vec<u8>>,
    record_type: &str,
    account: &str,
    account_name: &str,
    totals: &Totals,
) -> Result<(), Box<dyn Error>> {
    let mut row = vec![String::new(); HEADERS.len()];
    row[0] = record_type.to_owned();
    row[1] = "partial".to_owned();
    row[7] = account.to_owned();
    row[8] = account_name.to_owned();
    row[15] = money(totals.mn.debit);
    row[16] = money(totals.mn.credit);
    row[17] = money(totals.mn.balance);
    row[18] = money(totals.us.debit);
    row[19] = money(totals.us.credit);
    row[20] = money(totals.us.balance);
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
