use std::{error::Error, io::Write, path::Path};

use super::comprobantes::valid_date;

const INPUT_HEADERS: [&str; 13] = [
    "LG_ITEM",
    "LG_CSUBDIA",
    "LG_CCOMPRO",
    "LG_CSECUEN",
    "LG_DCOMPRO",
    "LG_CGLOSA",
    "LG_CCODMON",
    "LG_DIMPORT",
    "LG_CUSER",
    "LG_CUSUCRE",
    "LG_TIPUSE",
    "LG_DFECELI",
    "LG_DFECCRE",
];

const OUTPUT_HEADERS: [&str; 11] = [
    "item",
    "subjournal",
    "voucher",
    "sequence",
    "date",
    "description",
    "currency",
    "total",
    "user",
    "user_type",
    "deleted_on",
];

pub fn consultar(
    deletion_log: &Path,
    month: &str,
    subjournal: &str,
    voucher: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    if month != "00"
        && (month.len() != 2
            || !month.bytes().all(|byte| byte.is_ascii_digit())
            || !(1..=12).contains(&month.parse::<u8>()?))
    {
        return Err("month must be 00 or between 01 and 12".into());
    }
    let subjournal_filter = (!matches!(subjournal, "-" | "Todos")).then_some(subjournal);
    let voucher_filter = (voucher != "-").then_some(voucher);
    if subjournal_filter.is_some_and(|value| value.trim().is_empty())
        || voucher_filter.is_some_and(|value| value.trim().is_empty())
    {
        return Err("subjournal and voucher filters must be - or nonempty".into());
    }

    let mut reader = csv::Reader::from_path(deletion_log)?;
    if reader.headers()?.iter().ne(INPUT_HEADERS) {
        return Err("deletion log columns do not match the CTLOGC01 LG_* schema".into());
    }

    let mut rows = Vec::new();
    for (index, result) in reader.records().enumerate() {
        let row = result?;
        if row.len() != INPUT_HEADERS.len() {
            return Err(format!(
                "deletion log row {} has the wrong number of columns",
                index + 2
            )
            .into());
        }
        let date = row[4].trim();
        if !valid_date(date) {
            return Err(format!(
                "deletion log row {} has an invalid LG_DCOMPRO date",
                index + 2
            )
            .into());
        }
        if month != "00" && date.get(5..7) != Some(month) {
            continue;
        }
        if subjournal_filter.is_some_and(|filter| row[1].trim() != filter)
            || voucher_filter.is_some_and(|filter| row[2].trim() != filter)
        {
            continue;
        }
        rows.push(row);
    }

    rows.sort_by(|left, right| {
        (left[0].trim(), left[1].trim(), left[2].trim()).cmp(&(
            right[0].trim(),
            right[1].trim(),
            right[2].trim(),
        ))
    });

    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(OUTPUT_HEADERS)?;
    for row in rows {
        writer.write_record([
            row[0].trim(),
            row[1].trim(),
            row[2].trim(),
            row[3].trim(),
            row[4].trim(),
            row[5].trim(),
            row[6].trim(),
            row[7].trim(),
            row[8].trim(),
            row[10].trim(),
            row[11].trim(),
        ])?;
    }
    writer.flush()?;
    Ok(())
}
