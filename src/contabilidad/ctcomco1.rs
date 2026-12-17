use crate::contabilidad::importes::{cents, money};
use crate::vouchers::{column, journal_row_is_deleted};
use std::{
    cmp::Ordering,
    collections::{BTreeMap, btree_map::Entry},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

const REGISTER_COLUMNS: [&str; 8] = [
    "cash_purchase_register_column",
    "cash_purchase_taxable_base",
    "cash_purchase_unaffected_base",
    "cash_purchase_subtotal",
    "cash_purchase_perception",
    "cash_purchase_total_paid",
    "cash_purchase_cost_center",
    "cash_purchase_area",
];

const REPORT_COLUMNS: usize = 25;

#[derive(Clone, Copy)]
enum Orden {
    Proveedor,
    Documento,
    Fecha,
    Subdiario,
}

impl Orden {
    fn parse(value: &str) -> Result<Self, Box<dyn Error>> {
        match value {
            "proveedor" => Ok(Self::Proveedor),
            "documento" => Ok(Self::Documento),
            "fecha" => Ok(Self::Fecha),
            "subdiario" => Ok(Self::Subdiario),
            _ => Err("order must be proveedor, documento, fecha, or subdiario".into()),
        }
    }
}

struct Compra {
    date: String,
    subjournal: String,
    voucher: String,
    sequence: String,
    provider: String,
    provider_name: String,
    ruc: String,
    document_type: String,
    document_number: String,
    document_date: String,
    due_date: String,
    currency: String,
    register_column: String,
    taxable_base: i128,
    unaffected_base: i128,
    subtotal: i128,
    igv: i128,
    perception: i128,
    total_paid: i128,
    cost_center: String,
    area: String,
}

impl Compra {
    fn same_purchase_values(&self, other: &Self) -> bool {
        self.provider_name == other.provider_name
            && self.ruc == other.ruc
            && self.document_date == other.document_date
            && self.due_date == other.due_date
            && self.currency == other.currency
            && self.register_column == other.register_column
            && self.taxable_base == other.taxable_base
            && self.unaffected_base == other.unaffected_base
            && self.subtotal == other.subtotal
            && self.igv == other.igv
            && self.perception == other.perception
            && self.total_paid == other.total_paid
            && self.cost_center == other.cost_center
            && self.area == other.area
    }
}

#[derive(Default)]
struct Totales {
    taxable_base: i128,
    unaffected_base: i128,
    subtotal: i128,
    igv: i128,
    perception: i128,
    total_paid: i128,
}

impl Totales {
    fn add(&mut self, purchase: &Compra) -> Result<(), Box<dyn Error>> {
        self.taxable_base = self
            .taxable_base
            .checked_add(purchase.taxable_base)
            .ok_or("taxable base total overflow")?;
        self.unaffected_base = self
            .unaffected_base
            .checked_add(purchase.unaffected_base)
            .ok_or("unaffected base total overflow")?;
        self.subtotal = self
            .subtotal
            .checked_add(purchase.subtotal)
            .ok_or("purchase subtotal overflow")?;
        self.igv = self
            .igv
            .checked_add(purchase.igv)
            .ok_or("purchase IGV total overflow")?;
        self.perception = self
            .perception
            .checked_add(purchase.perception)
            .ok_or("purchase perception total overflow")?;
        self.total_paid = self
            .total_paid
            .checked_add(purchase.total_paid)
            .ok_or("purchase total paid overflow")?;
        Ok(())
    }
}

pub fn emitir(
    journal: &Path,
    month: &str,
    order: &str,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validar_mes(month)?;
    let order = Orden::parse(order)?;
    let journal_data = fs::read(journal)?;
    let mut reader = csv::Reader::from_reader(journal_data.as_slice());
    let headers = reader.headers()?.clone();

    let missing = REGISTER_COLUMNS
        .iter()
        .chain(
            [
                "purchase_provider_name",
                "purchase_ruc",
                "purchase_due_date",
            ]
            .iter(),
        )
        .filter(|name| optional_column(&headers, name).is_none())
        .copied()
        .collect::<Vec<_>>();
    if !missing.is_empty() {
        return Err(format!(
            "journal is missing CTMOVI45 purchase columns {}; run ctmovi45 preparar-journal first",
            missing.join(", ")
        )
        .into());
    }

    let date = column(&headers, "date")?;
    let subjournal = column(&headers, "subjournal")?;
    let voucher = column(&headers, "voucher")?;
    let currency = column(&headers, "currency")?;
    let provider = column(&headers, "annex")?;
    let document_type = column(&headers, "document_type")?;
    let document_number = column(&headers, "document_number")?;
    let document_date = column(&headers, "document_date")?;
    let due_date = column(&headers, "purchase_due_date")?;
    let provider_name = column(&headers, "purchase_provider_name")?;
    let ruc = column(&headers, "purchase_ruc")?;
    let sequence = optional_column(&headers, "sequence");
    let register_column = column(&headers, "cash_purchase_register_column")?;
    let taxable_base = column(&headers, "cash_purchase_taxable_base")?;
    let unaffected_base = column(&headers, "cash_purchase_unaffected_base")?;
    let subtotal = column(&headers, "cash_purchase_subtotal")?;
    let perception = column(&headers, "cash_purchase_perception")?;
    let total_paid = column(&headers, "cash_purchase_total_paid")?;
    let cost_center = column(&headers, "cash_purchase_cost_center")?;
    let area = column(&headers, "cash_purchase_area")?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let mut purchases = BTreeMap::new();
    let mut line_numbers: BTreeMap<(String, String), usize> = BTreeMap::new();

    for (index, record) in reader.records().enumerate() {
        let record = record?;
        let row_number = index + 2;
        if record.len() != headers.len() {
            return Err(
                format!("row {row_number}: journal row has the wrong number of columns").into(),
            );
        }
        if journal_row_is_deleted(&record, deleted_column, row_number)? {
            continue;
        }
        if !valid_date(&record[date]) {
            return Err(format!("row {row_number}: invalid voucher date").into());
        }
        let voucher_key = (record[subjournal].to_owned(), record[voucher].to_owned());
        let line_number = line_numbers.entry(voucher_key.clone()).or_default();
        *line_number += 1;
        if &record[date][..7] != month || record[register_column].is_empty() {
            continue;
        }

        let provider_code = record[provider].to_owned();
        if provider_code.is_empty()
            || record[subjournal].is_empty()
            || record[voucher].is_empty()
            || record[document_type].is_empty()
            || record[document_number].trim().is_empty()
            || !valid_date(&record[document_date])
            || (!record[due_date].is_empty() && !valid_date(&record[due_date]))
        {
            return Err(
                format!("row {row_number}: incomplete cash-purchase document identity").into(),
            );
        }
        if !matches!(&record[currency], "MN" | "US") {
            return Err(
                format!("row {row_number}: cash-purchase currency must be MN or US").into(),
            );
        }

        let taxable_base = amount(&record, taxable_base, "taxable base", row_number)?;
        let unaffected_base = amount(&record, unaffected_base, "unaffected base", row_number)?;
        let subtotal = amount(&record, subtotal, "subtotal", row_number)?;
        let perception = amount(&record, perception, "perception", row_number)?;
        let total_paid = amount(&record, total_paid, "total paid", row_number)?;
        let bases = taxable_base
            .checked_add(unaffected_base)
            .ok_or("cash-purchase subtotal overflow")?;
        let igv = subtotal
            .checked_sub(bases)
            .filter(|value| *value >= 0)
            .ok_or_else(|| {
                format!("row {row_number}: subtotal is below the taxable and unaffected bases")
            })?;
        let expected_total = subtotal
            .checked_add(perception)
            .ok_or("cash-purchase total overflow")?;
        if total_paid != expected_total {
            return Err(format!(
                "row {row_number}: total paid does not equal subtotal plus perception"
            )
            .into());
        }

        let sequence_value = sequence.map_or("", |column| &record[column]);
        let sequence_value = if sequence_value.is_empty() {
            format!("{line_number:03}")
        } else {
            sequence_value.to_owned()
        };
        let purchase = Compra {
            date: record[date].to_owned(),
            subjournal: record[subjournal].to_owned(),
            voucher: record[voucher].to_owned(),
            sequence: sequence_value,
            provider: provider_code,
            provider_name: record[provider_name].to_owned(),
            ruc: record[ruc].to_owned(),
            document_type: record[document_type].to_owned(),
            document_number: record[document_number].to_owned(),
            document_date: record[document_date].to_owned(),
            due_date: record[due_date].to_owned(),
            currency: record[currency].to_owned(),
            register_column: record[register_column].to_owned(),
            taxable_base,
            unaffected_base,
            subtotal,
            igv,
            perception,
            total_paid,
            cost_center: record[cost_center].to_owned(),
            area: record[area].to_owned(),
        };
        let key = (
            purchase.date.clone(),
            purchase.subjournal.clone(),
            purchase.voucher.clone(),
            purchase.provider.clone(),
            purchase.document_type.clone(),
            purchase.document_number.clone(),
        );
        match purchases.entry(key) {
            Entry::Vacant(entry) => {
                entry.insert(purchase);
            }
            Entry::Occupied(entry) if entry.get().same_purchase_values(&purchase) => {}
            Entry::Occupied(_) => {
                return Err(format!(
                    "row {row_number}: duplicate purchase document has inconsistent register values or identity snapshots"
                )
                .into());
            }
        }
    }

    let mut purchases: Vec<_> = purchases.into_values().collect();
    purchases.sort_by(|left, right| compare(left, right, order));
    let mut totals: BTreeMap<String, Totales> = BTreeMap::new();
    for purchase in &purchases {
        totals
            .entry(purchase.currency.clone())
            .or_default()
            .add(purchase)?;
    }

    let mut writer = csv::Writer::from_writer(Vec::new());
    writer.write_record([
        "record_type",
        "parity",
        "month",
        "order",
        "date",
        "subjournal",
        "voucher",
        "sequence",
        "provider",
        "provider_name",
        "ruc",
        "document_type",
        "document_number",
        "document_date",
        "due_date",
        "currency",
        "register_column",
        "taxable_base",
        "unaffected_base",
        "subtotal",
        "igv",
        "perception",
        "total_paid",
        "cost_center",
        "area",
    ])?;
    let mut criteria = blank_record();
    criteria[0] = "criteria".to_owned();
    criteria[1] = "partial".to_owned();
    criteria[2] = month.to_owned();
    criteria[3] = order_name(order).to_owned();
    writer.write_record(criteria)?;

    for purchase in purchases {
        let mut row = blank_record();
        row[0] = "purchase".to_owned();
        row[1] = "partial".to_owned();
        row[2] = month.to_owned();
        row[3] = order_name(order).to_owned();
        row[4] = purchase.date;
        row[5] = purchase.subjournal;
        row[6] = purchase.voucher;
        row[7] = purchase.sequence;
        row[8] = purchase.provider;
        row[9] = purchase.provider_name;
        row[10] = purchase.ruc;
        row[11] = purchase.document_type;
        row[12] = purchase.document_number;
        row[13] = purchase.document_date;
        row[14] = purchase.due_date;
        row[15] = purchase.currency;
        row[16] = purchase.register_column;
        row[17] = money(purchase.taxable_base);
        row[18] = money(purchase.unaffected_base);
        row[19] = money(purchase.subtotal);
        row[20] = money(purchase.igv);
        row[21] = money(purchase.perception);
        row[22] = money(purchase.total_paid);
        row[23] = purchase.cost_center;
        row[24] = purchase.area;
        writer.write_record(row)?;
    }
    for (currency, total) in totals {
        let mut row = blank_record();
        row[0] = "total".to_owned();
        row[1] = "partial".to_owned();
        row[2] = month.to_owned();
        row[3] = order_name(order).to_owned();
        row[15] = currency;
        row[17] = money(total.taxable_base);
        row[18] = money(total.unaffected_base);
        row[19] = money(total.subtotal);
        row[20] = money(total.igv);
        row[21] = money(total.perception);
        row[22] = money(total.total_paid);
        writer.write_record(row)?;
    }
    out.write_all(&writer.into_inner()?)?;
    Ok(())
}

fn amount(
    row: &csv::StringRecord,
    column: usize,
    label: &str,
    row_number: usize,
) -> Result<i128, Box<dyn Error>> {
    let value =
        cents(&row[column]).map_err(|error| format!("row {row_number}: {label}: {error}"))?;
    if value < 0 {
        return Err(format!("row {row_number}: {label} cannot be negative").into());
    }
    Ok(value)
}

fn compare(left: &Compra, right: &Compra, order: Orden) -> Ordering {
    let primary = match order {
        Orden::Proveedor => (&left.provider, &left.document_type, &left.document_number).cmp(&(
            &right.provider,
            &right.document_type,
            &right.document_number,
        )),
        Orden::Documento => (&left.document_type, &left.document_number)
            .cmp(&(&right.document_type, &right.document_number)),
        Orden::Fecha => (
            &left.document_date,
            &left.document_type,
            &left.document_number,
        )
            .cmp(&(
                &right.document_date,
                &right.document_type,
                &right.document_number,
            )),
        Orden::Subdiario => (&left.subjournal, &left.document_type, &left.document_number).cmp(&(
            &right.subjournal,
            &right.document_type,
            &right.document_number,
        )),
    };
    primary
        .then_with(|| left.date.cmp(&right.date))
        .then_with(|| left.subjournal.cmp(&right.subjournal))
        .then_with(|| left.voucher.cmp(&right.voucher))
        .then_with(|| left.sequence.cmp(&right.sequence))
}

fn order_name(order: Orden) -> &'static str {
    match order {
        Orden::Proveedor => "proveedor",
        Orden::Documento => "documento",
        Orden::Fecha => "fecha",
        Orden::Subdiario => "subdiario",
    }
}

fn optional_column(headers: &csv::StringRecord, name: &str) -> Option<usize> {
    headers.iter().position(|header| header == name)
}

fn blank_record() -> Vec<String> {
    vec![String::new(); REPORT_COLUMNS]
}

fn validar_mes(month: &str) -> Result<(), Box<dyn Error>> {
    if month.len() != 7
        || !month.bytes().all(|byte| byte.is_ascii())
        || month.as_bytes()[4] != b'-'
        || !month[..4].bytes().all(|byte| byte.is_ascii_digit())
        || !month[5..].bytes().all(|byte| byte.is_ascii_digit())
        || month[..4].parse::<u32>()? == 0
        || !matches!(month[5..].parse::<u8>()?, 1..=12)
    {
        return Err("month must be a valid YYYY-MM value".into());
    }
    Ok(())
}

fn valid_date(date: &str) -> bool {
    if date.len() != 10
        || !date.bytes().all(|byte| byte.is_ascii())
        || date.as_bytes()[4] != b'-'
        || date.as_bytes()[7] != b'-'
        || !date[..4].bytes().all(|byte| byte.is_ascii_digit())
        || !date[5..7].bytes().all(|byte| byte.is_ascii_digit())
        || !date[8..].bytes().all(|byte| byte.is_ascii_digit())
    {
        return false;
    }
    let Ok(year) = date[..4].parse::<u32>() else {
        return false;
    };
    let Ok(month) = date[5..7].parse::<u32>() else {
        return false;
    };
    let Ok(day) = date[8..].parse::<u32>() else {
        return false;
    };
    let days = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) => 29,
        2 => 28,
        _ => return false,
    };
    year > 0 && (1..=days).contains(&day)
}
