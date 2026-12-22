use csv::{ReaderBuilder, StringRecord, Writer};
use std::{error::Error, io::Write, path::Path};

const NEXT_HEADERS: [&str; 1] = ["next_reconciliation"];
const CONTROL_HEADERS: [&str; 7] = [
    "operation",
    "number",
    "closing_date",
    "process_date",
    "start_time",
    "end_time",
    "user",
];
const OUTPUT_HEADERS: [&str; 9] = [
    "record",
    "next_reconciliation",
    "operation",
    "number",
    "closing_date",
    "process_date",
    "start_time",
    "end_time",
    "user",
];
const OPERATION_COLUMN: usize = 0;
const NUMBER_COLUMN: usize = 1;
const CLOSING_DATE_COLUMN: usize = 2;
const PROCESS_DATE_COLUMN: usize = 3;
const START_TIME_COLUMN: usize = 4;
const END_TIME_COLUMN: usize = 5;
const USER_COLUMN: usize = 6;

struct ControlRow {
    operation: String,
    number: String,
    closing_date: String,
    process_date: String,
    start_time: String,
    end_time: String,
    user: String,
}

impl ControlRow {
    fn matches_query(&self, query: &str) -> bool {
        [
            &self.operation,
            &self.number,
            &self.closing_date,
            &self.process_date,
            &self.start_time,
            &self.end_time,
            &self.user,
        ]
        .iter()
        .any(|value| value.to_lowercase().contains(query))
    }
}

pub fn consultar_control(
    next_path: &Path,
    history_path: &Path,
    query: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let next_reconciliation = read_next_reconciliation(next_path)?;
    let history = read_control_history(history_path)?;
    let query = query.trim().to_lowercase();

    let mut writer = Writer::from_writer(out);
    writer.write_record(OUTPUT_HEADERS)?;
    writer.write_record([
        "NEXT",
        next_reconciliation.as_str(),
        "",
        "",
        "",
        "",
        "",
        "",
        "",
    ])?;
    for row in history {
        if !query.is_empty() && !row.matches_query(&query) {
            continue;
        }
        writer.write_record([
            "HISTORY",
            "",
            row.operation.as_str(),
            row.number.as_str(),
            row.closing_date.as_str(),
            row.process_date.as_str(),
            row.start_time.as_str(),
            row.end_time.as_str(),
            row.user.as_str(),
        ])?;
    }
    writer.flush()?;
    Ok(())
}

fn read_next_reconciliation(path: &Path) -> Result<String, Box<dyn Error>> {
    let mut reader = ReaderBuilder::new().from_path(path)?;
    if reader.headers()?.iter().ne(NEXT_HEADERS) {
        return Err("CTCONP02 next-control columns are invalid".into());
    }
    let rows = reader
        .records()
        .collect::<Result<Vec<StringRecord>, csv::Error>>()?;
    if rows.len() != 1 || rows[0].len() != NEXT_HEADERS.len() {
        return Err("CTCONP02 next-control must contain exactly one row".into());
    }
    let value = rows[0].get(0).unwrap_or_default();
    if value.is_empty() || value.len() > 6 || !value.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err("CTCONP02 next-reconciliation number must be numeric".into());
    }
    Ok(value.to_owned())
}

fn read_control_history(path: &Path) -> Result<Vec<ControlRow>, Box<dyn Error>> {
    let mut reader = ReaderBuilder::new().from_path(path)?;
    if reader.headers()?.iter().ne(CONTROL_HEADERS) {
        return Err("CTCONP02 control-history columns are invalid".into());
    }
    let rows = reader
        .records()
        .enumerate()
        .map(|(index, record)| {
            let record = record?;
            if record.len() != CONTROL_HEADERS.len() {
                return Err(format!(
                    "CTCONP02 control-history row {} has an invalid width",
                    index + 2
                )
                .into());
            }
            Ok(ControlRow {
                operation: record.get(OPERATION_COLUMN).unwrap_or_default().to_owned(),
                number: record.get(NUMBER_COLUMN).unwrap_or_default().to_owned(),
                closing_date: record
                    .get(CLOSING_DATE_COLUMN)
                    .unwrap_or_default()
                    .to_owned(),
                process_date: record
                    .get(PROCESS_DATE_COLUMN)
                    .unwrap_or_default()
                    .to_owned(),
                start_time: record.get(START_TIME_COLUMN).unwrap_or_default().to_owned(),
                end_time: record.get(END_TIME_COLUMN).unwrap_or_default().to_owned(),
                user: record.get(USER_COLUMN).unwrap_or_default().to_owned(),
            })
        })
        .collect::<Result<Vec<ControlRow>, Box<dyn Error>>>()?;
    Ok(rows)
}
