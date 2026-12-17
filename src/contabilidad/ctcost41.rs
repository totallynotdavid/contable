use crate::{
    contabilidad::importes::{cents, money},
    contabilidad::{areas, centros_costo},
    vouchers::{self, column},
};
use std::{
    collections::{BTreeMap, HashMap},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

const HEADERS: [&str; 31] = [
    "record_type",
    "area",
    "area_name",
    "cost_center",
    "cost_center_name",
    "date",
    "subjournal",
    "voucher",
    "account",
    "account_name",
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
    "filter_area_start",
    "filter_area_end",
    "filter_change_sign",
    "filter_glosa",
];

pub struct Selection<'a> {
    pub date_start: &'a str,
    pub date_end: &'a str,
    pub center_start: &'a str,
    pub center_end: &'a str,
    pub area_start: &'a str,
    pub area_end: &'a str,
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
            *total = total.checked_add(value).ok_or("cost area total overflow")?;
        }
        Ok(())
    }
}

struct Account {
    name: String,
    requires_cost_center: bool,
    requires_area: bool,
}

#[derive(Clone)]
struct Movement {
    area: String,
    area_name: String,
    center: String,
    center_name: String,
    date: String,
    subjournal: String,
    voucher: String,
    account: String,
    account_name: String,
    document_type: String,
    document_number: String,
    document_date: String,
    principal_glosa: String,
    movement_glosa: String,
    currency: String,
    side: String,
    amount: String,
    amounts: Amounts,
    source_row: usize,
}

pub fn emitir(
    journal: &Path,
    accounts: &Path,
    cost_centers: &Path,
    area_path: &Path,
    states: Option<&Path>,
    selection: Selection<'_>,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    if !crate::contabilidad::comprobantes::valid_date(selection.date_start)
        || !crate::contabilidad::comprobantes::valid_date(selection.date_end)
    {
        return Err("date range must use valid YYYY-MM-DD dates".into());
    }
    if selection.date_start > selection.date_end {
        return Err("date start must not be greater than date end".into());
    }
    if selection.center_start > selection.center_end || selection.area_start > selection.area_end {
        return Err("range start must not be greater than range end".into());
    }
    let change_sign = match selection.change_sign {
        "S" => true,
        "N" => false,
        _ => return Err("change sign must be S or N".into()),
    };
    let glosa = Glosa::parse(selection.glosa)?;
    let centers = centros_costo::load_centers(&fs::read(cost_centers)?)?;
    let areas = areas::load(&fs::read(area_path)?)?;
    validate_endpoints(
        &centers,
        selection.center_start,
        selection.center_end,
        "cost center",
    )?;
    validate_endpoints(&areas, selection.area_start, selection.area_end, "area")?;
    let account_map = load_accounts(&fs::read(accounts)?)?;
    let descriptions = if glosa.principal() {
        load_descriptions(states.ok_or("states CSV is required for principal glosa")?)?
    } else {
        HashMap::new()
    };
    let mut movements = select_movements(
        &fs::read(journal)?,
        &account_map,
        &centers,
        &areas,
        &selection,
        glosa,
        change_sign,
        &descriptions,
    )?;
    movements.sort_by(|left, right| {
        (
            &left.area,
            &left.center,
            &left.date,
            &left.subjournal,
            &left.voucher,
            &left.account,
            left.source_row,
        )
            .cmp(&(
                &right.area,
                &right.center,
                &right.date,
                &right.subjournal,
                &right.voucher,
                &right.account,
                right.source_row,
            ))
    });
    write_report(&mut out, &selection, movements)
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
    let area = headers.iter().position(|header| header == "requires_area");
    let mut accounts = HashMap::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        if let Some(deleted_column) = deleted_column
            && crate::vouchers::deleted(&row[deleted_column])
                .map_err(|error| format!("account row {}: {error}", index + 2))?
        {
            continue;
        }
        let account_code = row[code].to_owned();
        if accounts
            .insert(
                account_code.clone(),
                Account {
                    name: row[name].to_owned(),
                    requires_cost_center: super::plan_de_cuentas::cost_center_enabled(
                        &row[cost_center],
                        &account_code,
                    )?,
                    requires_area: match area.map(|index| row[index].trim()).unwrap_or_default() {
                        "" | "N" => false,
                        "S" => true,
                        _ => {
                            return Err(
                                format!("invalid area setting for account {account_code}").into()
                            );
                        }
                    },
                },
            )
            .is_some()
        {
            return Err(format!("duplicate account {account_code}").into());
        }
    }
    Ok(accounts)
}

fn load_descriptions(
    path: &Path,
) -> Result<HashMap<(String, String, String), String>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let description = headers.iter().position(|header| header == "description");
    let mut descriptions = HashMap::new();
    if let Some(description) = description {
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
    areas: &BTreeMap<String, String>,
    selection: &Selection<'_>,
    glosa: Glosa,
    change_sign: bool,
    descriptions: &HashMap<(String, String, String), String>,
) -> Result<Vec<Movement>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(journal);
    let headers = reader.headers()?.clone();
    let date = column(&headers, "date")?;
    let area = column(&headers, "area")?;
    let center = column(&headers, "cost_center")?;
    let account = column(&headers, "account")?;
    let subjournal = column(&headers, "subjournal")?;
    let voucher = column(&headers, "voucher")?;
    let currency = column(&headers, "currency")?;
    let side = column(&headers, "side")?;
    let amount = column(&headers, "amount")?;
    let document_type = optional_column(&headers, "document_type")?;
    let document_number = optional_column(&headers, "document_number")?;
    let document_date = optional_column(&headers, "document_date")?;
    let memo = optional_column(&headers, "memo")?;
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
        let area_code = &row[area];
        if area_code < selection.area_start || area_code > selection.area_end {
            continue;
        }
        let Some(area_name) = areas.get(area_code) else {
            return Err(format!("row {row_number}: unknown area {area_code}").into());
        };
        let center_code = &row[center];
        if center_code < selection.center_start || center_code > selection.center_end {
            continue;
        }
        let Some(center_name) = centers.get(center_code) else {
            return Err(format!("row {row_number}: unknown cost center {center_code}").into());
        };
        let account_code = &row[account];
        let account = accounts
            .get(account_code)
            .ok_or_else(|| format!("row {row_number}: unknown account {account_code}"))?;
        if !account.requires_cost_center || !account.requires_area {
            continue;
        }
        let mut value =
            cents(&row[amount]).map_err(|error| format!("row {row_number}: {error}"))?;
        if change_sign {
            value = value.checked_neg().ok_or("cost area amount overflow")?;
        }
        let mut amounts = Amounts::default();
        let row_currency = &row[currency];
        let row_side = &row[side];
        match (row_currency, row_side) {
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
            area: area_code.to_owned(),
            area_name: area_name.clone(),
            center: center_code.to_owned(),
            center_name: center_name.clone(),
            date: row_date.to_owned(),
            subjournal: row[subjournal].to_owned(),
            voucher: row[voucher].to_owned(),
            account: account_code.to_owned(),
            account_name: account.name.clone(),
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
            currency: row_currency.to_owned(),
            side: row_side.to_owned(),
            amount: money(value),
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

fn value_at(row: &csv::StringRecord, column: Option<usize>) -> &str {
    column.map_or("", |index| &row[index])
}

fn write_report(
    out: &mut impl Write,
    selection: &Selection<'_>,
    movements: Vec<Movement>,
) -> Result<(), Box<dyn Error>> {
    let mut center_totals = BTreeMap::<(String, String), Amounts>::new();
    let mut area_totals = BTreeMap::<String, Amounts>::new();
    let mut grand_total = Amounts::default();
    for movement in &movements {
        center_totals
            .entry((movement.area.clone(), movement.center.clone()))
            .or_default()
            .add(movement.amounts)?;
        area_totals
            .entry(movement.area.clone())
            .or_default()
            .add(movement.amounts)?;
        grand_total.add(movement.amounts)?;
    }

    let mut writer = csv::Writer::from_writer(Vec::new());
    writer.write_record(HEADERS)?;
    let mut criteria = vec![String::new(); HEADERS.len()];
    criteria[0] = "criteria".to_owned();
    criteria[22] = "partial".to_owned();
    criteria[23] = selection.date_start.to_owned();
    criteria[24] = selection.date_end.to_owned();
    criteria[25] = selection.center_start.to_owned();
    criteria[26] = selection.center_end.to_owned();
    criteria[27] = selection.area_start.to_owned();
    criteria[28] = selection.area_end.to_owned();
    criteria[29] = selection.change_sign.to_owned();
    criteria[30] = selection.glosa.to_owned();
    writer.write_record(criteria)?;

    for (index, movement) in movements.iter().enumerate() {
        write_movement(&mut writer, movement)?;
        let next = movements.get(index + 1);
        let center_ends =
            next.is_none_or(|next| next.area != movement.area || next.center != movement.center);
        let area_ends = next.is_none_or(|next| next.area != movement.area);
        if center_ends {
            write_total(
                &mut writer,
                "center_total",
                &movement.area,
                &movement.area_name,
                &movement.center,
                &movement.center_name,
                center_totals[&(movement.area.clone(), movement.center.clone())],
            )?;
        }
        if area_ends {
            write_total(
                &mut writer,
                "area_total",
                &movement.area,
                &movement.area_name,
                "",
                "",
                area_totals[&movement.area],
            )?;
        }
    }
    write_total(&mut writer, "grand_total", "", "", "", "", grand_total)?;
    writer.flush()?;
    out.write_all(&writer.into_inner()?)?;
    Ok(())
}

fn write_movement(
    writer: &mut csv::Writer<impl Write>,
    movement: &Movement,
) -> Result<(), Box<dyn Error>> {
    writer.write_record([
        "detail",
        &movement.area,
        &movement.area_name,
        &movement.center,
        &movement.center_name,
        &movement.date,
        &movement.subjournal,
        &movement.voucher,
        &movement.account,
        &movement.account_name,
        &movement.document_type,
        &movement.document_number,
        &movement.document_date,
        &movement.principal_glosa,
        &movement.movement_glosa,
        &movement.currency,
        &movement.side,
        &movement.amount,
        &money(movement.amounts.us_debit),
        &money(movement.amounts.us_credit),
        &money(movement.amounts.mn_debit),
        &money(movement.amounts.mn_credit),
        "partial",
        "",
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
    writer: &mut csv::Writer<impl Write>,
    kind: &str,
    area: &str,
    area_name: &str,
    center: &str,
    center_name: &str,
    amounts: Amounts,
) -> Result<(), Box<dyn Error>> {
    writer.write_record([
        kind,
        area,
        area_name,
        center,
        center_name,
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
        "",
        "",
        "",
        &money(amounts.us_debit),
        &money(amounts.us_credit),
        &money(amounts.mn_debit),
        &money(amounts.mn_credit),
        "partial",
        "",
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
