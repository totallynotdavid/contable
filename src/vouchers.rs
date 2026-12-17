use std::{
    collections::{BTreeMap, HashSet},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

use crate::contabilidad::{
    importes::{cents, money},
    lado_asiento::LadoAsiento,
};

type Group = (String, String, String);

pub fn check(details: &Path, accounts: &Path, out: impl Write) -> Result<bool, Box<dyn Error>> {
    let details = fs::read(details)?;
    let accounts = fs::read(accounts)?;
    check_bytes(&details, &accounts, out)
}

pub fn check_bytes(
    details: &[u8],
    accounts: &[u8],
    out: impl Write,
) -> Result<bool, Box<dyn Error>> {
    let mut account_reader = csv::Reader::from_reader(accounts);
    let ah = account_reader.headers()?.clone();
    let account_code = column(&ah, "PCUENTA")?;
    let account_deleted = column(&ah, "_deleted")?;
    let mut codes = HashSet::new();
    for row in account_reader.records() {
        let row = row?;
        if deleted(&row[account_deleted])? {
            continue;
        }
        let code = required(&row[account_code], "account code")?;
        if !codes.insert(code.to_owned()) {
            return Err(format!("duplicate account {code}").into());
        }
    }
    let mut reader = csv::Reader::from_reader(details);
    let h = reader.headers()?.clone();
    let sub = column(&h, "DSUBDIA")?;
    let voucher = column(&h, "DCOMPRO")?;
    let currency = column(&h, "DCODMON")?;
    let account = column(&h, "DCUENTA")?;
    let side = column(&h, "DDH")?;
    let amount = column(&h, "DIMPORT")?;
    let is_deleted = column(&h, "_deleted")?;
    let mut groups: BTreeMap<Group, (i128, i128)> = BTreeMap::new();
    for (i, row) in reader.records().enumerate() {
        let row = row?;
        if deleted(&row[is_deleted])? {
            continue;
        }
        let code = required(&row[account], "account")?;
        if !codes.contains(code) {
            return Err(format!("row {}: unknown account {code}", i + 2).into());
        }
        let key = (
            required(&row[sub], "subjournal")?.to_owned(),
            required(&row[voucher], "voucher")?.to_owned(),
            required(&row[currency], "currency")?.to_owned(),
        );
        let value = cents(&row[amount]).map_err(|e| format!("row {}: {e}", i + 2))?;
        let totals = groups.entry(key).or_default();
        let side = LadoAsiento::from_detail_code(&row[side])
            .ok_or_else(|| format!("row {}: invalid debit/credit side", i + 2))?;
        let total = side.total_mut(totals);
        *total = total.checked_add(value).ok_or("amount total overflow")?;
    }
    if groups.is_empty() {
        return Err("no active voucher lines".into());
    }
    let mut csv = csv::Writer::from_writer(out);
    csv.write_record([
        "subdiario",
        "comprobante",
        "moneda",
        "debe",
        "haber",
        "diferencia",
    ])?;
    let mut balanced = true;
    for ((sub, voucher, currency), (debit, credit)) in groups {
        let difference = debit
            .checked_sub(credit)
            .ok_or("amount difference overflow")?;
        balanced &= difference == 0;
        csv.write_record([
            sub,
            voucher,
            currency,
            money(debit),
            money(credit),
            money(difference),
        ])?;
    }
    csv.flush()?;
    Ok(balanced)
}

pub(crate) fn column(headers: &csv::StringRecord, name: &str) -> Result<usize, Box<dyn Error>> {
    let matches: Vec<_> = headers
        .iter()
        .enumerate()
        .filter(|(_, h)| *h == name)
        .collect();
    if matches.len() != 1 {
        return Err(format!("expected one column {name}").into());
    }
    Ok(matches[0].0)
}
fn required<'a>(value: &'a str, name: &str) -> Result<&'a str, Box<dyn Error>> {
    if value.is_empty() {
        Err(format!("missing {name}").into())
    } else {
        Ok(value)
    }
}
pub(crate) fn deleted(value: &str) -> Result<bool, Box<dyn Error>> {
    match value {
        "true" => Ok(true),
        "false" => Ok(false),
        _ => Err("invalid _deleted value".into()),
    }
}
pub(crate) fn journal_row_is_deleted(
    row: &csv::StringRecord,
    deleted_column: Option<usize>,
    row_number: usize,
) -> Result<bool, Box<dyn Error>> {
    let Some(column) = deleted_column else {
        return Ok(false);
    };
    let value = row
        .get(column)
        .ok_or_else(|| format!("row {row_number}: missing _deleted value"))?;
    deleted(value).map_err(|error| format!("row {row_number}: {error}").into())
}
