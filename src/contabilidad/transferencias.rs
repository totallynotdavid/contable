use crate::{
    contabilidad::{centros_costo, comprobantes, importes::money, plan_de_cuentas},
    vouchers::column,
};
use std::{
    collections::{HashMap, HashSet},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

const BASE_HEADERS: [&str; 4] = ["cost_center", "debit_account", "credit_account", "factor"];
const HEADERS: [&str; 5] = [
    "cost_center",
    "debit_account",
    "credit_account",
    "factor",
    "legacy_tt_cosdis",
];

#[derive(Clone)]
struct Transferencia {
    cost_center: String,
    debit_account: String,
    credit_account: String,
    factor: u8,
    legacy_tt_cosdis: String,
}

pub(crate) struct TransferenciaEquivalenceUpdate {
    pub(crate) line: usize,
    pub(crate) record_key: String,
    pub(crate) field: String,
    pub(crate) source_account: String,
    pub(crate) target_account: String,
}

fn parse(data: &[u8]) -> Result<Vec<Transferencia>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let has_legacy_tt_cosdis = if headers.iter().eq(BASE_HEADERS) {
        false
    } else if headers.iter().eq(HEADERS) {
        true
    } else {
        return Err(
            "transfer table CSV columns must be cost_center,debit_account,credit_account,factor[,legacy_tt_cosdis]"
                .into(),
        );
    };
    let columns: Vec<_> = BASE_HEADERS
        .iter()
        .map(|header| column(&headers, header))
        .collect::<Result<_, _>>()?;
    let legacy_tt_cosdis = has_legacy_tt_cosdis.then(|| column(&headers, "legacy_tt_cosdis"));
    let legacy_tt_cosdis = legacy_tt_cosdis.transpose()?;
    let mut rows = Vec::new();
    for (index, record) in reader.records().enumerate() {
        let record = record?;
        let row = Transferencia {
            cost_center: record[columns[0]].to_owned(),
            debit_account: record[columns[1]].to_owned(),
            credit_account: record[columns[2]].to_owned(),
            factor: parse_factor(&record[columns[3]], index + 2)?,
            legacy_tt_cosdis: legacy_tt_cosdis
                .map(|column| record[column].to_owned())
                .unwrap_or_default(),
        };
        validate_row(&row, index + 2)?;
        rows.push(row);
    }
    Ok(rows)
}

pub(crate) fn validate_template(data: &[u8]) -> Result<(), Box<dyn Error>> {
    parse(data).map(|_| ())
}

pub fn importar(input: &Path, out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(input)?;
    let headers = reader.headers()?.clone();
    let deleted = column(&headers, "_deleted")?;
    let cost_center = column(&headers, "TT_CENCOS")?;
    let debit_account = column(&headers, "TT_CTACAR")?;
    let credit_account = column(&headers, "TT_CTAABO")?;
    let factor = column(&headers, "TT_FACTOR")?;
    let legacy_tt_cosdis = headers.iter().position(|header| header == "TT_COSDIS");
    if headers
        .iter()
        .filter(|header| *header == "TT_COSDIS")
        .count()
        > 1
    {
        return Err("expected at most one column TT_COSDIS".into());
    }
    let mut rows = Vec::new();
    for (index, record) in reader.records().enumerate() {
        let record = record?;
        let row_number = index + 2;
        match &record[deleted] {
            "false" => {}
            "true" => continue,
            _ => return Err(format!("row {row_number}: _deleted must be true or false").into()),
        }
        let row = Transferencia {
            cost_center: record[cost_center].to_owned(),
            debit_account: record[debit_account].to_owned(),
            credit_account: record[credit_account].to_owned(),
            factor: parse_factor(&record[factor], row_number)?,
            legacy_tt_cosdis: legacy_tt_cosdis
                .map(|column| record[column].to_owned())
                .unwrap_or_default(),
        };
        validate_row(&row, row_number)?;
        rows.push(row);
    }
    write(rows, out)
}

pub(crate) fn aplicar_equivalencias(
    path: &Path,
    updates: &[TransferenciaEquivalenceUpdate],
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut rows = read(path)?;
    for update in updates {
        let index = row_index(&update.record_key, rows.len())?;
        let (current, target, prefix) = match update.field.as_str() {
            "debit_account" => (&rows[index].debit_account, &update.target_account, "9"),
            "credit_account" => (&rows[index].credit_account, &update.target_account, "79"),
            field => {
                return Err(format!(
                    "row {}: unsupported transfer account field {field}",
                    update.line
                )
                .into());
            }
        };
        if current != &update.source_account {
            return Err(format!(
                "row {}: source_account does not match transfer row {} {}",
                update.line, update.record_key, update.field
            )
            .into());
        }
        if !target.starts_with(prefix) {
            let element = if prefix == "9" {
                "element 9"
            } else {
                "account 79"
            };
            return Err(format!(
                "row {}: target account {} for {} must belong to {element}",
                update.line, target, update.field
            )
            .into());
        }
        match update.field.as_str() {
            "debit_account" => rows[index].debit_account = target.clone(),
            "credit_account" => rows[index].credit_account = target.clone(),
            _ => unreachable!(),
        }
    }
    for (index, row) in rows.iter().enumerate() {
        validate_row(row, index + 2)?;
    }
    write(rows, out)
}

fn parse_factor(value: &str, row: usize) -> Result<u8, Box<dyn Error>> {
    let factor = value
        .parse::<u8>()
        .map_err(|_| format!("row {row}: factor must be an integer from 0 to 100"))?;
    if factor > 100 {
        return Err(format!("row {row}: factor must be an integer from 0 to 100").into());
    }
    Ok(factor)
}

fn validate_row(row: &Transferencia, index: usize) -> Result<(), Box<dyn Error>> {
    for (field, value) in [
        ("cost center", &row.cost_center),
        ("debit account", &row.debit_account),
        ("credit account", &row.credit_account),
    ] {
        if value.is_empty() {
            return Err(format!("row {index}: {field} is required").into());
        }
    }
    Ok(())
}

fn validate_references(
    rows: &[Transferencia],
    centers: &[u8],
    accounts: &[u8],
    first_row_number: usize,
) -> Result<(), Box<dyn Error>> {
    let centers = centros_costo::load_centers(centers)?;
    let accounts = plan_de_cuentas::load_account_settings(accounts)?;
    for (index, row) in rows.iter().enumerate() {
        let row_number = index + first_row_number;
        if !centers.contains_key(&row.cost_center) {
            return Err(
                format!("row {row_number}: unknown cost center {}", row.cost_center).into(),
            );
        }
        if !row.legacy_tt_cosdis.is_empty() && !centers.contains_key(&row.legacy_tt_cosdis) {
            return Err(format!(
                "row {row_number}: unknown distribution cost center {}",
                row.legacy_tt_cosdis
            )
            .into());
        }
        validate_account(&accounts, &row.debit_account, "debit", "9", row_number)?;
        validate_account(&accounts, &row.credit_account, "credit", "79", row_number)?;
    }
    Ok(())
}

fn validate_account(
    accounts: &std::collections::HashMap<String, plan_de_cuentas::AccountSettings>,
    code: &str,
    side: &str,
    prefix: &str,
    row: usize,
) -> Result<(), Box<dyn Error>> {
    if code.is_empty() || code.len() > 8 || !code.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(
            format!("row {row}: {side} account code must contain one to eight digits").into(),
        );
    }
    let account = accounts
        .get(code)
        .ok_or_else(|| format!("row {row}: unknown {side} account {code}"))?;
    if account.kind == crate::contabilidad::plan_de_cuentas::TipoCuenta::X {
        return Err(format!("row {row}: {side} account {code} is a title account").into());
    }
    if !code.starts_with(prefix) {
        let element = if prefix == "9" {
            "element 9"
        } else {
            "account 79"
        };
        return Err(format!("row {row}: {side} account {code} must belong to {element}").into());
    }
    Ok(())
}

fn read(path: &Path) -> Result<Vec<Transferencia>, Box<dyn Error>> {
    parse(&fs::read(path)?)
}

fn read_and_validate(
    path: &Path,
    centers: &Path,
    accounts: &Path,
) -> Result<Vec<Transferencia>, Box<dyn Error>> {
    let rows = read(path)?;
    validate_references(&rows, &fs::read(centers)?, &fs::read(accounts)?, 2)?;
    Ok(rows)
}

pub fn consultar(
    path: &Path,
    centers: &Path,
    accounts: &Path,
    query: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let rows = read_and_validate(path, centers, accounts)?;
    let query = query.to_lowercase();
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record([
        "row",
        "cost_center",
        "debit_account",
        "credit_account",
        "factor",
        "legacy_tt_cosdis",
    ])?;
    for (index, row) in rows.iter().enumerate() {
        if query.is_empty()
            || row.cost_center.to_lowercase().contains(&query)
            || row.debit_account.to_lowercase().contains(&query)
            || row.credit_account.to_lowercase().contains(&query)
            || row.factor.to_string().contains(&query)
            || row.legacy_tt_cosdis.to_lowercase().contains(&query)
        {
            writer.write_record([
                (index + 1).to_string(),
                row.cost_center.clone(),
                row.debit_account.clone(),
                row.credit_account.clone(),
                row.factor.to_string(),
                row.legacy_tt_cosdis.clone(),
            ])?;
        }
    }
    writer.flush()?;
    Ok(())
}

pub fn agregar(
    path: &Path,
    centers: &Path,
    accounts: &Path,
    cost_center: &str,
    debit_account: &str,
    credit_account: &str,
    factor: &str,
    legacy_tt_cosdis: Option<&str>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut rows = read_and_validate(path, centers, accounts)?;
    let row_number = rows.len() + 2;
    let row = new_row(
        cost_center,
        debit_account,
        credit_account,
        factor,
        legacy_tt_cosdis
            .map(optional_distribution_center)
            .unwrap_or_default(),
        row_number,
    )?;
    validate_references(
        &[row.clone()],
        &fs::read(centers)?,
        &fs::read(accounts)?,
        row_number,
    )?;
    rows.push(row);
    write(rows, out)
}

pub fn modificar(
    path: &Path,
    centers: &Path,
    accounts: &Path,
    row_number: &str,
    cost_center: &str,
    debit_account: &str,
    credit_account: &str,
    factor: &str,
    legacy_tt_cosdis: Option<&str>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut rows = read_and_validate(path, centers, accounts)?;
    let index = row_index(row_number, rows.len())?;
    let row = new_row(
        cost_center,
        debit_account,
        credit_account,
        factor,
        legacy_tt_cosdis
            .map(optional_distribution_center)
            .unwrap_or_else(|| rows[index].legacy_tt_cosdis.clone()),
        index + 2,
    )?;
    validate_references(
        &[row.clone()],
        &fs::read(centers)?,
        &fs::read(accounts)?,
        index + 2,
    )?;
    rows[index] = row;
    write(rows, out)
}

fn optional_distribution_center(value: &str) -> String {
    if value == "-" {
        String::new()
    } else {
        value.to_owned()
    }
}

pub fn eliminar(path: &Path, row_number: &str, out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut rows = read(path)?;
    let index = row_index(row_number, rows.len())?;
    rows.remove(index);
    write(rows, out)
}

pub(crate) fn uses_center(path: &Path, cost_center: &str) -> Result<bool, Box<dyn Error>> {
    Ok(read(path)?.iter().any(|row| row.cost_center == cost_center))
}

pub(crate) fn posting_rows(
    headers: &csv::StringRecord,
    source_rows: &[csv::StringRecord],
    prior_generated_rows: &[csv::StringRecord],
    transfer_data: &[u8],
    cost_center_data: Option<&[u8]>,
    account_data: &[u8],
    distribution_enabled: bool,
) -> Result<Vec<csv::StringRecord>, Box<dyn Error>> {
    let centers = cost_center_data.ok_or("cost-center transfers require a cost-center catalog")?;
    let transfers = parse(transfer_data)?;
    validate_references(&transfers, centers, account_data, 2)?;
    let account = column(headers, "account")?;
    let side = column(headers, "side")?;
    let amounts = comprobantes::JournalAmounts::from_headers(headers)?;
    let subjournal = column(headers, "subjournal")?;
    let voucher = column(headers, "voucher")?;
    let center = column(headers, "cost_center")?;
    let sequence = column(headers, "sequence")?;
    let origin = column(headers, comprobantes::AUTOMATIC_ORIGIN_COLUMN)?;
    let te_amount_column = headers.iter().position(|header| header == "te_amount");
    let mut by_center = HashMap::<&str, Vec<&Transferencia>>::new();
    for transfer in &transfers {
        by_center
            .entry(&transfer.cost_center)
            .or_default()
            .push(transfer);
    }
    let mut occupied = HashMap::<(String, String), HashSet<String>>::new();
    let mut next = HashMap::<(String, String), u64>::new();
    for row in source_rows.iter().chain(prior_generated_rows) {
        let key = (row[subjournal].to_owned(), row[voucher].to_owned());
        let slots = occupied.entry(key.clone()).or_default();
        slots.insert(row[sequence].to_owned());
        if let Ok(value) = row[sequence].parse::<u64>() {
            slots.insert(value.to_string());
        }
        if &row[origin] == comprobantes::FIXED_DESTINATION_ORIGIN {
            if let Ok(value) = row[sequence].parse::<u64>() {
                let after = value.checked_add(1).ok_or("automatic sequence overflow")?;
                next.entry(key)
                    .and_modify(|current| *current = (*current).max(after))
                    .or_insert(after);
            }
        }
    }

    let mut generated = Vec::new();
    for (row_index, source) in source_rows.iter().enumerate() {
        let source_account = &source[account];
        let source_subjournal = &source[subjournal];
        let cost_center = &source[center];
        if !source[origin].is_empty()
            || !source_account.starts_with('6')
            || source_subjournal.starts_with('9')
            || cost_center.is_empty()
        {
            continue;
        }
        let Some(configurations) = by_center.get(cost_center) else {
            continue;
        };
        let (source_mn, source_us) = amounts
            .both(source, row_index + 2)
            .map_err(|error| format!("journal row {}: {error}", row_index + 2))?;
        let source_te = match te_amount_column {
            Some(column) if !source[column].is_empty() => {
                amounts.te_amount_if_present(source, row_index + 2)?
            }
            _ => None,
        };
        let scaled_sides = match source[side].as_ref() {
            "D" => ("D", "H"),
            "H" => ("H", "D"),
            "+" => ("+", "-"),
            "-" => ("-", "+"),
            _ => return Err(format!("journal row {} has an invalid side", row_index + 2).into()),
        };
        let key = (source[subjournal].to_owned(), source[voucher].to_owned());
        for configuration in configurations {
            let transfer_mn = scale_transfer_amount(source_mn, configuration.factor)?;
            let transfer_us = scale_transfer_amount(source_us, configuration.factor)?;
            let transfer_te = source_te
                .map(|amount| scale_transfer_amount(amount, configuration.factor))
                .transpose()?;
            let sequence_value = next
                .entry(key.clone())
                .or_insert(comprobantes::AUTOMATIC_SEQUENCE_START);
            let credit_sequence = sequence_value
                .checked_add(1)
                .ok_or("automatic sequence overflow")?;
            if credit_sequence > 9999 {
                return Err(
                    "cost-center transfers exceed the automatic sequence range 8000–9999".into(),
                );
            }
            let slots = occupied.entry(key.clone()).or_default();
            if [*sequence_value, credit_sequence]
                .into_iter()
                .any(|value| slots.contains(&value.to_string()))
            {
                return Err(format!(
                    "cost-center transfer sequence {}–{} collides in voucher {}/{}",
                    *sequence_value, credit_sequence, key.0, key.1
                )
                .into());
            }
            let mut debit_fields: Vec<_> = source.iter().map(str::to_owned).collect();
            debit_fields[account] = configuration.debit_account.clone();
            debit_fields[side] = scaled_sides.0.to_owned();
            amounts.write_both(&mut debit_fields, (transfer_mn, transfer_us))?;
            if let (Some(column), Some(amount)) = (te_amount_column, transfer_te) {
                debit_fields[column] = money(amount);
            }
            if distribution_enabled && !configuration.legacy_tt_cosdis.trim().is_empty() {
                debit_fields[center] = configuration.legacy_tt_cosdis.clone();
            }
            debit_fields[sequence] = sequence_value.to_string();
            debit_fields[origin] = comprobantes::COST_CENTER_TRANSFER_ORIGIN.to_owned();
            let mut credit_fields: Vec<_> = source.iter().map(str::to_owned).collect();
            credit_fields[account] = configuration.credit_account.clone();
            credit_fields[side] = scaled_sides.1.to_owned();
            amounts.write_both(&mut credit_fields, (transfer_mn, transfer_us))?;
            if let (Some(column), Some(amount)) = (te_amount_column, transfer_te) {
                credit_fields[column] = money(amount);
            }
            if distribution_enabled && !configuration.legacy_tt_cosdis.trim().is_empty() {
                credit_fields[center] = configuration.legacy_tt_cosdis.clone();
            }
            credit_fields[sequence] = credit_sequence.to_string();
            credit_fields[origin] = comprobantes::COST_CENTER_TRANSFER_ORIGIN.to_owned();
            slots.insert(sequence_value.to_string());
            slots.insert(credit_sequence.to_string());
            *sequence_value = credit_sequence + 1;
            generated.push(csv::StringRecord::from(debit_fields));
            generated.push(csv::StringRecord::from(credit_fields));
        }
    }
    Ok(generated)
}

fn scale_transfer_amount(amount: i128, factor: u8) -> Result<i128, Box<dyn Error>> {
    let scaled = amount
        .checked_mul(i128::from(factor))
        .ok_or("cost-center transfer amount overflow")?;
    let quotient = scaled / 100;
    let remainder = scaled % 100;
    match remainder {
        50.. => quotient
            .checked_add(1)
            .ok_or_else(|| "cost-center transfer amount overflow".into()),
        -99..=-50 => quotient
            .checked_sub(1)
            .ok_or_else(|| "cost-center transfer amount overflow".into()),
        _ => Ok(quotient),
    }
}

fn new_row(
    cost_center: &str,
    debit_account: &str,
    credit_account: &str,
    factor: &str,
    legacy_tt_cosdis: String,
    row_number: usize,
) -> Result<Transferencia, Box<dyn Error>> {
    let row = Transferencia {
        cost_center: cost_center.to_owned(),
        debit_account: debit_account.to_owned(),
        credit_account: credit_account.to_owned(),
        factor: parse_factor(factor, row_number)?,
        legacy_tt_cosdis,
    };
    validate_row(&row, row_number)?;
    Ok(row)
}

fn row_index(row_number: &str, row_count: usize) -> Result<usize, Box<dyn Error>> {
    let row = row_number
        .parse::<usize>()
        .map_err(|_| "row number must be a positive integer")?;
    if row == 0 || row > row_count {
        return Err("row number is out of range".into());
    }
    Ok(row - 1)
}

fn write(rows: Vec<Transferencia>, out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    let include_legacy_tt_cosdis = rows.iter().any(|row| !row.legacy_tt_cosdis.is_empty());
    if include_legacy_tt_cosdis {
        writer.write_record(HEADERS)?;
    } else {
        writer.write_record(BASE_HEADERS)?;
    }
    for row in rows {
        let mut fields = vec![
            row.cost_center,
            row.debit_account,
            row.credit_account,
            row.factor.to_string(),
        ];
        if include_legacy_tt_cosdis {
            fields.push(row.legacy_tt_cosdis);
        }
        writer.write_record(fields)?;
    }
    writer.flush()?;
    Ok(())
}
