use crate::{
    contabilidad::{centros_costo, consolidacion, periodos},
    vouchers::{self, cents, column, money},
};
use std::{collections::HashMap, error::Error, fs, io::Write, path::Path};

const HEADERS: [&str; 25] = [
    "record_type",
    "cost_center",
    "cost_center_name",
    "account",
    "account_name",
    "subjournal",
    "voucher",
    "date",
    "annex",
    "document_type",
    "document_number",
    "document_date",
    "principal_glosa",
    "movement_glosa",
    "us_debit",
    "us_credit",
    "mn_debit",
    "mn_credit",
    "filter_month",
    "filter_center_start",
    "filter_center_end",
    "filter_account_start",
    "filter_account_end",
    "filter_glosa",
    "filter_opposite_sign",
];

pub struct Selection<'a> {
    pub month: &'a str,
    pub center_start: &'a str,
    pub center_end: &'a str,
    pub account_start: &'a str,
    pub account_end: &'a str,
    pub glosa: &'a str,
    pub opposite_sign: &'a str,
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
    fn add(&mut self, other: Amounts) -> Result<(), Box<dyn Error>> {
        for (total, value) in [
            (&mut self.us_debit, other.us_debit),
            (&mut self.us_credit, other.us_credit),
            (&mut self.mn_debit, other.mn_debit),
            (&mut self.mn_credit, other.mn_credit),
        ] {
            *total = total
                .checked_add(value)
                .ok_or("cost movement total overflow")?;
        }
        Ok(())
    }
}

struct Movement {
    cost_center: String,
    account: String,
    subjournal: String,
    voucher: String,
    date: String,
    annex: String,
    document_type: String,
    document_number: String,
    document_date: String,
    principal_glosa: String,
    movement_glosa: String,
    currency: Currency,
    amounts: Amounts,
    source_row: usize,
}

#[derive(Clone, Copy)]
enum Currency {
    Us,
    Mn,
}

pub fn emitir(
    periods: &Path,
    states: &Path,
    journal: &Path,
    accounts: &Path,
    rates: &Path,
    cost_centers: &Path,
    selection: Selection<'_>,
    annexes: Option<&Path>,
    document_types: Option<&Path>,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let glosa = Glosa::parse(selection.glosa)?;
    let opposite_sign = match selection.opposite_sign {
        "S" => true,
        "N" => false,
        _ => return Err("opposite sign must be S or N".into()),
    };
    let centers = centros_costo::load_centers(&fs::read(cost_centers)?)?;
    if selection.center_start > selection.center_end {
        return Err("cost center start must not be greater than end".into());
    }
    if !centers.contains_key(selection.center_start) || !centers.contains_key(selection.center_end)
    {
        return Err("cost center range endpoints must exist in the cost-center CSV".into());
    }
    let account_names = load_account_names(&fs::read(accounts)?)?;
    if selection.account_start > selection.account_end {
        return Err("account start must not be greater than end".into());
    }
    if !account_names.contains_key(selection.account_start)
        || !account_names.contains_key(selection.account_end)
    {
        return Err("account range endpoints must exist in the chart of accounts".into());
    }

    periodos::validar_consolidado(periods, selection.month)?;
    consolidacion::verificar_con_referencias(
        states,
        journal,
        accounts,
        rates,
        selection.month,
        Some(cost_centers),
        annexes,
        document_types,
        std::io::sink(),
    )?;

    let descriptions = if glosa.principal() {
        load_descriptions(&fs::read(states)?, selection.month)?
    } else {
        HashMap::new()
    };
    let mut movements = select_movements(
        &fs::read(journal)?,
        &selection,
        glosa,
        opposite_sign,
        &descriptions,
    )?;
    movements.sort_by(|left, right| {
        (&left.cost_center, &left.account, left.source_row).cmp(&(
            &right.cost_center,
            &right.account,
            right.source_row,
        ))
    });

    let mut writer = csv::Writer::from_writer(Vec::new());
    writer.write_record(HEADERS)?;
    let mut criteria = vec![String::new(); HEADERS.len()];
    criteria[0] = "criteria".to_owned();
    criteria[18] = selection.month.to_owned();
    criteria[19] = selection.center_start.to_owned();
    criteria[20] = selection.center_end.to_owned();
    criteria[21] = selection.account_start.to_owned();
    criteria[22] = selection.account_end.to_owned();
    criteria[23] = selection.glosa.to_owned();
    criteria[24] = selection.opposite_sign.to_owned();
    writer.write_record(criteria)?;

    let mut general = Amounts::default();
    let mut center_total = Amounts::default();
    let mut account_total = Amounts::default();
    for (index, movement) in movements.iter().enumerate() {
        let center_name = centers
            .get(&movement.cost_center)
            .ok_or_else(|| format!("unknown cost center {}", movement.cost_center))?;
        let account_name = account_names
            .get(&movement.account)
            .ok_or_else(|| format!("unknown account {}", movement.account))?;
        write_movement(&mut writer, movement, center_name, account_name)?;
        account_total.add(movement.amounts)?;
        let next = movements.get(index + 1);
        let center_ends = next.is_none_or(|next| next.cost_center != movement.cost_center);
        let account_ends = center_ends || next.is_some_and(|next| next.account != movement.account);
        if account_ends {
            write_total(
                &mut writer,
                "account_total",
                [
                    &movement.cost_center,
                    center_name,
                    &movement.account,
                    account_name,
                ],
                account_total,
            )?;
            center_total.add(account_total)?;
            account_total = Amounts::default();
        }
        if center_ends {
            write_total(
                &mut writer,
                "center_total",
                [&movement.cost_center, center_name, "", ""],
                center_total,
            )?;
            general.add(center_total)?;
            center_total = Amounts::default();
        }
    }
    write_total(&mut writer, "general_total", ["", "", "", ""], general)?;
    writer.flush()?;
    out.write_all(&writer.into_inner()?)?;
    Ok(())
}

fn load_account_names(data: &[u8]) -> Result<HashMap<String, String>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let code = column(&headers, "code")?;
    let name = column(&headers, "name")?;
    let mut names = HashMap::new();
    for row in reader.records() {
        let row = row?;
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
    month: &str,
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
        if row[date].get(..7) != Some(month) {
            continue;
        }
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
    journal: &[u8],
    selection: &Selection<'_>,
    glosa: Glosa,
    opposite_sign: bool,
    descriptions: &HashMap<(String, String, String), String>,
) -> Result<Vec<Movement>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(journal);
    let headers = reader.headers()?.clone();
    let date = column(&headers, "date")?;
    let subjournal = column(&headers, "subjournal")?;
    let voucher = column(&headers, "voucher")?;
    let currency = column(&headers, "currency")?;
    let account = column(&headers, "account")?;
    let side = column(&headers, "side")?;
    let amount = column(&headers, "amount")?;
    let cost_center = column(&headers, "cost_center")?;
    let annex = optional_column(&headers, "annex")?;
    let document_type = optional_column(&headers, "document_type")?;
    let document_number = optional_column(&headers, "document_number")?;
    let document_date = optional_column(&headers, "document_date")?;
    let memo = optional_column(&headers, "memo")?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");

    let mut movements = Vec::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let row_number = index + 2;
        if vouchers::journal_row_is_deleted(&row, deleted_column, row_number)? {
            continue;
        }
        if row[date].get(..7) != Some(selection.month) {
            continue;
        }
        let center = &row[cost_center];
        if center.is_empty() || center < selection.center_start || center > selection.center_end {
            continue;
        }
        let account_code = &row[account];
        if account_code < selection.account_start || account_code > selection.account_end {
            continue;
        }
        let mut value =
            cents(&row[amount]).map_err(|error| format!("row {row_number}: {error}"))?;
        if opposite_sign {
            value = value.checked_neg().ok_or("cost movement amount overflow")?;
        }
        let row_currency = match &row[currency] {
            "US" => Currency::Us,
            "MN" => Currency::Mn,
            other => return Err(format!("row {row_number}: unsupported currency {other}").into()),
        };
        let debit = match &row[side] {
            "D" | "+" => true,
            "H" | "-" => false,
            _ => return Err(format!("row {row_number}: invalid debit/credit side").into()),
        };
        let mut amounts = Amounts::default();
        *match (row_currency, debit) {
            (Currency::Us, true) => &mut amounts.us_debit,
            (Currency::Us, false) => &mut amounts.us_credit,
            (Currency::Mn, true) => &mut amounts.mn_debit,
            (Currency::Mn, false) => &mut amounts.mn_credit,
        } = value;
        let key = (
            row[date].to_owned(),
            row[subjournal].to_owned(),
            row[voucher].to_owned(),
        );
        movements.push(Movement {
            cost_center: center.to_owned(),
            account: account_code.to_owned(),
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
            date: key.0,
            subjournal: key.1,
            voucher: key.2,
            annex: value_at(&row, annex).to_owned(),
            document_type: value_at(&row, document_type).to_owned(),
            document_number: value_at(&row, document_number).to_owned(),
            document_date: value_at(&row, document_date).to_owned(),
            currency: row_currency,
            amounts,
            source_row: row_number,
        });
    }
    Ok(movements)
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
    let found = matches.next();
    if matches.next().is_some() {
        return Err(format!("duplicate column {name}").into());
    }
    Ok(found)
}

fn value_at(row: &csv::StringRecord, column: Option<usize>) -> &str {
    column.map_or("", |index| &row[index])
}

fn write_movement(
    writer: &mut csv::Writer<Vec<u8>>,
    movement: &Movement,
    center_name: &str,
    account_name: &str,
) -> Result<(), Box<dyn Error>> {
    let (us_debit, us_credit, mn_debit, mn_credit) = match movement.currency {
        Currency::Us => (
            money(movement.amounts.us_debit),
            money(movement.amounts.us_credit),
            String::new(),
            String::new(),
        ),
        Currency::Mn => (
            String::new(),
            String::new(),
            money(movement.amounts.mn_debit),
            money(movement.amounts.mn_credit),
        ),
    };
    writer.write_record([
        "movement",
        &movement.cost_center,
        center_name,
        &movement.account,
        account_name,
        &movement.subjournal,
        &movement.voucher,
        &movement.date,
        &movement.annex,
        &movement.document_type,
        &movement.document_number,
        &movement.document_date,
        &movement.principal_glosa,
        &movement.movement_glosa,
        &us_debit,
        &us_credit,
        &mn_debit,
        &mn_credit,
        "",
        "",
        "",
        "",
        "",
        "",
        "",
    ])?;
    Ok(())
}

fn write_total(
    writer: &mut csv::Writer<Vec<u8>>,
    record_type: &str,
    [center, center_name, account, account_name]: [&str; 4],
    amounts: Amounts,
) -> Result<(), Box<dyn Error>> {
    let mut record = vec![String::new(); HEADERS.len()];
    record[0] = record_type.to_owned();
    record[1] = center.to_owned();
    record[2] = center_name.to_owned();
    record[3] = account.to_owned();
    record[4] = account_name.to_owned();
    record[14] = money(amounts.us_debit);
    record[15] = money(amounts.us_credit);
    record[16] = money(amounts.mn_debit);
    record[17] = money(amounts.mn_credit);
    writer.write_record(record)?;
    Ok(())
}
