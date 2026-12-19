use crate::{
    contabilidad::importes::{cents, money},
    contabilidad::{anexos, areas, comprobantes, plan_de_cuentas},
    vouchers::{self, column},
};
use std::{
    collections::{BTreeMap, HashMap},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

const HEADERS: [&str; 27] = [
    "record_type",
    "parity",
    "filter_date_start",
    "filter_date_end",
    "filter_currency",
    "filter_area_start",
    "filter_area_end",
    "filter_subtotal",
    "filter_glosa",
    "area",
    "area_name",
    "account",
    "account_name",
    "annex_type",
    "annex",
    "annex_name",
    "date",
    "subjournal",
    "voucher",
    "document_type",
    "document_number",
    "document_date",
    "principal_glosa",
    "movement_glosa",
    "debit",
    "credit",
    "range_balance",
];

pub struct Selection<'a> {
    pub date_start: &'a str,
    pub date_end: &'a str,
    pub currency: &'a str,
    pub area_start: &'a str,
    pub area_end: &'a str,
    pub subtotal: &'a str,
    pub glosa: &'a str,
}

#[derive(Clone, Copy)]
enum Subtotal {
    AreaAccountAnnex,
    AreaAccount,
    AreaAnnex,
}

impl Subtotal {
    fn parse(value: &str) -> Result<Self, Box<dyn Error>> {
        match value {
            "area-cuenta-anexo" => Ok(Self::AreaAccountAnnex),
            "area-cuenta" => Ok(Self::AreaAccount),
            "area-anexo" => Ok(Self::AreaAnnex),
            _ => Err("subtotal must be area-cuenta-anexo, area-cuenta, or area-anexo".into()),
        }
    }

    fn group(self, movement: &Movement) -> GroupKey {
        match self {
            Self::AreaAccountAnnex => GroupKey {
                area: movement.area.clone(),
                account: movement.account.clone(),
                annex_type: movement.annex_type.clone(),
                annex: movement.annex.clone(),
            },
            Self::AreaAccount => GroupKey {
                area: movement.area.clone(),
                account: movement.account.clone(),
                annex_type: String::new(),
                annex: String::new(),
            },
            Self::AreaAnnex => GroupKey {
                area: movement.area.clone(),
                account: String::new(),
                annex_type: movement.annex_type.clone(),
                annex: movement.annex.clone(),
            },
        }
    }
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

#[derive(Clone, Eq, Ord, PartialEq, PartialOrd)]
struct GroupKey {
    area: String,
    account: String,
    annex_type: String,
    annex: String,
}

#[derive(Default)]
struct Totals {
    debit: i128,
    credit: i128,
}

#[derive(Default)]
struct SubtotalRow {
    totals: Totals,
    area_name: String,
    account_name: String,
    annex_name: String,
}

impl Totals {
    fn add(&mut self, debit: i128, credit: i128) -> Result<(), Box<dyn Error>> {
        self.debit = self
            .debit
            .checked_add(debit)
            .ok_or("CTAREA06 debit total overflow")?;
        self.credit = self
            .credit
            .checked_add(credit)
            .ok_or("CTAREA06 credit total overflow")?;
        Ok(())
    }
}

struct Movement {
    source_row: usize,
    area: String,
    area_name: String,
    account: String,
    account_name: String,
    annex_type: String,
    annex: String,
    annex_name: String,
    date: String,
    subjournal: String,
    voucher: String,
    document_type: String,
    document_number: String,
    document_date: String,
    principal_glosa: String,
    movement_glosa: String,
    debit: i128,
    credit: i128,
}

pub fn emitir(
    states: &Path,
    journal: &Path,
    accounts: &Path,
    areas_path: &Path,
    annexes_path: &Path,
    selection: Selection<'_>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate_selection(&selection)?;
    let subtotal = Subtotal::parse(selection.subtotal)?;
    let glosa = Glosa::parse(selection.glosa)?;
    let area_names = areas::load(&fs::read(areas_path)?)?;
    validate_area_range(&area_names, selection.area_start, selection.area_end)?;
    let account_data = fs::read(accounts)?;
    let account_settings = plan_de_cuentas::load_account_settings(&account_data)?;
    let account_names = load_account_names(&account_data)?;
    let descriptions = if glosa.principal() {
        load_descriptions(states)?
    } else {
        HashMap::new()
    };
    let annex_identities = anexos::load_report_identities(&fs::read(annexes_path)?)?;
    let movements = load_movements(
        &fs::read(journal)?,
        &account_settings,
        &account_names,
        &area_names,
        &annex_identities,
        &descriptions,
        &selection,
        glosa,
    )?;

    write_report(out, &selection, subtotal, movements)
}

fn validate_selection(selection: &Selection<'_>) -> Result<(), Box<dyn Error>> {
    if !comprobantes::valid_date(selection.date_start)
        || !comprobantes::valid_date(selection.date_end)
    {
        return Err("date range must use valid YYYY-MM-DD dates".into());
    }
    if selection.date_start > selection.date_end {
        return Err("date start must not be after date end".into());
    }
    if !matches!(selection.currency, "MN" | "US") {
        return Err("currency must be MN or US".into());
    }
    if selection.area_start > selection.area_end {
        return Err("area start must not be after area end".into());
    }
    Ok(())
}

fn validate_area_range(
    areas: &BTreeMap<String, String>,
    start: &str,
    end: &str,
) -> Result<(), Box<dyn Error>> {
    for code in [start, end] {
        if !areas.contains_key(code) {
            return Err(format!("unknown area {code}").into());
        }
    }
    Ok(())
}

fn load_account_names(data: &[u8]) -> Result<HashMap<String, String>, Box<dyn Error>> {
    plan_de_cuentas::load_active_account_names(data)
}

fn load_descriptions(
    path: &Path,
) -> Result<HashMap<(String, String, String), String>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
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

fn load_movements(
    journal: &[u8],
    account_settings: &HashMap<String, plan_de_cuentas::AccountSettings>,
    account_names: &HashMap<String, String>,
    area_names: &BTreeMap<String, String>,
    annex_identities: &BTreeMap<(String, String), anexos::ReportIdentity>,
    descriptions: &HashMap<(String, String, String), String>,
    selection: &Selection<'_>,
    glosa: Glosa,
) -> Result<Vec<Movement>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(journal);
    let headers = reader.headers()?.clone();
    let date = column(&headers, "date")?;
    let subjournal = column(&headers, "subjournal")?;
    let voucher = column(&headers, "voucher")?;
    let account = column(&headers, "account")?;
    let area = column(&headers, "area")?;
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
    let side = column(&headers, "side")?;
    let annex = optional_column(&headers, "annex")?;
    let document_type = optional_column(&headers, "document_type")?;
    let document_number = optional_column(&headers, "document_number")?;
    let document_date = column(&headers, "document_date")?;
    let memo = optional_column(&headers, "memo")?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let mut movements = Vec::new();

    for (index, record) in reader.records().enumerate() {
        let row = record?;
        let source_row = index + 2;
        if vouchers::journal_row_is_deleted(&row, deleted_column, source_row)? {
            continue;
        }
        let row_date = &row[date];
        if !comprobantes::valid_date(row_date) {
            return Err(format!("row {source_row}: invalid voucher date").into());
        }
        let row_document_date = &row[document_date];
        if !comprobantes::valid_date(row_document_date) {
            return Err(format!("row {source_row}: invalid document date").into());
        }
        if row_document_date < selection.date_start || row_document_date > selection.date_end {
            continue;
        }
        let bimonetary = amounts.uses_bimonetary_amounts(&row);
        if bimonetary {
            if !amounts.has_amount_for_currency(&row, selection.currency) {
                continue;
            }
        } else if let Some(currency) = currency {
            if row[currency] != *selection.currency {
                continue;
            }
        } else {
            return Err(
                format!("journal row {source_row}: journal detail has no currency amount").into(),
            );
        }

        let area_code = &row[area];
        if area_code < selection.area_start || area_code > selection.area_end {
            continue;
        }
        let area_name = area_names
            .get(area_code)
            .ok_or_else(|| format!("row {source_row}: unknown area {area_code}"))?;
        let account_code = &row[account];
        let settings = account_settings
            .get(account_code)
            .ok_or_else(|| format!("row {source_row}: unknown account {account_code}"))?;
        if !settings.requires_area {
            continue;
        }
        let account_name = account_names
            .get(account_code)
            .ok_or_else(|| format!("row {source_row}: missing account name {account_code}"))?;
        let annex_code = annex.map_or("", |column| row.get(column).unwrap_or(""));
        let annex_name = annex_identities
            .get(&(settings.annex_type.clone(), annex_code.to_owned()))
            .map(|identity| identity.name.as_str())
            .unwrap_or("");
        let amount = if bimonetary {
            amounts
                .amount_for_currency_if_present(&row, selection.currency, source_row)?
                .ok_or_else(|| format!("row {source_row}: selected currency amount is missing"))?
        } else {
            let amount = amount.ok_or("journal has no amount column")?;
            cents(&row[amount]).map_err(|error| format!("row {source_row}: {error}"))?
        };
        if amount < 0 {
            return Err(format!("row {source_row}: amount must not be negative").into());
        }
        let (debit, credit) = match &row[side] {
            "D" | "+" => (amount, 0),
            "H" | "-" => (0, amount),
            _ => {
                return Err(format!("row {source_row}: invalid debit/credit side").into());
            }
        };
        let voucher_key = (
            row_date.to_owned(),
            row[subjournal].to_owned(),
            row[voucher].to_owned(),
        );
        movements.push(Movement {
            source_row,
            area: area_code.to_owned(),
            area_name: area_name.clone(),
            account: account_code.to_owned(),
            account_name: account_name.clone(),
            annex_type: settings.annex_type.clone(),
            annex: annex_code.to_owned(),
            annex_name: annex_name.to_owned(),
            date: row_date.to_owned(),
            subjournal: row[subjournal].to_owned(),
            voucher: row[voucher].to_owned(),
            document_type: document_type
                .map_or("", |column| row.get(column).unwrap_or(""))
                .to_owned(),
            document_number: document_number
                .map_or("", |column| row.get(column).unwrap_or(""))
                .to_owned(),
            document_date: row_document_date.to_owned(),
            principal_glosa: if glosa.principal() {
                descriptions.get(&voucher_key).cloned().unwrap_or_default()
            } else {
                String::new()
            },
            movement_glosa: if glosa.movement() {
                memo.map_or("", |column| row.get(column).unwrap_or(""))
                    .to_owned()
            } else {
                String::new()
            },
            debit,
            credit,
        });
    }
    Ok(movements)
}

fn optional_column(
    headers: &csv::StringRecord,
    name: &str,
) -> Result<Option<usize>, Box<dyn Error>> {
    let mut positions = headers
        .iter()
        .enumerate()
        .filter(|(_, header)| *header == name)
        .map(|(index, _)| index);
    let found = positions.next();
    if positions.next().is_some() {
        return Err(format!("duplicate column {name}").into());
    }
    Ok(found)
}

fn write_report(
    out: impl Write,
    selection: &Selection<'_>,
    subtotal: Subtotal,
    mut movements: Vec<Movement>,
) -> Result<(), Box<dyn Error>> {
    movements.sort_by(|left, right| {
        (
            subtotal.group(left),
            &left.date,
            &left.subjournal,
            &left.voucher,
            left.source_row,
        )
            .cmp(&(
                subtotal.group(right),
                &right.date,
                &right.subjournal,
                &right.voucher,
                right.source_row,
            ))
    });
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(HEADERS)?;
    writer.write_record(empty_record("criteria", selection))?;

    let mut balances = BTreeMap::<GroupKey, i128>::new();
    let mut subtotals = BTreeMap::<GroupKey, SubtotalRow>::new();
    let mut grand = Totals::default();
    for movement in movements {
        let group = subtotal.group(&movement);
        let balance = balances.entry(group.clone()).or_default();
        *balance = balance
            .checked_add(movement.debit)
            .and_then(|value| value.checked_sub(movement.credit))
            .ok_or("CTAREA06 range balance overflow")?;
        let subtotal_row = subtotals.entry(group).or_default();
        subtotal_row.totals.add(movement.debit, movement.credit)?;
        subtotal_row.area_name = movement.area_name.clone();
        match subtotal {
            Subtotal::AreaAccountAnnex => {
                subtotal_row.account_name = movement.account_name.clone();
                subtotal_row.annex_name = movement.annex_name.clone();
            }
            Subtotal::AreaAccount => subtotal_row.account_name = movement.account_name.clone(),
            Subtotal::AreaAnnex => subtotal_row.annex_name = movement.annex_name.clone(),
        }
        grand.add(movement.debit, movement.credit)?;
        write_movement(&mut writer, selection, &movement, *balance)?;
    }

    for (group, subtotal_row) in subtotals {
        let mut row = empty_record("subtotal", selection);
        row[9] = group.area;
        row[10] = subtotal_row.area_name;
        row[11] = group.account;
        row[12] = subtotal_row.account_name;
        row[13] = group.annex_type;
        row[14] = group.annex;
        row[15] = subtotal_row.annex_name;
        row[24] = money(subtotal_row.totals.debit);
        row[25] = money(subtotal_row.totals.credit);
        writer.write_record(row)?;
    }
    let mut grand_row = empty_record("grand_total", selection);
    grand_row[24] = money(grand.debit);
    grand_row[25] = money(grand.credit);
    writer.write_record(grand_row)?;
    writer.flush()?;
    Ok(())
}

fn empty_record(record_type: &str, selection: &Selection<'_>) -> Vec<String> {
    let mut row = vec![String::new(); HEADERS.len()];
    row[0] = record_type.to_owned();
    row[1] = "partial".to_owned();
    row[2] = selection.date_start.to_owned();
    row[3] = selection.date_end.to_owned();
    row[4] = selection.currency.to_owned();
    row[5] = selection.area_start.to_owned();
    row[6] = selection.area_end.to_owned();
    row[7] = selection.subtotal.to_owned();
    row[8] = selection.glosa.to_owned();
    row
}

fn write_movement(
    writer: &mut csv::Writer<impl Write>,
    selection: &Selection<'_>,
    movement: &Movement,
    balance: i128,
) -> Result<(), Box<dyn Error>> {
    let mut row = empty_record("movement", selection);
    row[9] = movement.area.clone();
    row[10] = movement.area_name.clone();
    row[11] = movement.account.clone();
    row[12] = movement.account_name.clone();
    row[13] = movement.annex_type.clone();
    row[14] = movement.annex.clone();
    row[15] = movement.annex_name.clone();
    row[16] = movement.date.clone();
    row[17] = movement.subjournal.clone();
    row[18] = movement.voucher.clone();
    row[19] = movement.document_type.clone();
    row[20] = movement.document_number.clone();
    row[21] = movement.document_date.clone();
    row[22] = movement.principal_glosa.clone();
    row[23] = movement.movement_glosa.clone();
    row[24] = money(movement.debit);
    row[25] = money(movement.credit);
    row[26] = money(balance);
    writer.write_record(row)?;
    Ok(())
}
