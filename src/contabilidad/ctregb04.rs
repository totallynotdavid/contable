use crate::{
    contabilidad::{comprobantes, consolidacion},
    vouchers::{cents, column, journal_row_is_deleted, money},
};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    error::Error,
    fs,
    io::Write,
    path::Path,
};
use time::OffsetDateTime;

const HEADERS: [&str; 33] = [
    "record_type",
    "month",
    "account_start",
    "account_end",
    "report_currency",
    "glosa_mode",
    "spacing",
    "print_date",
    "report_date",
    "account",
    "account_name",
    "date",
    "document_type",
    "document_number",
    "document_date",
    "subjournal",
    "voucher",
    "currency_code",
    "glosa",
    "principal_glosa",
    "movement_glosa",
    "reference_subjournal",
    "reference_voucher",
    "exchange_rate",
    "mn_debit",
    "mn_credit",
    "us_debit",
    "us_credit",
    "mn_opening_balance",
    "mn_running_balance",
    "us_opening_balance",
    "us_running_balance",
    "scope",
];

#[derive(Clone, Copy)]
pub struct Selection<'a> {
    pub month: &'a str,
    pub account_start: &'a str,
    pub account_end: &'a str,
    pub currency: &'a str,
    pub glosa_mode: &'a str,
    pub spacing: &'a str,
    pub print_date: &'a str,
}

#[derive(Clone, Copy)]
enum GlosaMode {
    Principal,
    Movement,
    Both,
}

impl GlosaMode {
    fn parse(value: &str) -> Result<Self, Box<dyn Error>> {
        match value {
            "principal" => Ok(Self::Principal),
            "movimientos" => Ok(Self::Movement),
            "ambas" => Ok(Self::Both),
            _ => Err("glosa must be principal, movimientos, or ambas".into()),
        }
    }
}

#[derive(Clone, Copy, Default)]
struct Amounts {
    mn_debit: i128,
    mn_credit: i128,
    us_debit: i128,
    us_credit: i128,
}

impl Amounts {
    fn add(&mut self, other: Self) -> Result<(), Box<dyn Error>> {
        self.mn_debit = self
            .mn_debit
            .checked_add(other.mn_debit)
            .ok_or("MN debit overflow")?;
        self.mn_credit = self
            .mn_credit
            .checked_add(other.mn_credit)
            .ok_or("MN credit overflow")?;
        self.us_debit = self
            .us_debit
            .checked_add(other.us_debit)
            .ok_or("US debit overflow")?;
        self.us_credit = self
            .us_credit
            .checked_add(other.us_credit)
            .ok_or("US credit overflow")?;
        Ok(())
    }

    fn balances(self) -> Result<(i128, i128), Box<dyn Error>> {
        Ok((
            self.mn_debit
                .checked_sub(self.mn_credit)
                .ok_or("MN balance overflow")?,
            self.us_debit
                .checked_sub(self.us_credit)
                .ok_or("US balance overflow")?,
        ))
    }
}

type VoucherKey = (String, String, String);

struct Account {
    name: String,
}

struct Movement {
    source_row: usize,
    date: String,
    document_type: String,
    document_number: String,
    document_date: String,
    subjournal: String,
    voucher: String,
    currency_code: String,
    principal_glosa: String,
    movement_glosa: String,
    reference_subjournal: String,
    reference_voucher: String,
    exchange_rate: String,
    amounts: Amounts,
}

pub fn emitir(
    states: &Path,
    journal: &Path,
    accounts: &Path,
    cost_centers_path: Option<&Path>,
    annexes_path: Option<&Path>,
    document_types_path: Option<&Path>,
    selection: Selection<'_>,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate_selection(selection)?;
    let glosa_mode = GlosaMode::parse(selection.glosa_mode)?;
    let start = account_number(selection.account_start)?;
    let end = account_number(selection.account_end)?;
    let cutoff = month_end(selection.month)?;
    consolidacion::verificar_vouchers_hasta_fecha(
        states,
        journal,
        accounts,
        &cutoff,
        cost_centers_path,
        annexes_path,
        document_types_path,
    )?;

    let account_map = load_accounts(&fs::read(accounts)?)?;
    let principal_glosas = load_principal_glosas(&fs::read(states)?)?;
    let (opening, mut movements) = read_journal(
        &fs::read(journal)?,
        selection,
        start,
        end,
        &account_map,
        &principal_glosas,
    )?;
    if movements.is_empty() && opening.is_empty() {
        return Err("account range has no balance through selected month".into());
    }
    movements.sort_by(|left, right| {
        (
            &left.0,
            &left.1.date,
            &left.1.subjournal,
            &left.1.voucher,
            left.1.source_row,
        )
            .cmp(&(
                &right.0,
                &right.1.date,
                &right.1.subjournal,
                &right.1.voucher,
                right.1.source_row,
            ))
    });

    let report_date = if selection.print_date == "S" {
        OffsetDateTime::now_utc().date().to_string()
    } else {
        String::new()
    };
    let mut writer = csv::Writer::from_writer(Vec::new());
    writer.write_record(HEADERS)?;
    writer.write_record(criteria(selection, &report_date))?;

    let mut movements_by_account = BTreeMap::<String, Vec<Movement>>::new();
    for (account, movement) in movements {
        movements_by_account
            .entry(account)
            .or_default()
            .push(movement);
    }
    let mut accounts_to_emit = opening
        .keys()
        .chain(movements_by_account.keys())
        .cloned()
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect::<Vec<_>>();
    accounts_to_emit.sort_by(|left, right| {
        account_number(left)
            .unwrap_or(u32::MAX)
            .cmp(&account_number(right).unwrap_or(u32::MAX))
            .then_with(|| left.cmp(right))
    });
    for account_code in accounts_to_emit {
        let account = account_map
            .get(&account_code)
            .ok_or_else(|| format!("unknown account {account_code}"))?;
        let initial = opening.get(&account_code).copied().unwrap_or_default();
        let (mut mn_running, mut us_running) = initial.balances()?;
        let mut total = Amounts::default();
        let mut opening_row = row("opening_balance", selection, &report_date);
        fill_account(&mut opening_row, &account_code, &account.name);
        opening_row[28] = amount_field(mn_running, selection.currency, "MN");
        opening_row[29] = amount_field(mn_running, selection.currency, "MN");
        opening_row[30] = amount_field(us_running, selection.currency, "US");
        opening_row[31] = amount_field(us_running, selection.currency, "US");
        writer.write_record(opening_row)?;

        if let Some(account_movements) = movements_by_account.get(&account_code) {
            for movement in account_movements {
                total.add(movement.amounts)?;
                mn_running = mn_running
                    .checked_add(movement.amounts.mn_debit)
                    .and_then(|value| value.checked_sub(movement.amounts.mn_credit))
                    .ok_or("MN running balance overflow")?;
                us_running = us_running
                    .checked_add(movement.amounts.us_debit)
                    .and_then(|value| value.checked_sub(movement.amounts.us_credit))
                    .ok_or("US running balance overflow")?;
                let mut movement_row = row("movement", selection, &report_date);
                fill_account(&mut movement_row, &account_code, &account.name);
                movement_row[11] = movement.date.clone();
                movement_row[12] = movement.document_type.clone();
                movement_row[13] = movement.document_number.clone();
                movement_row[14] = movement.document_date.clone();
                movement_row[15] = movement.subjournal.clone();
                movement_row[16] = movement.voucher.clone();
                movement_row[17] = movement.currency_code.clone();
                movement_row[18] = display_glosa(glosa_mode, movement);
                movement_row[19] = movement.principal_glosa.clone();
                movement_row[20] = movement.movement_glosa.clone();
                movement_row[21] = movement.reference_subjournal.clone();
                movement_row[22] = movement.reference_voucher.clone();
                movement_row[23] = movement.exchange_rate.clone();
                movement_row[24] =
                    amount_field(movement.amounts.mn_debit, selection.currency, "MN");
                movement_row[25] =
                    amount_field(movement.amounts.mn_credit, selection.currency, "MN");
                movement_row[26] =
                    amount_field(movement.amounts.us_debit, selection.currency, "US");
                movement_row[27] =
                    amount_field(movement.amounts.us_credit, selection.currency, "US");
                movement_row[29] = amount_field(mn_running, selection.currency, "MN");
                movement_row[31] = amount_field(us_running, selection.currency, "US");
                writer.write_record(movement_row)?;
            }
        }

        let mut total_row = row("account_total", selection, &report_date);
        fill_account(&mut total_row, &account_code, &account.name);
        let (mn_opening, us_opening) = initial.balances()?;
        total_row[24] = amount_field(total.mn_debit, selection.currency, "MN");
        total_row[25] = amount_field(total.mn_credit, selection.currency, "MN");
        total_row[26] = amount_field(total.us_debit, selection.currency, "US");
        total_row[27] = amount_field(total.us_credit, selection.currency, "US");
        total_row[28] = amount_field(mn_opening, selection.currency, "MN");
        total_row[29] = amount_field(mn_running, selection.currency, "MN");
        total_row[30] = amount_field(us_opening, selection.currency, "US");
        total_row[31] = amount_field(us_running, selection.currency, "US");
        writer.write_record(total_row)?;
    }

    writer.flush()?;
    out.write_all(&writer.into_inner()?)?;
    Ok(())
}

fn validate_selection(selection: Selection<'_>) -> Result<(), Box<dyn Error>> {
    if selection.month.len() != 7 || !comprobantes::valid_date(&format!("{}-01", selection.month)) {
        return Err("month must be YYYY-MM".into());
    }
    for (label, value) in [
        ("account start", selection.account_start),
        ("account end", selection.account_end),
    ] {
        if value.is_empty() || value.len() > 8 || !value.bytes().all(|byte| byte.is_ascii_digit()) {
            return Err(format!("{label} must be a one-to-eight-digit code").into());
        }
    }
    if account_number(selection.account_start)? > account_number(selection.account_end)? {
        return Err("account start must not be greater than account end".into());
    }
    if !matches!(selection.currency, "MN" | "US" | "XX") {
        return Err("report currency must be MN, US, or XX".into());
    }
    if !matches!(selection.spacing, "1" | "2") {
        return Err("spacing must be 1 or 2".into());
    }
    if !matches!(selection.print_date, "S" | "N") {
        return Err("print-date must be S or N".into());
    }
    Ok(())
}

fn account_number(account: &str) -> Result<u32, Box<dyn Error>> {
    Ok(account.parse()?)
}

fn month_end(month: &str) -> Result<String, Box<dyn Error>> {
    let year = month[..4].parse::<u32>()?;
    let month_number = month[5..].parse::<u32>()?;
    let last_day = match month_number {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if year % 400 == 0 || (year % 4 == 0 && year % 100 != 0) => 29,
        2 => 28,
        _ => return Err("month must be YYYY-MM".into()),
    };
    Ok(format!("{month}-{last_day:02}"))
}

fn load_accounts(data: &[u8]) -> Result<HashMap<String, Account>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let code = column(&headers, "code")?;
    let name = column(&headers, "name")?;
    let mut accounts = HashMap::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let account_code = row[code].trim().to_owned();
        let account_name = row[name].trim().to_owned();
        if account_code.is_empty() || account_name.is_empty() {
            return Err(format!("account row {} has no code or name", index + 2).into());
        }
        if accounts
            .insert(account_code.clone(), Account { name: account_name })
            .is_some()
        {
            return Err(format!("duplicate account {account_code}").into());
        }
    }
    Ok(accounts)
}

fn load_principal_glosas(data: &[u8]) -> Result<HashMap<VoucherKey, String>, Box<dyn Error>> {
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
                row[subjournal].trim().to_owned(),
                row[voucher].trim().to_owned(),
            ),
            row[description].to_owned(),
        );
    }
    Ok(descriptions)
}

fn read_journal(
    data: &[u8],
    selection: Selection<'_>,
    start: u32,
    end: u32,
    accounts: &HashMap<String, Account>,
    principal_glosas: &HashMap<VoucherKey, String>,
) -> Result<(BTreeMap<String, Amounts>, Vec<(String, Movement)>), Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let date = column(&headers, "date")?;
    let subjournal = column(&headers, "subjournal")?;
    let voucher = column(&headers, "voucher")?;
    let account = column(&headers, "account")?;
    let side = column(&headers, "side")?;
    let currency = column(&headers, "currency")?;
    let amount = column(&headers, "amount")?;
    let memo = optional_column(&headers, "memo")?;
    let document_type = optional_column(&headers, "document_type")?;
    let document_number = optional_column(&headers, "document_number")?;
    let document_date = optional_column(&headers, "document_date")?;
    let reference_subjournal = optional_column(&headers, "reference_subjournal")?;
    let reference_voucher = optional_column(&headers, "reference_voucher")?;
    let exchange_rate = optional_column(&headers, "exchange_rate")?;
    let cutoff = month_end(selection.month)?;
    let mut opening = BTreeMap::<String, Amounts>::new();
    let mut movements = Vec::new();
    let deleted_column = headers.iter().position(|name| name == "_deleted");

    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let row_number = index + 2;
        if journal_row_is_deleted(&row, deleted_column, row_number)? {
            continue;
        }
        let movement_date = row.get(date).unwrap_or_default();
        if !comprobantes::valid_date(movement_date) {
            return Err(format!("row {row_number}: invalid voucher date").into());
        }
        if movement_date > cutoff.as_str() {
            continue;
        }
        let account_code = row.get(account).unwrap_or_default().trim();
        let account_value = account_number(account_code)
            .map_err(|_| format!("row {row_number}: invalid account code"))?;
        if !(start..=end).contains(&account_value) {
            continue;
        }
        let currency_code = row.get(currency).unwrap_or_default();
        if !matches!(currency_code, "MN" | "US") {
            return Err(format!("row {row_number}: currency must be MN or US").into());
        }
        if selection.currency != "XX" && selection.currency != currency_code {
            continue;
        }
        let account_info = accounts
            .get(account_code)
            .ok_or_else(|| format!("row {row_number}: unknown account {account_code}"))?;
        let row_amounts = read_amounts(&row, currency, amount, side, row_number)?;
        if &movement_date[..7] < selection.month {
            opening
                .entry(account_code.to_owned())
                .or_default()
                .add(row_amounts)?;
            continue;
        }
        let voucher_key = (
            movement_date.to_owned(),
            row.get(subjournal).unwrap_or_default().trim().to_owned(),
            row.get(voucher).unwrap_or_default().trim().to_owned(),
        );
        movements.push((
            account_code.to_owned(),
            Movement {
                source_row: row_number,
                date: movement_date.to_owned(),
                document_type: value_at(&row, document_type).to_owned(),
                document_number: value_at(&row, document_number).to_owned(),
                document_date: value_at(&row, document_date).to_owned(),
                subjournal: voucher_key.1.clone(),
                voucher: voucher_key.2.clone(),
                currency_code: currency_code.to_owned(),
                principal_glosa: principal_glosas
                    .get(&voucher_key)
                    .cloned()
                    .unwrap_or_default(),
                movement_glosa: value_at(&row, memo).to_owned(),
                reference_subjournal: value_at(&row, reference_subjournal).to_owned(),
                reference_voucher: value_at(&row, reference_voucher).to_owned(),
                exchange_rate: value_at(&row, exchange_rate).to_owned(),
                amounts: row_amounts,
            },
        ));
        if account_info.name.trim().is_empty() {
            return Err(format!("row {row_number}: account has no name").into());
        }
    }
    Ok((opening, movements))
}

fn read_amounts(
    row: &csv::StringRecord,
    currency_column: usize,
    amount_column: usize,
    side_column: usize,
    row_number: usize,
) -> Result<Amounts, Box<dyn Error>> {
    let (mn, us) = match row.get(currency_column).unwrap_or_default() {
        "MN" => (
            cents(row.get(amount_column).unwrap_or_default())
                .map_err(|error| format!("row {row_number}: {error}"))?,
            0,
        ),
        "US" => (
            0,
            cents(row.get(amount_column).unwrap_or_default())
                .map_err(|error| format!("row {row_number}: {error}"))?,
        ),
        _ => return Err(format!("row {row_number}: currency must be MN or US").into()),
    };
    let (mn_debit, mn_credit, us_debit, us_credit) = match row.get(side_column).unwrap_or_default()
    {
        "D" | "+" => (mn, 0, us, 0),
        "H" | "-" => (0, mn, 0, us),
        _ => return Err(format!("row {row_number}: invalid debit/credit side").into()),
    };
    Ok(Amounts {
        mn_debit,
        mn_credit,
        us_debit,
        us_credit,
    })
}

fn display_glosa(mode: GlosaMode, movement: &Movement) -> String {
    match mode {
        GlosaMode::Principal => movement.principal_glosa.clone(),
        GlosaMode::Movement => movement.movement_glosa.clone(),
        GlosaMode::Both if movement.principal_glosa.is_empty() => movement.movement_glosa.clone(),
        GlosaMode::Both if movement.movement_glosa.is_empty() => movement.principal_glosa.clone(),
        GlosaMode::Both => format!("{} — {}", movement.principal_glosa, movement.movement_glosa),
    }
}

fn criteria(selection: Selection<'_>, report_date: &str) -> Vec<String> {
    row("criteria", selection, report_date)
}

fn row(record_type: &str, selection: Selection<'_>, report_date: &str) -> Vec<String> {
    let mut row = vec![String::new(); HEADERS.len()];
    row[0] = record_type.to_owned();
    row[1] = selection.month.to_owned();
    row[2] = selection.account_start.to_owned();
    row[3] = selection.account_end.to_owned();
    row[4] = selection.currency.to_owned();
    row[5] = selection.glosa_mode.to_owned();
    row[6] = selection.spacing.to_owned();
    row[7] = selection.print_date.to_owned();
    row[8] = report_date.to_owned();
    row[32] = "partial".to_owned();
    row
}

fn fill_account(row: &mut [String], account: &str, name: &str) {
    row[9] = account.to_owned();
    row[10] = name.to_owned();
}

fn amount_field(value: i128, currency: &str, amount_currency: &str) -> String {
    if value != 0 && (currency == "XX" || currency == amount_currency) {
        money(value)
    } else {
        String::new()
    }
}

fn value_at(row: &csv::StringRecord, column: Option<usize>) -> &str {
    column
        .and_then(|column| row.get(column))
        .unwrap_or_default()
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
