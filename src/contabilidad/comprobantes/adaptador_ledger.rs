use crate::{
    contabilidad::importes::money,
    vouchers::{self, column},
};
use std::{collections::HashMap, error::Error};

use super::{JournalAmounts, valid_date};

pub(crate) fn translate_accounts(data: &[u8]) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let code = column(&headers, "code")?;
    let name = column(&headers, "name")?;
    let is_deleted = headers.iter().position(|header| header == "_deleted");
    let mut out = csv::Writer::from_writer(Vec::new());
    out.write_record(["_deleted", "PCUENTA"])?;
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        if row.len() != headers.len() {
            return Err(
                format!("account row {} has the wrong number of columns", index + 2).into(),
            );
        }
        if let Some(column) = is_deleted {
            if vouchers::deleted(&row[column])
                .map_err(|error| format!("account row {}: {error}", index + 2))?
            {
                continue;
            }
        }
        if row[code].is_empty() || row[name].is_empty() {
            return Err("account code and name are required".into());
        }
        out.write_record(["false", &row[code]])?;
    }
    Ok(out.into_inner()?)
}

pub(crate) fn translate_journal(data: &[u8]) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let cols: Vec<usize> = ["date", "subjournal", "voucher", "account", "side"]
        .iter()
        .map(|name| column(&headers, name))
        .collect::<Result<_, _>>()?;
    let amounts = JournalAmounts::from_headers(&headers)?;
    let deleted_column = headers.iter().position(|name| name == "_deleted");
    let area = headers.iter().position(|name| name == "area");
    let mut out = csv::Writer::from_writer(Vec::new());
    out.write_record([
        "_deleted", "DSUBDIA", "DCOMPRO", "DCODMON", "DCUENTA", "DDH", "DIMPORT", "DAREA",
    ])?;
    let mut dates = HashMap::new();
    for (i, row) in reader.records().enumerate() {
        let row = row?;
        if row.len() != headers.len() {
            return Err(format!("journal row {} has the wrong number of columns", i + 2).into());
        }
        if vouchers::journal_row_is_deleted(&row, deleted_column, i + 2)? {
            continue;
        }
        let date = &row[cols[0]];
        if !valid_date(date) {
            return Err(format!("row {}: invalid date", i + 2).into());
        }
        let key = (&row[cols[1]], &row[cols[2]]);
        if dates
            .insert((key.0.to_owned(), key.1.to_owned()), date.to_owned())
            .is_some_and(|old| old != date)
        {
            return Err(format!("row {}: voucher has different dates", i + 2).into());
        }
        let entries = amounts.entries_by_currency(&row, i + 2)?;
        if entries.is_empty() {
            return Err(format!("row {}: journal detail has no currency amount", i + 2).into());
        }
        for (currency, amount) in entries {
            let amount = money(amount);
            out.write_record([
                "false",
                &row[cols[1]],
                &row[cols[2]],
                &currency,
                &row[cols[3]],
                &row[cols[4]],
                &amount,
                area.map(|index| &row[index]).unwrap_or(""),
            ])?;
        }
    }
    Ok(out.into_inner()?)
}
