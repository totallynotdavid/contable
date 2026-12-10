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

const HEADERS: [&str; 39] = [
    "record_type",
    "month",
    "account_start",
    "account_end",
    "currency",
    "glosa_mode",
    "contra_summary",
    "print_date",
    "extended_company",
    "report_date",
    "account",
    "account_name",
    "date",
    "document_type",
    "document_number",
    "document_date",
    "subjournal",
    "voucher",
    "glosa",
    "principal_glosa",
    "movement_glosa",
    "contra_accounts",
    "mn_debit",
    "mn_credit",
    "us_debit",
    "us_credit",
    "mn_opening_balance",
    "mn_running_balance",
    "us_opening_balance",
    "us_running_balance",
    "contra_account",
    "contra_account_name",
    "contra_mn_debit",
    "contra_mn_credit",
    "contra_us_debit",
    "contra_us_credit",
    "contra_mn_balance",
    "contra_us_balance",
    "scope",
];

#[derive(Clone, Copy)]
pub struct Selection<'a> {
    pub month: &'a str,
    pub account_start: &'a str,
    pub account_end: &'a str,
    pub currency: &'a str,
    pub glosa_mode: &'a str,
    pub contra_summary: &'a str,
    pub print_date: &'a str,
    pub extended_company: &'a str,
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

#[derive(Clone)]
struct JournalLine {
    source_row: usize,
    account: String,
    date: String,
    document_type: String,
    document_number: String,
    document_date: String,
    subjournal: String,
    voucher: String,
    principal_glosa: String,
    movement_glosa: String,
    amounts: Amounts,
}

struct Movement {
    line: JournalLine,
    contra_accounts: String,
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
    let (opening, vouchers) = read_journal(
        &fs::read(journal)?,
        selection,
        start,
        end,
        &account_map,
        &principal_glosas,
    )?;

    let mut movements_by_account = BTreeMap::<String, Vec<Movement>>::new();
    let mut contra_totals = BTreeMap::<String, Amounts>::new();
    let mut saw_selected_line = false;
    for lines in vouchers.values() {
        let selected = lines
            .iter()
            .filter(|line| in_range(&line.account, start, end));
        let selected = selected.cloned().collect::<Vec<_>>();
        if selected.is_empty() {
            continue;
        }
        saw_selected_line = true;
        let mut contra_accounts = BTreeSet::new();
        for line in lines {
            if !in_range(&line.account, start, end) {
                contra_accounts.insert(line.account.clone());
            }
        }
        let contra_accounts = contra_accounts.into_iter().collect::<Vec<_>>();
        if selection.contra_summary == "S" {
            for line in lines
                .iter()
                .filter(|line| !in_range(&line.account, start, end))
            {
                contra_totals
                    .entry(line.account.clone())
                    .or_default()
                    .add(line.amounts)?;
            }
        }
        for line in selected {
            if !account_map.contains_key(&line.account) {
                return Err(format!("unknown account {}", line.account).into());
            }
            movements_by_account
                .entry(line.account.clone())
                .or_default()
                .push(Movement {
                    line,
                    contra_accounts: contra_accounts.join(","),
                });
        }
    }
    if !saw_selected_line && opening.is_empty() {
        return Err("account range has no balance through selected month".into());
    }

    for movements in movements_by_account.values_mut() {
        movements.sort_by(|left, right| {
            (
                &left.line.date,
                &left.line.subjournal,
                &left.line.voucher,
                left.line.source_row,
            )
                .cmp(&(
                    &right.line.date,
                    &right.line.subjournal,
                    &right.line.voucher,
                    right.line.source_row,
                ))
        });
    }

    let report_date = if selection.print_date == "S" {
        OffsetDateTime::now_utc().date().to_string()
    } else {
        String::new()
    };
    let mut writer = csv::Writer::from_writer(Vec::new());
    writer.write_record(HEADERS)?;
    writer.write_record(criteria(selection, &report_date))?;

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
        opening_row[26] = amount_field(mn_running, selection.currency, "MN");
        opening_row[27] = amount_field(mn_running, selection.currency, "MN");
        opening_row[28] = amount_field(us_running, selection.currency, "US");
        opening_row[29] = amount_field(us_running, selection.currency, "US");
        writer.write_record(opening_row)?;

        if let Some(movements) = movements_by_account.get(&account_code) {
            for movement in movements {
                total.add(movement.line.amounts)?;
                mn_running = mn_running
                    .checked_add(movement.line.amounts.mn_debit)
                    .and_then(|value| value.checked_sub(movement.line.amounts.mn_credit))
                    .ok_or("MN running balance overflow")?;
                us_running = us_running
                    .checked_add(movement.line.amounts.us_debit)
                    .and_then(|value| value.checked_sub(movement.line.amounts.us_credit))
                    .ok_or("US running balance overflow")?;
                let mut movement_row = row("movement", selection, &report_date);
                fill_account(&mut movement_row, &account_code, &account.name);
                movement_row[12] = movement.line.date.clone();
                movement_row[13] = movement.line.document_type.clone();
                movement_row[14] = movement.line.document_number.clone();
                movement_row[15] = movement.line.document_date.clone();
                movement_row[16] = movement.line.subjournal.clone();
                movement_row[17] = movement.line.voucher.clone();
                movement_row[18] = display_glosa(glosa_mode, &movement.line);
                movement_row[19] = movement.line.principal_glosa.clone();
                movement_row[20] = movement.line.movement_glosa.clone();
                movement_row[21] = movement.contra_accounts.clone();
                movement_row[22] =
                    amount_field(movement.line.amounts.mn_debit, selection.currency, "MN");
                movement_row[23] =
                    amount_field(movement.line.amounts.mn_credit, selection.currency, "MN");
                movement_row[24] =
                    amount_field(movement.line.amounts.us_debit, selection.currency, "US");
                movement_row[25] =
                    amount_field(movement.line.amounts.us_credit, selection.currency, "US");
                movement_row[27] = amount_field(mn_running, selection.currency, "MN");
                movement_row[29] = amount_field(us_running, selection.currency, "US");
                writer.write_record(movement_row)?;
            }
        }

        let mut total_row = row("account_total", selection, &report_date);
        fill_account(&mut total_row, &account_code, &account.name);
        let (mn_opening, us_opening) = initial.balances()?;
        total_row[22] = amount_field(total.mn_debit, selection.currency, "MN");
        total_row[23] = amount_field(total.mn_credit, selection.currency, "MN");
        total_row[24] = amount_field(total.us_debit, selection.currency, "US");
        total_row[25] = amount_field(total.us_credit, selection.currency, "US");
        total_row[26] = amount_field(mn_opening, selection.currency, "MN");
        total_row[27] = amount_field(mn_running, selection.currency, "MN");
        total_row[28] = amount_field(us_opening, selection.currency, "US");
        total_row[29] = amount_field(us_running, selection.currency, "US");
        writer.write_record(total_row)?;
    }

    if selection.contra_summary == "S" {
        for (contra, total) in contra_totals {
            let account_name = account_map
                .get(&contra)
                .ok_or_else(|| format!("unknown contra account {contra}"))?
                .name
                .clone();
            let mut summary = row("contra_summary", selection, &report_date);
            summary[30] = contra.clone();
            summary[31] = account_name;
            let (mn_balance, us_balance) = total.balances()?;
            summary[32] = amount_field(total.mn_debit, selection.currency, "MN");
            summary[33] = amount_field(total.mn_credit, selection.currency, "MN");
            summary[34] = amount_field(total.us_debit, selection.currency, "US");
            summary[35] = amount_field(total.us_credit, selection.currency, "US");
            summary[36] = amount_field(mn_balance, selection.currency, "MN");
            summary[37] = amount_field(us_balance, selection.currency, "US");
            writer.write_record(summary)?;
        }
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
        return Err("currency must be MN, US, or XX".into());
    }
    if !matches!(selection.contra_summary, "S" | "N") {
        return Err("contra-summary must be S or N".into());
    }
    if !matches!(selection.print_date, "S" | "N") {
        return Err("print-date must be S or N".into());
    }
    if !matches!(selection.extended_company, "S" | "N") {
        return Err("extended-company must be S or N".into());
    }
    Ok(())
}

fn account_number(account: &str) -> Result<u32, Box<dyn Error>> {
    Ok(account.parse()?)
}

fn in_range(account: &str, start: u32, end: u32) -> bool {
    account_number(account).is_ok_and(|code| (start..=end).contains(&code))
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
) -> Result<
    (
        BTreeMap<String, Amounts>,
        HashMap<VoucherKey, Vec<JournalLine>>,
    ),
    Box<dyn Error>,
> {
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
    let cutoff = month_end(selection.month)?;
    let mut opening = BTreeMap::<String, Amounts>::new();
    let mut vouchers = HashMap::<VoucherKey, Vec<JournalLine>>::new();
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
        let selected_account = (start..=end).contains(&account_value);
        let currency_code = row.get(currency).unwrap_or_default();
        if !matches!(currency_code, "MN" | "US") {
            return Err(format!("row {row_number}: currency must be MN or US").into());
        }
        if selection.currency != "XX" && selection.currency != currency_code {
            continue;
        }
        let row_amounts = read_amounts(&row, currency, amount, side, row_number)?;
        if &movement_date[..7] < selection.month {
            if selected_account {
                opening
                    .entry(account_code.to_owned())
                    .or_default()
                    .add(row_amounts)?;
            }
            continue;
        }
        if !accounts.contains_key(account_code) {
            return Err(format!("row {row_number}: unknown account {account_code}").into());
        }
        let voucher_key = (
            movement_date.to_owned(),
            row.get(subjournal).unwrap_or_default().trim().to_owned(),
            row.get(voucher).unwrap_or_default().trim().to_owned(),
        );
        let line = JournalLine {
            source_row: row_number,
            account: account_code.to_owned(),
            date: movement_date.to_owned(),
            document_type: value_at(&row, document_type).to_owned(),
            document_number: value_at(&row, document_number).to_owned(),
            document_date: value_at(&row, document_date).to_owned(),
            subjournal: voucher_key.1.clone(),
            voucher: voucher_key.2.clone(),
            principal_glosa: principal_glosas
                .get(&voucher_key)
                .cloned()
                .unwrap_or_default(),
            movement_glosa: value_at(&row, memo).to_owned(),
            amounts: row_amounts,
        };
        vouchers.entry(voucher_key).or_default().push(line);
    }
    Ok((opening, vouchers))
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

fn display_glosa(mode: GlosaMode, line: &JournalLine) -> String {
    match mode {
        GlosaMode::Principal => line.principal_glosa.clone(),
        GlosaMode::Movement => line.movement_glosa.clone(),
        GlosaMode::Both if line.principal_glosa.is_empty() => line.movement_glosa.clone(),
        GlosaMode::Both if line.movement_glosa.is_empty() => line.principal_glosa.clone(),
        GlosaMode::Both => format!("{} — {}", line.principal_glosa, line.movement_glosa),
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
    row[6] = selection.contra_summary.to_owned();
    row[7] = selection.print_date.to_owned();
    row[8] = selection.extended_company.to_owned();
    row[9] = report_date.to_owned();
    row[38] = "partial".to_owned();
    row
}

fn fill_account(row: &mut [String], account: &str, name: &str) {
    row[10] = account.to_owned();
    row[11] = name.to_owned();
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
