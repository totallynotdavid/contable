use super::{comprobantes, cthono01};
use crate::vouchers::{column, deleted};
use std::{error::Error, io::Write, path::Path};
use time::OffsetDateTime;

const QUERY_HEADERS: [&str; 5] = ["record_type", "parity", "selection", "period", "annex_code"];

struct Selection {
    period: Option<String>,
    period_display: String,
    annex_code: Option<String>,
}

fn parse_period(value: &str) -> Result<String, Box<dyn Error>> {
    if value.len() != 7
        || value.as_bytes().get(4) != Some(&b'/')
        || !value
            .bytes()
            .enumerate()
            .all(|(index, byte)| index == 4 || byte.is_ascii_digit())
        || !(1..=12).contains(&value[5..].parse::<u8>()?)
        || !comprobantes::valid_date(&format!("{}-{}-01", &value[..4], &value[5..]))
    {
        return Err("period must use YYYY/MM with a month from 01 through 12".into());
    }
    Ok(format!("{}{}", &value[..4], &value[5..]))
}

pub fn consultar(
    archive_path: &Path,
    period: &str,
    annex_code: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let (period, period_display) = if period.eq_ignore_ascii_case("todos") {
        (None, "todos".to_owned())
    } else if period.eq_ignore_ascii_case("actual") {
        let date = OffsetDateTime::now_local()?.date();
        let period = format!("{:04}/{:02}", date.year(), u8::from(date.month()));
        (Some(parse_period(&period)?), period)
    } else {
        (Some(parse_period(period)?), period.to_owned())
    };
    let annex_code = if annex_code == "-" {
        None
    } else if annex_code.trim() != annex_code
        || annex_code.is_empty()
        || annex_code.chars().count() > 18
    {
        return Err("annex code must be '-' or an exact, non-empty code".into());
    } else {
        Some(annex_code.to_owned())
    };
    let selection = Selection {
        period,
        period_display,
        annex_code,
    };

    let mut reader = csv::Reader::from_path(archive_path)?;
    let headers = reader.headers()?.clone();
    let period_column = column(&headers, "HO_PERIODO")?;
    let annex_column = column(&headers, "HO_CODANE")?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let archive_columns = cthono01::OUTPUT_HEADERS
        .iter()
        .map(|header| column(&headers, header))
        .collect::<Result<Vec<_>, _>>()?;
    let output_headers = QUERY_HEADERS
        .iter()
        .map(|header| (*header).to_owned())
        .chain(
            cthono01::OUTPUT_HEADERS
                .iter()
                .map(|header| (*header).to_owned()),
        )
        .collect::<Vec<_>>();
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(&output_headers)?;
    writer.write_record([
        "criteria",
        "partial",
        if selection.period.is_some() {
            "period"
        } else {
            "all"
        },
        &selection.period_display,
        selection.annex_code.as_deref().unwrap_or(""),
    ])?;

    for (index, row) in reader.records().enumerate() {
        let row = row?;
        if row.len() != headers.len() {
            return Err(
                format!("archive row {} has the wrong number of columns", index + 2).into(),
            );
        }
        if let Some(column) = deleted_column {
            if deleted(&row[column])
                .map_err(|error| format!("archive row {}: {error}", index + 2))?
            {
                continue;
            }
        }
        if let Some(period) = selection.period.as_deref() {
            let row_period = row[period_column].trim();
            if row_period != period {
                continue;
            }
        }
        if selection
            .annex_code
            .as_deref()
            .is_some_and(|annex_code| row[annex_column].trim_end() != annex_code)
        {
            continue;
        }
        let mut output = vec![
            "detail".to_owned(),
            "partial".to_owned(),
            if selection.period.is_some() {
                "period".to_owned()
            } else {
                "all".to_owned()
            },
            selection.period_display.clone(),
            selection.annex_code.clone().unwrap_or_default(),
        ];
        output.extend(archive_columns.iter().map(|column| row[*column].to_owned()));
        writer.write_record(output)?;
    }
    writer.flush()?;
    Ok(())
}
