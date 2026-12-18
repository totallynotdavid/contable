use crate::{
    contabilidad::{
        comprobantes,
        importes::{cents, money},
    },
    vouchers::{column, deleted},
};
use std::{collections::HashMap, error::Error, io::Write, path::Path};

pub const USAGE: &str = "contable ctcost90 comparar CTCOMD.csv CTPLAN.csv CTTABL.csv START_YYYY-MM-DD END_YYYY-MM-DD CENTER_FROM CENTER_TO MN|US 13|23 centro|rubro";

const HEADERS: [&str; 23] = [
    "record_type",
    "parity",
    "start_date",
    "end_date",
    "center_from",
    "center_to",
    "currency",
    "rubric_table",
    "grouping",
    "primary_code",
    "primary_name",
    "secondary_code",
    "secondary_name",
    "account",
    "account_name",
    "subjournal",
    "voucher",
    "document_type",
    "document_number",
    "document_date",
    "glosa",
    "side",
    "amount",
];

#[derive(Clone)]
struct Account {
    name: String,
    rubric: String,
}

#[derive(Clone)]
struct Detail {
    center: String,
    center_name: String,
    rubric: String,
    rubric_name: String,
    account: String,
    account_name: String,
    subjournal: String,
    voucher: String,
    document_type: String,
    document_number: String,
    date: String,
    glosa: String,
    side: String,
    amount: i128,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Grouping {
    Center,
    Rubric,
}

impl Grouping {
    fn parse(value: &str) -> Result<Self, Box<dyn Error>> {
        match value {
            "centro" => Ok(Self::Center),
            "rubro" => Ok(Self::Rubric),
            _ => Err("grouping must be centro or rubro".into()),
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Center => "centro",
            Self::Rubric => "rubro",
        }
    }
}

struct Selection<'a> {
    start: &'a str,
    end: &'a str,
    center_from: &'a str,
    center_to: &'a str,
    currency: &'a str,
    table: &'a str,
    grouping: Grouping,
}

pub fn run(args: &[std::ffi::OsString]) -> Result<(), Box<dyn Error>> {
    if args.len() != 13 || args.get(2).is_none_or(|value| value != "comparar") {
        return Err(USAGE.into());
    }
    emitir(
        Path::new(&args[3]),
        Path::new(&args[4]),
        Path::new(&args[5]),
        &args[6].to_string_lossy(),
        &args[7].to_string_lossy(),
        &args[8].to_string_lossy(),
        &args[9].to_string_lossy(),
        &args[10].to_string_lossy(),
        &args[11].to_string_lossy(),
        &args[12].to_string_lossy(),
        std::io::stdout().lock(),
    )
}

fn emitir(
    details_path: &Path,
    accounts_path: &Path,
    tables_path: &Path,
    start: &str,
    end: &str,
    center_from: &str,
    center_to: &str,
    currency: &str,
    table: &str,
    grouping: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let center_from = center_from.trim();
    let center_to = center_to.trim();
    validate_date(start, "start date")?;
    validate_date(end, "end date")?;
    if start > end {
        return Err("start date must be on or before end date".into());
    }
    if center_from.trim().is_empty() || center_to.trim().is_empty() {
        return Err("both cost-center bounds are required".into());
    }
    if center_from > center_to {
        return Err("center start must be on or before center end".into());
    }
    if !matches!(currency, "MN" | "US") {
        return Err("currency must be MN or US".into());
    }
    if !matches!(table, "13" | "23") {
        return Err("rubric table must be 13 or 23".into());
    }
    let grouping = Grouping::parse(grouping)?;
    let centers_and_rubrics = read_labels(tables_path, table)?;
    let accounts = read_accounts(accounts_path, table)?;
    let details = read_details(
        details_path,
        &accounts,
        &centers_and_rubrics,
        &Selection {
            start,
            end,
            center_from,
            center_to,
            currency,
            table,
            grouping,
        },
    )?;
    if details.is_empty() {
        return Err("no CTCOMD rows match the CTCOST90 selection".into());
    }
    write_workpaper(
        out,
        &Selection {
            start,
            end,
            center_from,
            center_to,
            currency,
            table,
            grouping,
        },
        details,
    )
}

fn validate_date(value: &str, name: &str) -> Result<(), Box<dyn Error>> {
    if !comprobantes::valid_date(value) {
        return Err(format!("{name} must use a valid YYYY-MM-DD date").into());
    }
    Ok(())
}

fn read_labels(
    path: &Path,
    rubric_table: &str,
) -> Result<HashMap<(String, String), String>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let table = column(&headers, "TCOD")?;
    let key = column(&headers, "TCLAVE")?;
    let name = column(&headers, "TDESCRI")?;
    let deleted_index = headers.iter().position(|header| header == "_deleted");
    let mut labels = HashMap::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let row_number = index + 2;
        if row.len() != headers.len() {
            return Err(format!("CTTABL row {row_number} has the wrong number of columns").into());
        }
        if let Some(deleted_index) = deleted_index
            && deleted(row.get(deleted_index).unwrap_or_default())
                .map_err(|error| format!("CTTABL row {row_number}: {error}"))?
        {
            continue;
        }
        let table_code = row[table].trim();
        if table_code != "05" && table_code != rubric_table {
            continue;
        }
        let code = row[key].trim();
        if code.is_empty() {
            continue;
        }
        let key = (table_code.to_owned(), code.to_owned());
        let value = row[name].trim().to_owned();
        if labels.insert(key.clone(), value).is_some() {
            return Err(
                format!("CTTABL has duplicate active Table {} key {}", key.0, key.1).into(),
            );
        }
    }
    Ok(labels)
}

fn read_accounts(
    path: &Path,
    rubric_table: &str,
) -> Result<HashMap<String, Account>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let code = column(&headers, "PCUENTA")?;
    let name = column(&headers, "PDESCRI")?;
    let kind = column(&headers, "PVTIPCTA")?;
    let rubric = column(
        &headers,
        if rubric_table == "13" {
            "PFORGNA"
        } else {
            "PFOR05"
        },
    )?;
    let deleted_index = headers.iter().position(|header| header == "_deleted");
    let mut accounts = HashMap::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let row_number = index + 2;
        if row.len() != headers.len() {
            return Err(format!("CTPLAN row {row_number} has the wrong number of columns").into());
        }
        if let Some(deleted_index) = deleted_index
            && deleted(row.get(deleted_index).unwrap_or_default())
                .map_err(|error| format!("CTPLAN row {row_number}: {error}"))?
        {
            continue;
        }
        if row[kind].trim() == "X" {
            continue;
        }
        let account_code = row[code].trim();
        if account_code.is_empty() {
            continue;
        }
        let account = Account {
            name: row[name].trim().to_owned(),
            rubric: row[rubric].trim().to_owned(),
        };
        if accounts.insert(account_code.to_owned(), account).is_some() {
            return Err(format!("CTPLAN has duplicate active account {account_code}").into());
        }
    }
    Ok(accounts)
}

fn read_details(
    path: &Path,
    accounts: &HashMap<String, Account>,
    labels: &HashMap<(String, String), String>,
    selection: &Selection<'_>,
) -> Result<Vec<Detail>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let center = column(&headers, "DCENCOS")?;
    let account = column(&headers, "DCUENTA")?;
    let subjournal = column(&headers, "DSUBDIA")?;
    let voucher = column(&headers, "DCOMPRO")?;
    let date = column(&headers, "DFECCOM2")?;
    let document_type = column(&headers, "DTIPDOC")?;
    let document_number = column(&headers, "DNUMDOC")?;
    let side = column(&headers, "DDH")?;
    let national_amount = column(&headers, "DMNIMPOR")?;
    let dollar_amount = column(&headers, "DUSIMPOR")?;
    let glosa = column(&headers, "DXGLOSA")?;
    let deleted_index = headers.iter().position(|header| header == "_deleted");
    let amount_column = if selection.currency == "MN" {
        national_amount
    } else {
        dollar_amount
    };
    let amount_name = if selection.currency == "MN" {
        "DMNIMPOR"
    } else {
        "DUSIMPOR"
    };
    let mut details = Vec::new();

    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let row_number = index + 2;
        if row.len() != headers.len() {
            return Err(format!("CTCOMD row {row_number} has the wrong number of columns").into());
        }
        if let Some(deleted_index) = deleted_index
            && deleted(row.get(deleted_index).unwrap_or_default())
                .map_err(|error| format!("CTCOMD row {row_number}: {error}"))?
        {
            continue;
        }
        let center_code = row[center].trim();
        if center_code < selection.center_from || center_code > selection.center_to {
            continue;
        }
        let document_date = normalize_date(&row[date])
            .map_err(|error| format!("CTCOMD row {row_number} has invalid DFECCOM2: {error}"))?;
        if document_date.as_str() < selection.start || document_date.as_str() > selection.end {
            continue;
        }
        let account_code = row[account].trim();
        let Some(account_data) = accounts.get(account_code) else {
            continue;
        };
        let center_name = labels.get(&("05".to_owned(), center_code.to_owned()));
        let Some(center_name) = center_name else {
            continue;
        };
        let Some(rubric_name) =
            labels.get(&(selection.table.to_owned(), account_data.rubric.clone()))
        else {
            continue;
        };
        let amount = if row[amount_column].trim().is_empty() {
            0
        } else {
            cents(row[amount_column].trim()).map_err(|error| {
                format!("CTCOMD row {row_number} has invalid {amount_name}: {error}")
            })?
        };
        let side_value = row[side].trim().to_owned();
        let amount = if side_value == "H" {
            amount
                .checked_neg()
                .ok_or_else(|| format!("CTCOMD row {row_number} amount overflow"))?
        } else {
            amount
        };
        details.push(Detail {
            center: center_code.to_owned(),
            center_name: center_name.clone(),
            rubric: account_data.rubric.clone(),
            rubric_name: rubric_name.clone(),
            account: account_code.to_owned(),
            account_name: account_data.name.clone(),
            subjournal: row[subjournal].trim().to_owned(),
            voucher: row[voucher].trim().to_owned(),
            document_type: row[document_type].trim().to_owned(),
            document_number: row[document_number].trim().to_owned(),
            date: document_date,
            glosa: row[glosa].trim().to_owned(),
            side: side_value,
            amount,
        });
    }

    details.sort_by(|left, right| {
        let (left_primary, left_secondary, right_primary, right_secondary) =
            match selection.grouping {
                Grouping::Center => (&left.center, &left.rubric, &right.center, &right.rubric),
                Grouping::Rubric => (&left.rubric, &left.center, &right.rubric, &right.center),
            };
        left_primary
            .cmp(right_primary)
            .then_with(|| left_secondary.cmp(right_secondary))
            .then_with(|| left.account.cmp(&right.account))
    });
    Ok(details)
}

fn normalize_date(value: &str) -> Result<String, Box<dyn Error>> {
    let value = value.trim();
    let bytes = value.as_bytes();
    let iso_date = if bytes.len() >= 10
        && bytes[4] == b'-'
        && bytes[..4].iter().all(u8::is_ascii_digit)
        && bytes[5..7].iter().all(u8::is_ascii_digit)
        && bytes[8..10].iter().all(u8::is_ascii_digit)
    {
        value[..10].to_owned()
    } else if bytes.len() >= 8 && bytes[..8].iter().all(u8::is_ascii_digit) {
        format!("{}-{}-{}", &value[..4], &value[4..6], &value[6..8])
    } else {
        return Err("expected YYYY-MM-DD or YYYYMMDD".into());
    };
    if !comprobantes::valid_date(&iso_date) {
        return Err("invalid calendar date".into());
    }
    Ok(iso_date)
}

fn write_workpaper(
    out: impl Write,
    selection: &Selection<'_>,
    mut details: Vec<Detail>,
) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::WriterBuilder::new().from_writer(out);
    writer.write_record(HEADERS)?;
    let mut metadata = blank_row("meta");
    metadata[2] = selection.start.to_owned();
    metadata[3] = selection.end.to_owned();
    metadata[4] = selection.center_from.to_owned();
    metadata[5] = selection.center_to.to_owned();
    metadata[6] = selection.currency.to_owned();
    metadata[7] = selection.table.to_owned();
    metadata[8] = selection.grouping.label().to_owned();
    writer.write_record(metadata)?;

    let mut primary_key: Option<(String, String)> = None;
    let mut secondary_key: Option<(String, String)> = None;
    let mut account_key: Option<(String, String)> = None;
    let (mut account_total, mut secondary_total, mut primary_total, mut grand_total) =
        (0_i128, 0_i128, 0_i128, 0_i128);

    for detail in details.drain(..) {
        let (primary, primary_name, secondary, secondary_name) = match selection.grouping {
            Grouping::Center => (
                detail.center.clone(),
                detail.center_name.clone(),
                detail.rubric.clone(),
                detail.rubric_name.clone(),
            ),
            Grouping::Rubric => (
                detail.rubric.clone(),
                detail.rubric_name.clone(),
                detail.center.clone(),
                detail.center_name.clone(),
            ),
        };

        if primary_key.as_ref() != Some(&(primary.clone(), primary_name.clone())) {
            if account_key.is_some() {
                write_total(&mut writer, "account_total", &account_key, account_total)?;
                account_key = None;
                account_total = 0;
            }
            if secondary_key.is_some() {
                write_total(
                    &mut writer,
                    "secondary_total",
                    &secondary_key,
                    secondary_total,
                )?;
                secondary_key = None;
                secondary_total = 0;
            }
            if primary_key.is_some() {
                write_total(&mut writer, "primary_total", &primary_key, primary_total)?;
            }
            primary_key = Some((primary.clone(), primary_name.clone()));
            primary_total = 0;
            writer.write_record(label_row("primary", &primary, &primary_name, 9))?;
        }

        if secondary_key.as_ref() != Some(&(secondary.clone(), secondary_name.clone())) {
            if account_key.is_some() {
                write_total(&mut writer, "account_total", &account_key, account_total)?;
                account_key = None;
                account_total = 0;
            }
            if secondary_key.is_some() {
                write_total(
                    &mut writer,
                    "secondary_total",
                    &secondary_key,
                    secondary_total,
                )?;
            }
            secondary_key = Some((secondary.clone(), secondary_name.clone()));
            secondary_total = 0;
            writer.write_record(label_row("secondary", &secondary, &secondary_name, 11))?;
        }

        let new_account = (detail.account.clone(), detail.account_name.clone());
        if account_key.as_ref() != Some(&new_account) {
            if account_key.is_some() {
                write_total(&mut writer, "account_total", &account_key, account_total)?;
            }
            account_key = Some(new_account.clone());
            account_total = 0;
            writer.write_record(label_row("account", &new_account.0, &new_account.1, 13))?;
        }

        let amount = detail.amount;
        account_total = add(account_total, amount, "account total")?;
        secondary_total = add(secondary_total, amount, "secondary total")?;
        primary_total = add(primary_total, amount, "primary total")?;
        grand_total = add(grand_total, amount, "general total")?;
        writer.write_record(detail_row(
            &detail,
            &primary,
            &primary_name,
            &secondary,
            &secondary_name,
        ))?;
    }

    if account_key.is_some() {
        write_total(&mut writer, "account_total", &account_key, account_total)?;
    }
    if secondary_key.is_some() {
        write_total(
            &mut writer,
            "secondary_total",
            &secondary_key,
            secondary_total,
        )?;
    }
    if primary_key.is_some() {
        write_total(&mut writer, "primary_total", &primary_key, primary_total)?;
    }
    let mut total = blank_row("grand_total");
    total[22] = money(grand_total);
    writer.write_record(total)?;
    writer.flush()?;
    Ok(())
}

fn add(current: i128, amount: i128, label: &str) -> Result<i128, Box<dyn Error>> {
    current
        .checked_add(amount)
        .ok_or_else(|| format!("{label} overflow").into())
}

fn blank_row(kind: &str) -> Vec<String> {
    let mut row = vec![String::new(); HEADERS.len()];
    row[0] = kind.to_owned();
    row[1] = "partial".to_owned();
    row
}

fn label_row(kind: &str, code: &str, name: &str, code_column: usize) -> Vec<String> {
    let mut row = blank_row(kind);
    row[code_column] = code.to_owned();
    row[code_column + 1] = name.to_owned();
    row
}

fn write_total<W: Write>(
    writer: &mut csv::Writer<W>,
    kind: &str,
    key: &Option<(String, String)>,
    amount: i128,
) -> Result<(), Box<dyn Error>> {
    let Some((code, name)) = key else {
        return Ok(());
    };
    let column = match kind {
        "account_total" => 13,
        "secondary_total" => 11,
        "primary_total" => 9,
        _ => return Err("invalid CTCOST90 total row type".into()),
    };
    let mut row = label_row(kind, code, name, column);
    row[22] = money(amount);
    writer.write_record(row)?;
    Ok(())
}

fn detail_row(
    detail: &Detail,
    primary: &str,
    primary_name: &str,
    secondary: &str,
    secondary_name: &str,
) -> Vec<String> {
    let mut row = blank_row("detail");
    row[9] = primary.to_owned();
    row[10] = primary_name.to_owned();
    row[11] = secondary.to_owned();
    row[12] = secondary_name.to_owned();
    row[13] = detail.account.clone();
    row[14] = detail.account_name.clone();
    row[15] = detail.subjournal.clone();
    row[16] = detail.voucher.clone();
    row[17] = detail.document_type.clone();
    row[18] = detail.document_number.clone();
    row[19] = detail.date.clone();
    row[20] = detail.glosa.clone();
    row[21] = detail.side.clone();
    row[22] = money(detail.amount);
    row
}
