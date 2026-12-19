use crate::{
    contabilidad::importes::{cents, money},
    contabilidad::{comprobantes, subdiarios},
    vouchers::{column, journal_row_is_deleted},
};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

const HEADERS: [&str; 23] = [
    "record_type",
    "date",
    "subjournal",
    "subjournal_name",
    "voucher",
    "account",
    "account_name",
    "annex",
    "document_type",
    "document_number",
    "document_date",
    "glosa",
    "debit",
    "credit",
    "filter_currency",
    "filter_subjournal_start",
    "filter_subjournal_end",
    "filter_glosa",
    "filter_voucher_totals",
    "filter_extended_name",
    "filter_print_date",
    "filter_report_date",
    "scope",
];

#[derive(Clone, Copy)]
pub struct Selection<'a> {
    pub currency: &'a str,
    pub subjournal_start: &'a str,
    pub subjournal_end: &'a str,
    pub glosa: &'a str,
    pub voucher_totals: &'a str,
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
    date: String,
    subjournal: String,
    voucher: String,
    account: String,
    annex: String,
    document_type: String,
    document_number: String,
    document_date: String,
    glosa: String,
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
            .ok_or("debit total overflow")?;
        self.credit = self
            .credit
            .checked_add(credit)
            .ok_or("credit total overflow")?;
        Ok(())
    }
}

pub fn emitir(
    journal: &Path,
    accounts: &Path,
    subjournals: &Path,
    states: Option<&Path>,
    selection: Selection<'_>,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    if !matches!(selection.currency, "MN" | "US") {
        return Err("currency must be MN or US".into());
    }
    let glosa = Glosa::parse(selection.glosa)?;
    let voucher_totals = flag(selection.voucher_totals, "voucher-totals")?;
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
    validate_subjournal_code(selection.subjournal_start)?;
    validate_subjournal_code(selection.subjournal_end)?;
    if selection.subjournal_start > selection.subjournal_end {
        return Err("subjournal start must not be greater than end".into());
    }

    let subjournal_data = fs::read(subjournals)?;
    let valid_codes = subdiarios::codigos_validos(&subjournal_data)?;
    let subjournal_names = subjournal_names(&subjournal_data)?;
    for code in [selection.subjournal_start, selection.subjournal_end] {
        if !valid_codes.contains(code) {
            return Err(format!("unknown subjournal {code}").into());
        }
    }
    let account_names = load_account_names(&fs::read(accounts)?)?;
    let descriptions = match glosa {
        Glosa::Principal => load_descriptions(&fs::read(
            states.ok_or("states CSV is required for the principal glosa")?,
        )?)?,
        Glosa::Movement => HashMap::new(),
    };
    let mut movements = select_movements(
        &fs::read(journal)?,
        &selection,
        glosa,
        &descriptions,
        &valid_codes,
    )?;
    movements.sort_by(|left, right| {
        (&left.subjournal, &left.voucher, left.source_row).cmp(&(
            &right.subjournal,
            &right.voucher,
            right.source_row,
        ))
    });

    let mut writer = csv::Writer::from_writer(Vec::new());
    writer.write_record(HEADERS)?;
    let mut criteria = vec![String::new(); HEADERS.len()];
    criteria[0] = "criteria".to_owned();
    criteria[14] = selection.currency.to_owned();
    criteria[15] = selection.subjournal_start.to_owned();
    criteria[16] = selection.subjournal_end.to_owned();
    criteria[17] = selection.glosa.to_owned();
    criteria[18] = selection.voucher_totals.to_owned();
    criteria[19] = selection.extended_name.to_owned();
    criteria[20] = selection.print_date.to_owned();
    criteria[21] = report_date.to_owned();
    criteria[22] = "partial".to_owned();
    writer.write_record(criteria)?;

    let mut general = Totals::default();
    let mut subjournal_total = Totals::default();
    let mut voucher_total = Totals::default();
    for (index, movement) in movements.iter().enumerate() {
        let account_name = account_names
            .get(&movement.account)
            .ok_or_else(|| format!("unknown account {}", movement.account))?;
        let subjournal_name = subjournal_names
            .get(&movement.subjournal)
            .map(String::as_str)
            .unwrap_or("");
        write_movement(
            &mut writer,
            movement,
            subjournal_name,
            account_name,
            &selection,
            report_date,
        )?;
        voucher_total.add(movement.debit, movement.credit)?;
        let next = movements.get(index + 1);
        let voucher_ends = next.is_none_or(|next| {
            next.subjournal != movement.subjournal || next.voucher != movement.voucher
        });
        let subjournal_ends = next.is_none_or(|next| next.subjournal != movement.subjournal);
        if voucher_ends {
            if voucher_totals {
                write_total(
                    &mut writer,
                    "voucher_total",
                    &movement.subjournal,
                    subjournal_name,
                    &movement.voucher,
                    &voucher_total,
                    &selection,
                    report_date,
                )?;
            }
            subjournal_total.add(voucher_total.debit, voucher_total.credit)?;
            voucher_total = Totals::default();
        }
        if subjournal_ends {
            write_total(
                &mut writer,
                "subjournal_total",
                &movement.subjournal,
                subjournal_name,
                "",
                &subjournal_total,
                &selection,
                report_date,
            )?;
            general.add(subjournal_total.debit, subjournal_total.credit)?;
            subjournal_total = Totals::default();
        }
    }
    write_total(
        &mut writer,
        "general_total",
        "",
        "",
        "",
        &general,
        &selection,
        report_date,
    )?;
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

fn validate_subjournal_code(code: &str) -> Result<(), Box<dyn Error>> {
    if code.is_empty() || code.len() > 2 || !code.bytes().all(|byte| byte.is_ascii_alphanumeric()) {
        return Err("subjournal code must contain one or two letters or digits".into());
    }
    Ok(())
}

fn subjournal_names(data: &[u8]) -> Result<BTreeMap<String, String>, Box<dyn Error>> {
    let mut names = BTreeMap::new();
    for row in csv::Reader::from_reader(data).records() {
        let row = row?;
        names.insert(row[0].to_owned(), row[1].to_owned());
    }
    Ok(names)
}

fn load_account_names(data: &[u8]) -> Result<HashMap<String, String>, Box<dyn Error>> {
    crate::contabilidad::plan_de_cuentas::load_active_account_names(data)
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

fn value_at(row: &csv::StringRecord, column: Option<usize>) -> &str {
    column.map(|index| &row[index]).unwrap_or("")
}

fn select_movements(
    journal: &[u8],
    selection: &Selection<'_>,
    glosa: Glosa,
    descriptions: &HashMap<(String, String, String), String>,
    valid_subjournals: &HashSet<String>,
) -> Result<Vec<Movement>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(journal);
    let headers = reader.headers()?.clone();
    let date = column(&headers, "date")?;
    let subjournal = column(&headers, "subjournal")?;
    let voucher = column(&headers, "voucher")?;
    let amounts = comprobantes::JournalAmounts::from_headers(&headers)?;
    let (currency, amount) = if amounts.has_bimonetary_columns() {
        (
            optional_column(&headers, "currency")?,
            optional_column(&headers, "amount")?,
        )
    } else {
        (
            Some(column(&headers, "currency")?),
            Some(column(&headers, "amount")?),
        )
    };
    let account = column(&headers, "account")?;
    let side = column(&headers, "side")?;
    let annex = optional_column(&headers, "annex")?;
    let document_type = optional_column(&headers, "document_type")?;
    let document_number = optional_column(&headers, "document_number")?;
    let document_date = optional_column(&headers, "document_date")?;
    let memo = optional_column(&headers, "memo")?;
    let deleted_column = headers.iter().position(|name| name == "_deleted");
    let mut movements = Vec::new();

    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let row_number = index + 2;
        if journal_row_is_deleted(&row, deleted_column, row_number)? {
            continue;
        }
        let book = &row[subjournal];
        if book.is_empty() || book < selection.subjournal_start || book > selection.subjournal_end {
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
        if !valid_subjournals.contains(book) {
            return Err(format!("row {row_number}: unknown subjournal {book}").into());
        }
        if !comprobantes::valid_date(&row[date]) {
            return Err(format!("row {row_number}: invalid voucher date").into());
        }
        if row[voucher].is_empty() {
            return Err(format!("row {row_number}: missing voucher key").into());
        }
        let document_date_value = value_at(&row, document_date);
        if !document_date_value.is_empty() && !comprobantes::valid_date(document_date_value) {
            return Err(format!("row {row_number}: invalid document date").into());
        }
        let is_debit = match &row[side] {
            "D" | "+" => true,
            "H" | "-" => false,
            _ => return Err(format!("row {row_number}: invalid debit/credit side").into()),
        };
        let value = if bimonetary {
            amounts
                .amount_for_currency_if_present(&row, selection.currency, row_number)?
                .ok_or_else(|| format!("row {row_number}: selected currency amount is missing"))?
        } else {
            let amount = amount.ok_or("journal has no amount column")?;
            cents(&row[amount]).map_err(|error| format!("row {row_number}: {error}"))?
        };
        let (debit, credit) = if is_debit { (value, 0) } else { (0, value) };
        let glosa = match glosa {
            Glosa::Principal => descriptions
                .get(&(
                    row[date].to_owned(),
                    row[subjournal].to_owned(),
                    row[voucher].to_owned(),
                ))
                .cloned()
                .unwrap_or_default(),
            Glosa::Movement => value_at(&row, memo).to_owned(),
        };
        movements.push(Movement {
            source_row: row_number,
            date: row[date].to_owned(),
            subjournal: book.to_owned(),
            voucher: row[voucher].to_owned(),
            account: row[account].to_owned(),
            annex: value_at(&row, annex).to_owned(),
            document_type: value_at(&row, document_type).to_owned(),
            document_number: value_at(&row, document_number).to_owned(),
            document_date: document_date_value.to_owned(),
            glosa,
            debit,
            credit,
        });
    }
    Ok(movements)
}

fn write_movement(
    writer: &mut csv::Writer<Vec<u8>>,
    movement: &Movement,
    subjournal_name: &str,
    account_name: &str,
    selection: &Selection<'_>,
    report_date: &str,
) -> Result<(), Box<dyn Error>> {
    writer.write_record([
        "movement",
        &movement.date,
        &movement.subjournal,
        subjournal_name,
        &movement.voucher,
        &movement.account,
        account_name,
        &movement.annex,
        &movement.document_type,
        &movement.document_number,
        &movement.document_date,
        &movement.glosa,
        &money(movement.debit),
        &money(movement.credit),
        selection.currency,
        selection.subjournal_start,
        selection.subjournal_end,
        selection.glosa,
        selection.voucher_totals,
        selection.extended_name,
        selection.print_date,
        report_date,
        "partial",
    ])?;
    Ok(())
}

fn write_total(
    writer: &mut csv::Writer<Vec<u8>>,
    record_type: &str,
    subjournal: &str,
    subjournal_name: &str,
    voucher: &str,
    totals: &Totals,
    selection: &Selection<'_>,
    report_date: &str,
) -> Result<(), Box<dyn Error>> {
    writer.write_record([
        record_type,
        "",
        subjournal,
        subjournal_name,
        voucher,
        "",
        "",
        "",
        "",
        "",
        "",
        "",
        &money(totals.debit),
        &money(totals.credit),
        selection.currency,
        selection.subjournal_start,
        selection.subjournal_end,
        selection.glosa,
        selection.voucher_totals,
        selection.extended_name,
        selection.print_date,
        report_date,
        "partial",
    ])?;
    Ok(())
}
