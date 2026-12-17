use crate::{
    contabilidad::importes::{cents, money},
    contabilidad::{centros_costo, plan_de_cuentas},
    vouchers::{self, column},
};
use std::{
    cmp::Ordering,
    collections::{BTreeMap, HashMap},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

const HEADERS: [&str; 29] = [
    "record_type",
    "cost_center",
    "cost_center_name",
    "account",
    "account_name",
    "date",
    "subjournal",
    "voucher",
    "document_type",
    "document_number",
    "document_date",
    "principal_glosa",
    "movement_glosa",
    "currency",
    "side",
    "amount",
    "us_debit",
    "us_credit",
    "mn_debit",
    "mn_credit",
    "scope",
    "filter_date_start",
    "filter_date_end",
    "filter_center_start",
    "filter_center_end",
    "filter_account_start",
    "filter_account_end",
    "filter_change_sign",
    "filter_glosa",
];

pub struct Selection<'a> {
    pub date_start: &'a str,
    pub date_end: &'a str,
    pub center_start: &'a str,
    pub center_end: &'a str,
    pub account_start: &'a str,
    pub account_end: &'a str,
    pub change_sign: &'a str,
    pub glosa: &'a str,
}

#[derive(Clone, Copy)]
enum Glosa {
    Principal,
    Movement,
    Both,
}

impl Glosa {
    fn parse(value: &str) -> Result<Self, Box<dyn Error>> {
        match value {
            "principal" => Ok(Self::Principal),
            "movimientos" => Ok(Self::Movement),
            "ambas" => Ok(Self::Both),
            _ => Err("glosa must be principal, movimientos, or ambas".into()),
        }
    }

    fn principal(self) -> bool {
        matches!(self, Self::Principal | Self::Both)
    }

    fn movement(self) -> bool {
        matches!(self, Self::Movement | Self::Both)
    }
}

#[derive(Clone, Copy, Default)]
struct Amounts {
    us_debit: i128,
    us_credit: i128,
    mn_debit: i128,
    mn_credit: i128,
}

impl Amounts {
    fn add(&mut self, other: Self) -> Result<(), Box<dyn Error>> {
        for (total, value) in [
            (&mut self.us_debit, other.us_debit),
            (&mut self.us_credit, other.us_credit),
            (&mut self.mn_debit, other.mn_debit),
            (&mut self.mn_credit, other.mn_credit),
        ] {
            *total = total
                .checked_add(value)
                .ok_or("cost account total overflow")?;
        }
        Ok(())
    }
}

struct Account {
    name: String,
    requires_cost_center: bool,
}

#[derive(Clone)]
struct Movement {
    center: String,
    center_name: String,
    account: String,
    account_name: String,
    date: String,
    subjournal: String,
    voucher: String,
    document_type: String,
    document_number: String,
    document_date: String,
    principal_glosa: String,
    movement_glosa: String,
    currency: String,
    side: String,
    amount: String,
    amounts: Amounts,
}

pub fn emitir(
    journal: &Path,
    accounts: &Path,
    cost_centers: &Path,
    states: Option<&Path>,
    selection: Selection<'_>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate_selection(&selection)?;
    let glosa = Glosa::parse(selection.glosa)?;
    let centers = centros_costo::load_centers(&fs::read(cost_centers)?)?;
    validate_endpoints(
        &centers,
        selection.center_start,
        selection.center_end,
        "cost center",
    )?;
    let accounts = load_accounts(&fs::read(accounts)?)?;
    validate_account_endpoints(&accounts, selection.account_start, selection.account_end)?;
    let descriptions = if glosa.principal() {
        load_descriptions(states.ok_or("states CSV is required for principal glosa")?)?
    } else {
        HashMap::new()
    };
    let movements = select_movements(
        &fs::read(journal)?,
        &accounts,
        &centers,
        &selection,
        glosa,
        selection.change_sign == "S",
        &descriptions,
    )?;
    write_workpaper(&movements, &selection, out)
}

fn validate_selection(selection: &Selection<'_>) -> Result<(), Box<dyn Error>> {
    if !crate::contabilidad::comprobantes::valid_date(selection.date_start)
        || !crate::contabilidad::comprobantes::valid_date(selection.date_end)
    {
        return Err("date range must use valid YYYY-MM-DD dates".into());
    }
    if selection.date_start > selection.date_end {
        return Err("date start must not be greater than date end".into());
    }
    if selection.center_start > selection.center_end
        || selection.account_start > selection.account_end
    {
        return Err("range start must not be greater than range end".into());
    }
    if !matches!(selection.change_sign, "S" | "N") {
        return Err("change sign must be S or N".into());
    }
    Ok(())
}

fn validate_endpoints(
    entries: &BTreeMap<String, String>,
    start: &str,
    end: &str,
    label: &str,
) -> Result<(), Box<dyn Error>> {
    if !entries.contains_key(start) || !entries.contains_key(end) {
        return Err(format!("{label} range endpoints must exist in its CSV").into());
    }
    Ok(())
}

fn load_accounts(data: &[u8]) -> Result<HashMap<String, Account>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let code = column(&headers, "code")?;
    let name = column(&headers, "name")?;
    let cost_center = column(&headers, "requires_cost_center")?;
    let mut accounts = HashMap::new();
    for (index, record) in reader.records().enumerate() {
        let row = record?;
        if let Some(deleted_column) = deleted_column
            && crate::vouchers::deleted(&row[deleted_column])
                .map_err(|error| format!("account row {}: {error}", index + 2))?
        {
            continue;
        }
        let account_code = row[code].to_owned();
        let account = Account {
            name: row[name].to_owned(),
            requires_cost_center: plan_de_cuentas::cost_center_enabled(
                &row[cost_center],
                &account_code,
            )
            .map_err(|error| format!("row {}: {error}", index + 2))?,
        };
        if accounts.insert(account_code.clone(), account).is_some() {
            return Err(format!("duplicate account {account_code}").into());
        }
    }
    Ok(accounts)
}

fn validate_account_endpoints(
    accounts: &HashMap<String, Account>,
    start: &str,
    end: &str,
) -> Result<(), Box<dyn Error>> {
    if !accounts.contains_key(start) || !accounts.contains_key(end) {
        return Err("account range endpoints must exist in the chart of accounts".into());
    }
    Ok(())
}

fn load_descriptions(
    path: &Path,
) -> Result<HashMap<(String, String, String), String>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let mut descriptions = HashMap::new();
    if let Some(description) = optional_column(&headers, "description") {
        let date = column(&headers, "date")?;
        let subjournal = column(&headers, "subjournal")?;
        let voucher = column(&headers, "voucher")?;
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
    }
    Ok(descriptions)
}

fn select_movements(
    journal: &[u8],
    accounts: &HashMap<String, Account>,
    centers: &BTreeMap<String, String>,
    selection: &Selection<'_>,
    glosa: Glosa,
    change_sign: bool,
    descriptions: &HashMap<(String, String, String), String>,
) -> Result<Vec<Movement>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(journal);
    let headers = reader.headers()?.clone();
    let date = column(&headers, "date")?;
    let center = column(&headers, "cost_center")?;
    let account = column(&headers, "account")?;
    let subjournal = column(&headers, "subjournal")?;
    let voucher = column(&headers, "voucher")?;
    let currency = column(&headers, "currency")?;
    let side = column(&headers, "side")?;
    let amount = column(&headers, "amount")?;
    let document_type = optional_column(&headers, "document_type");
    let document_number = optional_column(&headers, "document_number");
    let document_date = optional_column(&headers, "document_date");
    let memo = optional_column(&headers, "memo");
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let mut movements = Vec::new();

    for (index, record) in reader.records().enumerate() {
        let row = record?;
        let row_number = index + 2;
        if vouchers::journal_row_is_deleted(&row, deleted_column, row_number)? {
            continue;
        }
        let row_date = &row[date];
        if row_date < selection.date_start || row_date > selection.date_end {
            continue;
        }
        if !crate::contabilidad::comprobantes::valid_date(row_date) {
            return Err(format!("row {row_number}: invalid voucher date").into());
        }
        let center_code = &row[center];
        if center_code < selection.center_start || center_code > selection.center_end {
            continue;
        }
        let center_name = centers
            .get(center_code)
            .ok_or_else(|| format!("row {row_number}: unknown cost center {center_code}"))?;
        let account_code = &row[account];
        if account_code < selection.account_start || account_code > selection.account_end {
            continue;
        }
        let account = accounts
            .get(account_code)
            .ok_or_else(|| format!("row {row_number}: unknown account {account_code}"))?;
        if !account.requires_cost_center {
            continue;
        }
        let mut value =
            cents(&row[amount]).map_err(|error| format!("row {row_number}: {error}"))?;
        if change_sign {
            value = value.checked_neg().ok_or("cost account amount overflow")?;
        }
        let mut amounts = Amounts::default();
        match (&row[currency], &row[side]) {
            ("US", "D" | "+") => amounts.us_debit = value,
            ("US", "H" | "-") => amounts.us_credit = value,
            ("MN", "D" | "+") => amounts.mn_debit = value,
            ("MN", "H" | "-") => amounts.mn_credit = value,
            (other, _) if other != "MN" && other != "US" => {
                return Err(format!("row {row_number}: unsupported currency {other}").into());
            }
            _ => return Err(format!("row {row_number}: invalid debit/credit side").into()),
        }
        let key = (
            row_date.to_owned(),
            row[subjournal].to_owned(),
            row[voucher].to_owned(),
        );
        movements.push(Movement {
            center: center_code.to_owned(),
            center_name: center_name.to_owned(),
            account: account_code.to_owned(),
            account_name: account.name.clone(),
            date: row_date.to_owned(),
            subjournal: row[subjournal].to_owned(),
            voucher: row[voucher].to_owned(),
            document_type: value_at(&row, document_type).to_owned(),
            document_number: value_at(&row, document_number).to_owned(),
            document_date: value_at(&row, document_date).to_owned(),
            principal_glosa: if glosa.principal() {
                descriptions.get(&key).cloned().unwrap_or_default()
            } else {
                String::new()
            },
            movement_glosa: if glosa.movement() {
                value_at(&row, memo).to_owned()
            } else {
                String::new()
            },
            currency: row[currency].to_owned(),
            side: row[side].to_owned(),
            amount: money(value),
            amounts,
        });
    }
    movements.sort_by(compare_movements);
    Ok(movements)
}

fn compare_movements(left: &Movement, right: &Movement) -> Ordering {
    (
        &left.center,
        &left.account,
        &left.date,
        &left.subjournal,
        &left.voucher,
    )
        .cmp(&(
            &right.center,
            &right.account,
            &right.date,
            &right.subjournal,
            &right.voucher,
        ))
}

fn optional_column(headers: &csv::StringRecord, name: &str) -> Option<usize> {
    headers.iter().position(|header| header == name)
}

fn value_at(row: &csv::StringRecord, column: Option<usize>) -> &str {
    column.map(|index| &row[index]).unwrap_or_default()
}

fn write_workpaper(
    movements: &[Movement],
    selection: &Selection<'_>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut account_totals = BTreeMap::<(String, String), Amounts>::new();
    let mut center_totals = BTreeMap::<String, Amounts>::new();
    let mut grand_total = Amounts::default();
    for movement in movements {
        account_totals
            .entry((movement.center.clone(), movement.account.clone()))
            .or_default()
            .add(movement.amounts)?;
        center_totals
            .entry(movement.center.clone())
            .or_default()
            .add(movement.amounts)?;
        grand_total.add(movement.amounts)?;
    }
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(HEADERS)?;
    writer.write_record(criteria_row(selection))?;
    let mut groups = BTreeMap::<(String, String), Vec<&Movement>>::new();
    for movement in movements {
        groups
            .entry((movement.center.clone(), movement.account.clone()))
            .or_default()
            .push(movement);
    }
    let mut written_centers = HashMap::<String, String>::new();
    let mut written_accounts = HashMap::<(String, String), String>::new();
    for movement in movements {
        written_centers
            .entry(movement.center.clone())
            .or_insert_with(|| movement.center_name.clone());
        written_accounts
            .entry((movement.center.clone(), movement.account.clone()))
            .or_insert_with(|| movement.account_name.clone());
    }
    for (center, center_amounts) in &center_totals {
        for ((group_center, account), rows) in &groups {
            if group_center != center {
                continue;
            }
            for movement in rows {
                write_detail(&mut writer, movement, selection)?;
            }
            write_total(
                &mut writer,
                "account_total",
                center,
                &written_centers[center],
                account,
                &written_accounts[&(center.clone(), account.clone())],
                account_totals[&(center.clone(), account.clone())],
                selection,
            )?;
        }
        write_total(
            &mut writer,
            "center_total",
            center,
            &written_centers[center],
            "",
            "",
            *center_amounts,
            selection,
        )?;
    }
    write_total(
        &mut writer,
        "grand_total",
        "",
        "",
        "",
        "",
        grand_total,
        selection,
    )?;
    writer.flush()?;
    Ok(())
}

fn criteria_row(selection: &Selection<'_>) -> Vec<String> {
    let mut row = vec!["criteria".to_owned()];
    row.extend((0..20).map(|_| String::new()));
    row.extend([
        selection.date_start.to_owned(),
        selection.date_end.to_owned(),
        selection.center_start.to_owned(),
        selection.center_end.to_owned(),
        selection.account_start.to_owned(),
        selection.account_end.to_owned(),
        selection.change_sign.to_owned(),
        selection.glosa.to_owned(),
    ]);
    row
}

fn write_detail<W: Write>(
    writer: &mut csv::Writer<W>,
    movement: &Movement,
    selection: &Selection<'_>,
) -> Result<(), Box<dyn Error>> {
    let mut row = vec![
        "detail".to_owned(),
        movement.center.clone(),
        movement.center_name.clone(),
        movement.account.clone(),
        movement.account_name.clone(),
        movement.date.clone(),
        movement.subjournal.clone(),
        movement.voucher.clone(),
        movement.document_type.clone(),
        movement.document_number.clone(),
        movement.document_date.clone(),
        movement.principal_glosa.clone(),
        movement.movement_glosa.clone(),
        movement.currency.clone(),
        movement.side.clone(),
        movement.amount.clone(),
        money(movement.amounts.us_debit),
        money(movement.amounts.us_credit),
        money(movement.amounts.mn_debit),
        money(movement.amounts.mn_credit),
        "partial".to_owned(),
    ];
    append_selection(&mut row, selection);
    writer.write_record(row)?;
    Ok(())
}

fn write_total<W: Write>(
    writer: &mut csv::Writer<W>,
    record_type: &str,
    center: &str,
    center_name: &str,
    account: &str,
    account_name: &str,
    amounts: Amounts,
    selection: &Selection<'_>,
) -> Result<(), Box<dyn Error>> {
    let mut row = vec![
        record_type.to_owned(),
        center.to_owned(),
        center_name.to_owned(),
    ];
    row.extend([account.to_owned(), account_name.to_owned()]);
    row.extend((0..11).map(|_| String::new()));
    row.extend([
        money(amounts.us_debit),
        money(amounts.us_credit),
        money(amounts.mn_debit),
        money(amounts.mn_credit),
        "partial".to_owned(),
    ]);
    append_selection(&mut row, selection);
    writer.write_record(row)?;
    Ok(())
}

fn append_selection(row: &mut Vec<String>, selection: &Selection<'_>) {
    row.extend([
        selection.date_start.to_owned(),
        selection.date_end.to_owned(),
        selection.center_start.to_owned(),
        selection.center_end.to_owned(),
        selection.account_start.to_owned(),
        selection.account_end.to_owned(),
        selection.change_sign.to_owned(),
        selection.glosa.to_owned(),
    ]);
}
