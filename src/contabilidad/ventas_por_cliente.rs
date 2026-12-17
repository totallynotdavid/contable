use crate::{
    contabilidad::importes::{cents, money},
    contabilidad::{comprobantes, ctregv12},
};
use std::{collections::BTreeMap, error::Error, io::Write, path::PathBuf};

const FIXED_HEADERS: [&str; 11] = [
    "record_type",
    "parity",
    "month_start",
    "month_end",
    "currency",
    "grouping",
    "customer_key",
    "annex_type",
    "customer_code",
    "customer_ruc",
    "customer_name",
];

#[derive(Clone, Copy)]
pub struct Selection<'a> {
    pub month_start: &'a str,
    pub month_end: &'a str,
    pub currency: &'a str,
}

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
struct CustomerKey {
    grouping: String,
    annex_type: String,
    value: String,
}

#[derive(Clone)]
struct Customer {
    annex_type: String,
    code: String,
    ruc: String,
    name: String,
    monthly_totals: Vec<i128>,
}

struct Columns {
    transaction_currency: usize,
    total: usize,
    selected_amounts: [usize; 11],
    annex_type: usize,
    customer_code: usize,
    customer_ruc: usize,
    customer_name: usize,
    subjournal: usize,
    voucher: usize,
    register_column: usize,
    document_type: usize,
    series: usize,
    document_number: usize,
}

pub fn emitir(
    archives: &[PathBuf],
    selection: Selection<'_>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate_currency(selection.currency)?;
    let months = selected_months(selection.month_start, selection.month_end)?;
    if archives.len() != months.len() {
        return Err(format!(
            "the inclusive range {} through {} needs {} monthly archives in order; received {}",
            selection.month_start,
            selection.month_end,
            months.len(),
            archives.len()
        )
        .into());
    }

    let columns = columns(selection.currency)?;
    let customers = aggregate(archives, &months, &columns, selection.currency)?;
    write_report(customers, &months, selection, out)
}

fn aggregate(
    archives: &[PathBuf],
    months: &[String],
    columns: &Columns,
    currency: &str,
) -> Result<BTreeMap<CustomerKey, Customer>, Box<dyn Error>> {
    let mut customers = BTreeMap::<CustomerKey, Customer>::new();
    for (month_index, (month, path)) in months.iter().zip(archives).enumerate() {
        let rows = ctregv12::leer(path).map_err(|error| format!("{month}: {error}"))?;
        for (row_index, row) in rows.iter().enumerate() {
            if !has_selected_currency(row, columns, currency) {
                continue;
            }

            let key = customer_key(row, columns, month);
            let customer = customers.entry(key.clone()).or_insert_with(|| Customer {
                annex_type: row[columns.annex_type].trim().to_owned(),
                code: row[columns.customer_code].trim().to_owned(),
                ruc: row[columns.customer_ruc].trim().to_owned(),
                name: row[columns.customer_name].trim().to_owned(),
                monthly_totals: vec![0; months.len()],
            });
            fill_missing(&mut customer.annex_type, &row[columns.annex_type]);
            fill_missing(&mut customer.code, &row[columns.customer_code]);
            fill_missing(&mut customer.ruc, &row[columns.customer_ruc]);
            fill_missing(&mut customer.name, &row[columns.customer_name]);

            let amount = if row[columns.total].trim().is_empty() {
                0
            } else {
                cents(&row[columns.total]).map_err(|error| {
                    format!(
                        "{month}: sales register row {} has invalid total: {error}",
                        row_index + 2
                    )
                })?
            };
            customer.monthly_totals[month_index] = checked_add(
                customer.monthly_totals[month_index],
                amount,
                "customer month",
            )?;
        }
    }
    Ok(customers)
}

fn write_report(
    customers: BTreeMap<CustomerKey, Customer>,
    months: &[String],
    selection: Selection<'_>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut headers = FIXED_HEADERS
        .iter()
        .map(|header| (*header).to_owned())
        .collect::<Vec<_>>();
    headers.extend(months.iter().cloned());
    headers.push("period_total".to_owned());

    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(&headers)?;
    writer.write_record(criteria_row(&selection, headers.len()))?;
    for (key, customer) in customers {
        let customer_key = display_key(&key);
        let mut record = vec![
            "detail".to_owned(),
            "partial".to_owned(),
            selection.month_start.to_owned(),
            selection.month_end.to_owned(),
            selection.currency.to_owned(),
            key.grouping,
            customer_key,
            customer.annex_type,
            customer.code,
            customer.ruc,
            customer.name,
        ];
        let mut period_total = 0;
        for amount in customer.monthly_totals {
            period_total = checked_add(period_total, amount, "customer period")?;
            record.push(money(amount));
        }
        record.push(money(period_total));
        writer.write_record(record)?;
    }
    writer.flush()?;
    Ok(())
}

fn validate_currency(currency: &str) -> Result<(), Box<dyn Error>> {
    if !matches!(currency, "MN" | "US") {
        return Err("currency must be MN or US".into());
    }
    Ok(())
}

fn selected_months(start: &str, end: &str) -> Result<Vec<String>, Box<dyn Error>> {
    let (start_year, start_month) = parse_month(start)?;
    let (end_year, end_month) = parse_month(end)?;
    let count = (end_year - start_year) * 12 + end_month - start_month + 1;
    if count <= 0 {
        return Err("month_start must be on or before month_end".into());
    }

    let mut months = Vec::with_capacity(count as usize);
    for offset in 0..count {
        let absolute_month = start_year * 12 + start_month - 1 + offset;
        months.push(format!(
            "{:04}-{:02}",
            absolute_month / 12,
            absolute_month % 12 + 1
        ));
    }
    Ok(months)
}

fn parse_month(month: &str) -> Result<(i32, i32), Box<dyn Error>> {
    if month.len() != 7
        || month.as_bytes().get(4) != Some(&b'-')
        || !month
            .bytes()
            .enumerate()
            .all(|(index, byte)| index == 4 || byte.is_ascii_digit())
        || !comprobantes::valid_date(&format!("{month}-01"))
    {
        return Err(format!("{month} must be a valid YYYY-MM value").into());
    }
    Ok((month[..4].parse()?, month[5..].parse()?))
}

fn columns(currency: &str) -> Result<Columns, Box<dyn Error>> {
    let index = |name: &str| -> Result<usize, Box<dyn Error>> {
        ctregv12::indice(name)
            .ok_or_else(|| format!("sales register column {name} is missing").into())
    };
    let prefix = if currency == "MN" { "VT_MN" } else { "VT_US" };
    let total = index(&format!("{prefix}TOTAL"))?;
    let discount = index(if currency == "MN" {
        "VT_MDESCT"
    } else {
        "VT_UDESCT"
    })?;
    let icbper = index(if currency == "MN" {
        "VT_MNICBPER"
    } else {
        "VT_USICBPER"
    })?;
    Ok(Columns {
        transaction_currency: index("VT_CODMON")?,
        total,
        selected_amounts: [
            index(&format!("{prefix}AFEC"))?,
            index(&format!("{prefix}BAIMR"))?,
            index(&format!("{prefix}EXPO"))?,
            index(&format!("{prefix}INAF"))?,
            index(&format!("{prefix}IGV"))?,
            index(&format!("{prefix}IGVR"))?,
            index(&format!("{prefix}ISC"))?,
            index(&format!("{prefix}OTR"))?,
            discount,
            icbper,
            total,
        ],
        annex_type: index("VT_VANEXO")?,
        customer_code: index("VT_CODANE")?,
        customer_ruc: index("VT_RUC")?,
        customer_name: index("VT_NOMBRE")?,
        subjournal: index("VT_SUBDIA")?,
        voucher: index("VT_COMPRO")?,
        register_column: index("VT_COLUM")?,
        document_type: index("VT_TIPDOC")?,
        series: index("VT_SERDOC")?,
        document_number: index("VT_NUMDOC")?,
    })
}

fn has_selected_currency(row: &[String], columns: &Columns, currency: &str) -> bool {
    row[columns.transaction_currency] == currency
        || columns
            .selected_amounts
            .iter()
            .any(|index| !row[*index].trim().is_empty())
}

fn customer_key(row: &[String], columns: &Columns, month: &str) -> CustomerKey {
    let annex_type = row[columns.annex_type].trim().to_owned();
    let code = row[columns.customer_code].trim();
    if !code.is_empty() {
        return CustomerKey {
            grouping: "annex".to_owned(),
            annex_type,
            value: code.to_owned(),
        };
    }

    let ruc = row[columns.customer_ruc].trim();
    if !ruc.is_empty() {
        return CustomerKey {
            grouping: "ruc".to_owned(),
            annex_type: String::new(),
            value: ruc.to_owned(),
        };
    }

    let name = row[columns.customer_name].trim();
    if !name.is_empty() {
        return CustomerKey {
            grouping: "name".to_owned(),
            annex_type: String::new(),
            value: name.to_lowercase(),
        };
    }

    let mut document_parts = vec![month.to_owned()];
    document_parts.extend(
        [
            columns.subjournal,
            columns.voucher,
            columns.register_column,
            columns.document_type,
            columns.series,
            columns.document_number,
        ]
        .into_iter()
        .map(|index| row[index].trim().to_owned()),
    );
    let document_key = document_parts.join("/");
    CustomerKey {
        grouping: "document".to_owned(),
        annex_type: String::new(),
        value: document_key,
    }
}

fn display_key(key: &CustomerKey) -> String {
    if key.annex_type.is_empty() {
        key.value.clone()
    } else {
        format!("{}:{}", key.annex_type, key.value)
    }
}

fn fill_missing(target: &mut String, source: &str) {
    if target.is_empty() && !source.trim().is_empty() {
        target.push_str(source.trim());
    }
}

fn criteria_row(selection: &Selection<'_>, width: usize) -> Vec<String> {
    let mut row = vec![String::new(); width];
    row[0] = "criteria".to_owned();
    row[1] = "partial".to_owned();
    row[2] = selection.month_start.to_owned();
    row[3] = selection.month_end.to_owned();
    row[4] = selection.currency.to_owned();
    row
}

fn checked_add(left: i128, right: i128, label: &str) -> Result<i128, Box<dyn Error>> {
    left.checked_add(right)
        .ok_or_else(|| format!("sales {label} total overflow").into())
}
