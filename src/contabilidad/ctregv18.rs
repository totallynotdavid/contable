use crate::{
    contabilidad::importes::{cents, money},
    contabilidad::{comprobantes, ctregv12},
};
use std::{error::Error, io::Write, path::Path};
use time::{OffsetDateTime, format_description};

const MN_AMOUNT_FIELDS: [&str; 11] = [
    "VT_MNAFEC",
    "VT_MNBAIMR",
    "VT_MNEXPO",
    "VT_MNINAF",
    "VT_MNIGV",
    "VT_MNIGVR",
    "VT_MNISC",
    "VT_MNOTR",
    "VT_MDESCT",
    "VT_MNICBPER",
    "VT_MNTOTAL",
];

const US_AMOUNT_FIELDS: [&str; 11] = [
    "VT_USAFEC",
    "VT_USBAIMR",
    "VT_USEXPO",
    "VT_USINAF",
    "VT_USIGV",
    "VT_USIGVR",
    "VT_USISC",
    "VT_USOTR",
    "VT_UDESCT",
    "VT_USICBPER",
    "VT_USTOTAL",
];

const HEADERS: [&str; 41] = [
    "record_type",
    "parity",
    "month",
    "order",
    "total_by_date",
    "print_voucher_number",
    "print_datetime",
    "company",
    "summary_label",
    "document_date",
    "voucher_date",
    "subjournal",
    "voucher",
    "document_type",
    "series",
    "document_number",
    "customer_ruc",
    "customer_name",
    "transaction_currency",
    "mn_taxable_base",
    "mn_recalculated_base",
    "mn_exports",
    "mn_unaffected",
    "mn_igv",
    "mn_recalculated_igv",
    "mn_isc",
    "mn_other_taxes",
    "mn_discount",
    "mn_icbper",
    "mn_total",
    "us_taxable_base",
    "us_recalculated_base",
    "us_exports",
    "us_unaffected",
    "us_igv",
    "us_recalculated_igv",
    "us_isc",
    "us_other_taxes",
    "us_discount",
    "us_icbper",
    "us_total",
];

#[derive(Clone, Copy)]
pub struct Selection<'a> {
    pub month: &'a str,
    pub order: &'a str,
    pub total_by_date: &'a str,
    pub print_voucher_number: &'a str,
    pub print_datetime: &'a str,
    pub company: &'a str,
}

#[derive(Clone, Copy)]
struct CurrencyAmounts {
    values: [i128; 11],
    available: bool,
}

#[derive(Clone, Copy)]
struct RowAmounts {
    mn: CurrencyAmounts,
    us: CurrencyAmounts,
}

#[derive(Clone, Copy)]
struct InputColumns {
    document_date: usize,
    voucher_date: usize,
    subjournal: usize,
    voucher: usize,
    document_type: usize,
    series: usize,
    document_number: usize,
    annex_type: usize,
    annex_code: usize,
    customer_ruc: usize,
    customer_name: usize,
    transaction_currency: usize,
    mn_amounts: [usize; 11],
    us_amounts: [usize; 11],
}

#[derive(Clone, Copy, Default)]
struct Totals {
    rows: usize,
    available_rows: [usize; 2],
    amounts: [[i128; 11]; 2],
}

impl Totals {
    fn add(&mut self, row: RowAmounts) -> Result<(), Box<dyn Error>> {
        self.rows = self
            .rows
            .checked_add(1)
            .ok_or_else(|| "sales row count overflow".to_owned())?;
        for (currency_index, currency) in [row.mn, row.us].into_iter().enumerate() {
            if currency.available {
                self.available_rows[currency_index] = self.available_rows[currency_index]
                    .checked_add(1)
                    .ok_or_else(|| "sales currency row count overflow".to_owned())?;
            }
            for (amount_index, value) in currency.values.into_iter().enumerate() {
                self.amounts[currency_index][amount_index] = self.amounts[currency_index]
                    [amount_index]
                    .checked_add(value)
                    .ok_or_else(|| "sales bimonetary total overflow".to_owned())?;
            }
        }
        Ok(())
    }

    fn currency_values(self, currency_index: usize) -> [Option<String>; 11] {
        if self.available_rows[currency_index] != self.rows {
            return [const { None }; 11];
        }
        std::array::from_fn(|index| Some(money(self.amounts[currency_index][index])))
    }
}

pub fn emitir(
    register_path: &Path,
    selection: Selection<'_>,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate_selection(selection)?;
    let printed_at = if selection.print_datetime == "S" {
        let format = format_description::parse_borrowed::<3>(
            "[year]-[month]-[day] [hour]:[minute]:[second] UTC",
        )?;
        OffsetDateTime::now_utc().format(&format)?
    } else {
        String::new()
    };
    let columns = input_columns()?;
    let mut source = ctregv12::leer(register_path)?;
    source.sort_by_key(|row| sort_key(row, columns, selection.order));

    let mut writer = csv::Writer::from_writer(&mut out);
    writer.write_record(HEADERS)?;
    writer.write_record(base_row(&selection, "criteria", "", &printed_at))?;

    let mut grand_total = Totals::default();
    let mut date_total = Totals::default();
    let mut active_date: Option<String> = None;
    for row in &source {
        let amounts = row_amounts(row, columns)?;
        if selection.total_by_date == "S" {
            let date = row[columns.document_date].clone();
            if active_date.as_ref().is_some_and(|current| current != &date) {
                writer.write_record(total_row(
                    &selection,
                    "date_total",
                    "TOTAL DEL DÍA",
                    active_date.as_deref().unwrap_or(""),
                    date_total,
                    &printed_at,
                ))?;
                date_total = Totals::default();
            }
            active_date = Some(date);
            date_total.add(amounts)?;
        }
        grand_total.add(amounts)?;
        writer.write_record(detail_row(row, columns, &selection, amounts, &printed_at))?;
    }

    if selection.total_by_date == "S" {
        if let Some(date) = active_date {
            writer.write_record(total_row(
                &selection,
                "date_total",
                "TOTAL DEL DÍA",
                &date,
                date_total,
                &printed_at,
            ))?;
        }
    }
    writer.write_record(total_row(
        &selection,
        "grand_total",
        "TOTAL GENERAL",
        "",
        grand_total,
        &printed_at,
    ))?;
    writer.flush()?;
    Ok(())
}

fn validate_selection(selection: Selection<'_>) -> Result<(), Box<dyn Error>> {
    if selection.month.len() != 7
        || selection.month.as_bytes().get(4) != Some(&b'-')
        || !selection
            .month
            .bytes()
            .enumerate()
            .all(|(index, byte)| index == 4 || byte.is_ascii_digit())
        || !comprobantes::valid_date(&format!("{}-01", selection.month))
    {
        return Err("month must be a valid YYYY-MM value".into());
    }
    if !matches!(selection.order, "1" | "2" | "3" | "4" | "5" | "6") {
        return Err("order must be between 1 and 6".into());
    }
    for (name, value) in [
        ("total-by-date", selection.total_by_date),
        ("print-voucher-number", selection.print_voucher_number),
        ("print-datetime", selection.print_datetime),
    ] {
        if !matches!(value, "S" | "N") {
            return Err(format!("{name} must be S or N").into());
        }
    }
    if selection.total_by_date == "S" && selection.order != "2" {
        return Err("totals by document date require order 2".into());
    }
    if selection.company.trim().is_empty() {
        return Err("company name must not be empty".into());
    }
    Ok(())
}

fn input_columns() -> Result<InputColumns, Box<dyn Error>> {
    let index = |name: &str| -> Result<usize, Box<dyn Error>> {
        ctregv12::indice(name)
            .ok_or_else(|| format!("sales register column {name} is missing").into())
    };
    let indices = |names: &[&str; 11]| -> Result<[usize; 11], Box<dyn Error>> {
        let mut result = [0; 11];
        for (position, name) in names.iter().enumerate() {
            result[position] = index(name)?;
        }
        Ok(result)
    };
    Ok(InputColumns {
        document_date: index("VT_FECDOC")?,
        voucher_date: index("VT_FECCOM")?,
        subjournal: index("VT_SUBDIA")?,
        voucher: index("VT_COMPRO")?,
        document_type: index("VT_TIPDOC")?,
        series: index("VT_SERDOC")?,
        document_number: index("VT_NUMDOC")?,
        annex_type: index("VT_VANEXO")?,
        annex_code: index("VT_CODANE")?,
        customer_ruc: index("VT_RUC")?,
        customer_name: index("VT_NOMBRE")?,
        transaction_currency: index("VT_CODMON")?,
        mn_amounts: indices(&MN_AMOUNT_FIELDS)?,
        us_amounts: indices(&US_AMOUNT_FIELDS)?,
    })
}

fn row_amounts(row: &[String], columns: InputColumns) -> Result<RowAmounts, Box<dyn Error>> {
    Ok(RowAmounts {
        mn: currency_amounts(row, columns.transaction_currency, &columns.mn_amounts, "MN")?,
        us: currency_amounts(row, columns.transaction_currency, &columns.us_amounts, "US")?,
    })
}

fn currency_amounts(
    row: &[String],
    transaction_currency: usize,
    columns: &[usize; 11],
    currency: &str,
) -> Result<CurrencyAmounts, Box<dyn Error>> {
    let mut values = [0; 11];
    for (position, column) in columns.iter().enumerate() {
        if !row[*column].is_empty() {
            values[position] = cents(&row[*column])
                .map_err(|error| format!("invalid {currency} sales amount: {error}"))?;
        }
    }
    let available = row[transaction_currency] == currency
        || columns.iter().any(|column| !row[*column].is_empty());
    Ok(CurrencyAmounts { values, available })
}

fn sort_key(
    row: &[String],
    columns: InputColumns,
    order: &str,
) -> (String, String, String, String, String) {
    let document_type = row[columns.document_type].clone();
    let series = row[columns.series].clone();
    let number = row[columns.document_number].clone();
    let document_date = row[columns.document_date].clone();
    match order {
        "1" => (document_type, series, number, document_date, String::new()),
        "2" => (document_date, document_type, series, number, String::new()),
        "3" => (
            row[columns.voucher_date].clone(),
            document_type,
            series,
            number,
            String::new(),
        ),
        "4" => (
            row[columns.annex_type].clone(),
            row[columns.annex_code].clone(),
            document_type,
            series,
            number,
        ),
        "5" => (
            row[columns.subjournal].clone(),
            document_date,
            document_type,
            series,
            number,
        ),
        "6" => (
            document_type,
            String::new(),
            String::new(),
            String::new(),
            String::new(),
        ),
        _ => unreachable!("order was validated"),
    }
}

fn detail_row(
    source: &[String],
    columns: InputColumns,
    selection: &Selection<'_>,
    amounts: RowAmounts,
    printed_at: &str,
) -> Vec<String> {
    let mut row = base_row(selection, "detail", "", printed_at);
    for (index, column) in [
        (9, columns.document_date),
        (10, columns.voucher_date),
        (11, columns.subjournal),
        (13, columns.document_type),
        (14, columns.series),
        (15, columns.document_number),
        (16, columns.customer_ruc),
        (17, columns.customer_name),
        (18, columns.transaction_currency),
    ] {
        row[index] = source[column].clone();
    }
    if selection.print_voucher_number == "S" {
        row[12] = source[columns.voucher].clone();
    }
    set_row_amounts(&mut row, amounts);
    row
}

fn total_row(
    selection: &Selection<'_>,
    record_type: &str,
    label: &str,
    document_date: &str,
    totals: Totals,
    printed_at: &str,
) -> Vec<String> {
    let mut row = base_row(selection, record_type, label, printed_at);
    row[9] = document_date.to_owned();
    let mn = totals.currency_values(0);
    let us = totals.currency_values(1);
    for (index, value) in mn.into_iter().enumerate() {
        row[19 + index] = value.unwrap_or_default();
    }
    for (index, value) in us.into_iter().enumerate() {
        row[30 + index] = value.unwrap_or_default();
    }
    row
}

fn set_row_amounts(row: &mut [String], amounts: RowAmounts) {
    for (index, value) in amounts.mn.values.into_iter().enumerate() {
        row[19 + index] = if amounts.mn.available {
            money(value)
        } else {
            String::new()
        };
    }
    for (index, value) in amounts.us.values.into_iter().enumerate() {
        row[30 + index] = if amounts.us.available {
            money(value)
        } else {
            String::new()
        };
    }
}

fn base_row(
    selection: &Selection<'_>,
    record_type: &str,
    label: &str,
    printed_at: &str,
) -> Vec<String> {
    let mut row = vec![String::new(); HEADERS.len()];
    row[0] = record_type.to_owned();
    row[1] = "partial".to_owned();
    row[2] = selection.month.to_owned();
    row[3] = selection.order.to_owned();
    row[4] = selection.total_by_date.to_owned();
    row[5] = selection.print_voucher_number.to_owned();
    row[6] = printed_at.to_owned();
    row[7] = selection.company.to_owned();
    row[8] = label.to_owned();
    row
}
