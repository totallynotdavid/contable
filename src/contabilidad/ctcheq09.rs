use crate::{
    contabilidad::comprobantes::valid_date,
    contabilidad::importes::{cents, money},
    vouchers::{column, deleted},
};
use csv::{ReaderBuilder, StringRecord, Writer};
use std::{
    collections::{BTreeMap, HashSet},
    error::Error,
    io::Write,
    path::Path,
};

const ANNEX_HEADERS: [&str; 7] = [
    "type",
    "code",
    "name",
    "reference",
    "ruc",
    "currency",
    "status",
];
const HEADERS: [&str; 20] = [
    "record_type",
    "annex_type",
    "annex_code",
    "annex_name",
    "cheque_date",
    "cheque_number",
    "subjournal",
    "voucher",
    "payee_name",
    "concept",
    "amount_us",
    "amount_mn",
    "cheque_count",
    "filter_date_start",
    "filter_date_end",
    "filter_annex_start_type",
    "filter_annex_start_code",
    "filter_annex_end_type",
    "filter_annex_end_code",
    "filter_state_excluded",
];

type AnnexKey = (String, String);

struct Cheque {
    source_row: usize,
    date: String,
    number: String,
    subjournal: String,
    voucher: String,
    payee_name: String,
    concept: String,
    amount: i128,
    currency: String,
}

fn validate_headers(headers: &StringRecord, label: &str) -> Result<(), Box<dyn Error>> {
    let mut seen = HashSet::new();
    if headers
        .iter()
        .any(|header| header.is_empty() || !seen.insert(header))
    {
        return Err(format!("{label} has empty or duplicate columns").into());
    }
    Ok(())
}

fn read_annexes(path: &Path) -> Result<BTreeMap<AnnexKey, String>, Box<dyn Error>> {
    let mut reader = ReaderBuilder::new().flexible(true).from_path(path)?;
    let headers = reader.headers()?.clone();
    validate_headers(&headers, "annex CSV")?;
    if headers.len() < ANNEX_HEADERS.len()
        || headers.iter().take(ANNEX_HEADERS.len()).ne(ANNEX_HEADERS)
    {
        return Err(format!(
            "annex CSV columns must begin with {}",
            ANNEX_HEADERS.join(",")
        )
        .into());
    }
    if headers
        .iter()
        .skip(ANNEX_HEADERS.len())
        .any(|header| !header.starts_with("legacy_"))
    {
        return Err("extra annex columns must use the legacy_ prefix".into());
    }

    let mut annexes = BTreeMap::new();
    for (index, result) in reader.records().enumerate() {
        let row = result?;
        let row_number = index + 2;
        if row.len() != headers.len() {
            return Err(format!(
                "row {row_number}: expected {} annex fields, found {}",
                headers.len(),
                row.len()
            )
            .into());
        }
        let key = (row[0].trim().to_owned(), row[1].trim().to_owned());
        if key.1.is_empty() {
            return Err(format!("row {row_number}: annex code is empty").into());
        }
        if annexes
            .insert(key.clone(), row[2].trim_end().to_owned())
            .is_some()
        {
            return Err(format!("row {row_number}: duplicate annex {}/{}", key.0, key.1).into());
        }
    }
    Ok(annexes)
}

fn annex_range(
    annexes: &BTreeMap<AnnexKey, String>,
    start_type: &str,
    start_code: &str,
    end_type: &str,
    end_code: &str,
) -> Result<Vec<(AnnexKey, String)>, Box<dyn Error>> {
    let start = (start_type.to_owned(), start_code.to_owned());
    let end = (end_type.to_owned(), end_code.to_owned());
    if !annexes.contains_key(&start) {
        return Err(format!("unknown starting annex {}/{}", start.0, start.1).into());
    }
    if !annexes.contains_key(&end) {
        return Err(format!("unknown ending annex {}/{}", end.0, end.1).into());
    }
    if start > end {
        return Err("annex start must not be after annex end".into());
    }
    Ok(annexes
        .range(start..=end)
        .map(|(key, name)| (key.clone(), name.clone()))
        .collect())
}

fn read_cheques(
    path: &Path,
    annexes: &[(AnnexKey, String)],
    date_start: &str,
    date_end: &str,
) -> Result<BTreeMap<AnnexKey, Vec<Cheque>>, Box<dyn Error>> {
    let mut reader = ReaderBuilder::new().flexible(true).from_path(path)?;
    let headers = reader.headers()?.clone();
    validate_headers(&headers, "cheque CSV")?;
    let deleted_column = column(&headers, "_deleted")?;
    let date_column = column(&headers, "CH_DFECCHE")?;
    let number_column = column(&headers, "CH_CNUMCHE")?;
    let subjournal_column = column(&headers, "CH_CSUBDIA")?;
    let voucher_column = column(&headers, "CH_CNUMCOM")?;
    let payee_column = column(&headers, "CH_CNOMCHE")?;
    let concept_column = column(&headers, "CH_CCONCEP")?;
    let amount_column = column(&headers, "CH_NIMPOCH")?;
    let currency_column = column(&headers, "CH_CCODMON")?;
    let annex_type_column = column(&headers, "CH_CVANEXO")?;
    let annex_code_column = column(&headers, "CH_CCODIGO")?;
    let state_column = column(&headers, "CH_CESTADO")?;
    let selected: BTreeMap<_, _> = annexes
        .iter()
        .map(|(key, name)| (key.clone(), name.as_str()))
        .collect();
    let mut cheques: BTreeMap<AnnexKey, Vec<Cheque>> = BTreeMap::new();

    for (index, result) in reader.records().enumerate() {
        let row = result?;
        let row_number = index + 2;
        if row.len() != headers.len() {
            return Err(format!(
                "row {row_number}: expected {} cheque fields, found {}",
                headers.len(),
                row.len()
            )
            .into());
        }
        if deleted(&row[deleted_column])? {
            continue;
        }
        let key = (
            row[annex_type_column].trim().to_owned(),
            row[annex_code_column].trim().to_owned(),
        );
        if !selected.contains_key(&key) {
            continue;
        }
        let raw_date = row[date_column].trim();
        if raw_date.is_empty() {
            continue;
        }
        let date = normalize_date(raw_date, row_number)?;
        if date.as_str() < date_start || date.as_str() > date_end {
            continue;
        }
        // CH_CESTADO is one character, so the recovered InStr("EA", status)
        // condition checks whether it is E or A.
        if matches!(
            row[state_column].trim().to_ascii_uppercase().as_str(),
            "E" | "A"
        ) {
            continue;
        }

        let currency = row[currency_column].trim().to_owned();
        if !matches!(currency.as_str(), "MN" | "US") {
            return Err(format!("row {row_number}: invalid cheque currency {currency}").into());
        }
        let amount =
            cents(&row[amount_column]).map_err(|error| format!("row {row_number}: {error}"))?;
        cheques.entry(key).or_default().push(Cheque {
            source_row: row_number,
            date,
            number: row[number_column].trim().to_owned(),
            subjournal: row[subjournal_column].trim().to_owned(),
            voucher: row[voucher_column].trim().to_owned(),
            payee_name: row[payee_column].trim_end().to_owned(),
            concept: row[concept_column].trim_end().to_owned(),
            amount,
            currency,
        });
    }
    Ok(cheques)
}

fn normalize_date(value: &str, row: usize) -> Result<String, Box<dyn Error>> {
    let date = if value.len() == 8 && value.bytes().all(|byte| byte.is_ascii_digit()) {
        format!("{}-{}-{}", &value[..4], &value[4..6], &value[6..8])
    } else {
        value.to_owned()
    };
    if !valid_date(&date) {
        return Err(format!("row {row}: invalid cheque date {value}").into());
    }
    Ok(date)
}

fn add_amount(total: &mut i128, amount: i128, label: &str) -> Result<(), Box<dyn Error>> {
    *total = total
        .checked_add(amount)
        .ok_or_else(|| format!("{label} overflow"))?;
    Ok(())
}

fn blank_record(kind: &str) -> Vec<String> {
    let mut row = vec![String::new(); HEADERS.len()];
    row[0] = kind.to_owned();
    row
}

fn write_criteria(
    writer: &mut Writer<impl Write>,
    date_start: &str,
    date_end: &str,
    start_type: &str,
    start_code: &str,
    end_type: &str,
    end_code: &str,
) -> Result<(), Box<dyn Error>> {
    let mut row = blank_record("criteria");
    row[13] = date_start.to_owned();
    row[14] = date_end.to_owned();
    row[15] = start_type.to_owned();
    row[16] = start_code.to_owned();
    row[17] = end_type.to_owned();
    row[18] = end_code.to_owned();
    row[19] = "EA".to_owned();
    writer.write_record(row)?;
    Ok(())
}

fn write_total(
    writer: &mut Writer<impl Write>,
    kind: &str,
    key_and_name: Option<(&AnnexKey, &str)>,
    amount_us: i128,
    amount_mn: i128,
    count: usize,
) -> Result<(), Box<dyn Error>> {
    let mut row = blank_record(kind);
    if let Some((key, name)) = key_and_name {
        row[1] = key.0.clone();
        row[2] = key.1.clone();
        row[3] = name.to_owned();
    }
    row[10] = money(amount_us);
    row[11] = money(amount_mn);
    row[12] = count.to_string();
    writer.write_record(row)?;
    Ok(())
}

fn write_cheque(
    writer: &mut Writer<impl Write>,
    key: &AnnexKey,
    name: &str,
    cheque: &Cheque,
) -> Result<(), Box<dyn Error>> {
    let mut row = blank_record("cheque");
    row[1] = key.0.clone();
    row[2] = key.1.clone();
    row[3] = name.to_owned();
    row[4] = cheque.date.clone();
    row[5] = cheque.number.clone();
    row[6] = cheque.subjournal.clone();
    row[7] = cheque.voucher.clone();
    row[8] = cheque.payee_name.clone();
    row[9] = cheque.concept.clone();
    if cheque.currency == "US" {
        row[10] = money(cheque.amount);
        row[11] = money(0);
    } else {
        row[10] = money(0);
        row[11] = money(cheque.amount);
    }
    writer.write_record(row)?;
    Ok(())
}

pub fn emit(
    cheques_path: &Path,
    annexes_path: &Path,
    date_start: &str,
    date_end: &str,
    annex_type_start: &str,
    annex_code_start: &str,
    annex_type_end: &str,
    annex_code_end: &str,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    if !valid_date(date_start) || !valid_date(date_end) {
        return Err("date range must use valid YYYY-MM-DD dates".into());
    }
    if date_start > date_end {
        return Err("date start must not be after date end".into());
    }

    let annexes = read_annexes(annexes_path)?;
    let selected_annexes = annex_range(
        &annexes,
        annex_type_start,
        annex_code_start,
        annex_type_end,
        annex_code_end,
    )?;
    let cheques = read_cheques(cheques_path, &selected_annexes, date_start, date_end)?;

    let mut writer = Writer::from_writer(Vec::new());
    writer.write_record(HEADERS)?;
    write_criteria(
        &mut writer,
        date_start,
        date_end,
        annex_type_start,
        annex_code_start,
        annex_type_end,
        annex_code_end,
    )?;

    let mut grand_us = 0;
    let mut grand_mn = 0;
    let mut grand_count = 0;
    for (key, name) in &selected_annexes {
        let Some(rows) = cheques.get(key) else {
            continue;
        };
        let mut rows = rows.iter().collect::<Vec<_>>();
        rows.sort_by(|left, right| {
            left.date
                .cmp(&right.date)
                .then_with(|| left.number.cmp(&right.number))
                .then_with(|| left.source_row.cmp(&right.source_row))
        });
        let mut amount_us = 0;
        let mut amount_mn = 0;
        for cheque in rows {
            write_cheque(&mut writer, key, name, cheque)?;
            let total = if cheque.currency == "US" {
                &mut amount_us
            } else {
                &mut amount_mn
            };
            add_amount(total, cheque.amount, "annex total")?;
            grand_count += 1;
        }
        let count = cheques[key].len();
        add_amount(&mut grand_us, amount_us, "grand total")?;
        add_amount(&mut grand_mn, amount_mn, "grand total")?;
        write_total(
            &mut writer,
            "annex_total",
            Some((key, name)),
            amount_us,
            amount_mn,
            count,
        )?;
    }
    write_total(
        &mut writer,
        "grand_total",
        None,
        grand_us,
        grand_mn,
        grand_count,
    )?;
    writer.flush()?;
    out.write_all(&writer.into_inner()?)?;
    Ok(())
}
