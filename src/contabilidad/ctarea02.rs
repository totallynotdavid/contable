use crate::{
    contabilidad::importes::{cents, money},
    contabilidad::{areas, comprobantes, plan_de_cuentas},
    vouchers::{self, column},
};
use std::{
    collections::{BTreeMap, HashMap},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

const HEADERS: [&str; 18] = [
    "record_type",
    "area",
    "area_name",
    "date",
    "document_date",
    "subjournal",
    "voucher",
    "account",
    "account_name",
    "principal_glosa",
    "movement_glosa",
    "debit",
    "credit",
    "scope",
    "filter_date_start",
    "filter_date_end",
    "filter_currency",
    "filter_glosa",
];

pub struct Selection<'a> {
    pub date_start: &'a str,
    pub date_end: &'a str,
    pub currency: &'a str,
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

struct Movement {
    source_row: usize,
    area: String,
    area_name: String,
    date: String,
    document_date: String,
    subjournal: String,
    voucher: String,
    account: String,
    account_name: String,
    principal_glosa: String,
    movement_glosa: String,
    debit: i128,
    credit: i128,
}

#[derive(Default)]
struct Totals {
    debit: i128,
    credit: i128,
}

impl Totals {
    fn add(&mut self, debit: i128, credit: i128) -> Result<(), Box<dyn Error>> {
        self.debit = self
            .debit
            .checked_add(debit)
            .ok_or("area movement debit total overflow")?;
        self.credit = self
            .credit
            .checked_add(credit)
            .ok_or("area movement credit total overflow")?;
        Ok(())
    }
}

pub fn emitir(
    journal: &Path,
    accounts: &Path,
    area_path: &Path,
    states: Option<&Path>,
    selection: Selection<'_>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    if !comprobantes::valid_date(selection.date_start)
        || !comprobantes::valid_date(selection.date_end)
    {
        return Err("date range must use valid YYYY-MM-DD dates".into());
    }
    if selection.date_start > selection.date_end {
        return Err("date start must not be greater than date end".into());
    }
    if !matches!(selection.currency, "MN" | "US") {
        return Err("currency must be MN or US".into());
    }
    let glosa = Glosa::parse(selection.glosa)?;
    let area_names = areas::load(&fs::read(area_path)?)?;
    let account_names = load_account_names(&fs::read(accounts)?)?;
    let descriptions = if glosa.principal() {
        load_descriptions(states.ok_or("states CSV is required for principal glosa")?)?
    } else {
        HashMap::new()
    };
    let mut movements = select_movements(
        &fs::read(journal)?,
        &area_names,
        &account_names,
        &selection,
        glosa,
        &descriptions,
    )?;
    movements.sort_by(|left, right| {
        (
            &left.area,
            &left.date,
            &left.subjournal,
            &left.voucher,
            &left.account,
            left.source_row,
        )
            .cmp(&(
                &right.area,
                &right.date,
                &right.subjournal,
                &right.voucher,
                &right.account,
                right.source_row,
            ))
    });
    write_report(out, &selection, movements)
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
    for record in reader.records() {
        let row = record?;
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
    area_names: &BTreeMap<String, String>,
    account_names: &HashMap<String, String>,
    selection: &Selection<'_>,
    glosa: Glosa,
    descriptions: &HashMap<(String, String, String), String>,
) -> Result<Vec<Movement>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(journal);
    let headers = reader.headers()?.clone();
    let date = column(&headers, "date")?;
    let document_date = column(&headers, "document_date")?;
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
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let memo = optional_column(&headers, "memo")?;
    let mut movements = Vec::new();

    for (index, record) in reader.records().enumerate() {
        let row = record?;
        let row_number = index + 2;
        if vouchers::journal_row_is_deleted(&row, deleted_column, row_number)? {
            continue;
        }
        let row_date = &row[date];
        if !comprobantes::valid_date(row_date) {
            return Err(format!("row {row_number}: invalid voucher date").into());
        }
        let row_document_date = &row[document_date];
        if !comprobantes::valid_date(row_document_date) {
            return Err(format!("row {row_number}: invalid document date").into());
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
            let row_currency = &row[currency];
            if !matches!(row_currency, "MN" | "US") {
                return Err(
                    format!("row {row_number}: unsupported currency {row_currency}").into(),
                );
            }
            if row_currency != selection.currency {
                continue;
            }
        } else {
            return Err(
                format!("journal row {row_number}: journal detail has no currency amount").into(),
            );
        }
        let area_code = &row[area];
        if area_code.is_empty() {
            continue;
        }
        let area_name = area_names
            .get(area_code)
            .ok_or_else(|| format!("row {row_number}: unknown area {area_code}"))?;
        let account_code = &row[account];
        let account_name = account_names
            .get(account_code)
            .ok_or_else(|| format!("row {row_number}: unknown account {account_code}"))?;
        let value = if bimonetary {
            amounts
                .amount_for_currency_if_present(&row, selection.currency, row_number)?
                .ok_or_else(|| format!("row {row_number}: selected currency amount is missing"))?
        } else {
            let amount = amount.ok_or("journal has no amount column")?;
            cents(&row[amount]).map_err(|error| format!("row {row_number}: {error}"))?
        };
        if value < 0 {
            return Err(format!("row {row_number}: amount must not be negative").into());
        }
        let (debit, credit) = match &row[side] {
            "D" | "+" => (value, 0),
            "H" | "-" => (0, value),
            _ => return Err(format!("row {row_number}: invalid debit/credit side").into()),
        };
        let key = (
            row_date.to_owned(),
            row[subjournal].to_owned(),
            row[voucher].to_owned(),
        );
        movements.push(Movement {
            source_row: row_number,
            area: area_code.to_owned(),
            area_name: area_name.clone(),
            date: row_date.to_owned(),
            document_date: row_document_date.to_owned(),
            subjournal: row[subjournal].to_owned(),
            voucher: row[voucher].to_owned(),
            account: account_code.to_owned(),
            account_name: account_name.clone(),
            principal_glosa: if glosa.principal() {
                descriptions.get(&key).cloned().unwrap_or_default()
            } else {
                String::new()
            },
            movement_glosa: if glosa.movement() {
                memo.map_or("", |index| &row[index]).to_owned()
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
    movements: Vec<Movement>,
) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(HEADERS)?;
    let mut criteria = vec![String::new(); HEADERS.len()];
    criteria[0] = "criteria".to_owned();
    criteria[12] = "partial".to_owned();
    criteria[14] = selection.date_start.to_owned();
    criteria[15] = selection.date_end.to_owned();
    criteria[16] = selection.currency.to_owned();
    criteria[17] = selection.glosa.to_owned();
    writer.write_record(criteria)?;

    let mut area_totals = BTreeMap::<(String, String), Totals>::new();
    let mut grand_total = Totals::default();
    for movement in movements {
        area_totals
            .entry((movement.area.clone(), movement.area_name.clone()))
            .or_default()
            .add(movement.debit, movement.credit)?;
        grand_total.add(movement.debit, movement.credit)?;
        writer.write_record([
            "movement",
            &movement.area,
            &movement.area_name,
            &movement.date,
            &movement.document_date,
            &movement.subjournal,
            &movement.voucher,
            &movement.account,
            &movement.account_name,
            &movement.principal_glosa,
            &movement.movement_glosa,
            &money(movement.debit),
            &money(movement.credit),
            "partial",
            "",
            "",
            "",
            "",
        ])?;
    }
    for ((area, name), totals) in area_totals {
        writer.write_record([
            "area_total",
            &area,
            &name,
            "",
            "",
            "",
            "",
            "",
            "",
            "",
            "",
            &money(totals.debit),
            &money(totals.credit),
            "partial",
            "",
            "",
            "",
            "",
        ])?;
    }
    writer.write_record([
        "grand_total",
        "",
        "",
        "",
        "",
        "",
        "",
        "",
        "",
        "",
        "",
        &money(grand_total.debit),
        &money(grand_total.credit),
        "partial",
        "",
        "",
        "",
        "",
    ])?;
    writer.flush()?;
    Ok(())
}
