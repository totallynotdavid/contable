use super::ventas::{self, Table};
use crate::vouchers::journal_row_is_deleted;
use csv::Writer;
use std::{collections::HashSet, error::Error, ffi::OsString, io::Write, path::Path};

const USAGE: &str = "contable cttri01 cttri07 YYYYMM CASILLA CTLQFC.csv CTLQFD.csv CTCOMD.csv [CTLQFC-draft.csv CTLQFD-draft.csv]";
const CASILLAS: &[&str] = &[
    "127", "112", "172", "169", "182", "326", "327", "305", "328", "306", "317", "185", "187",
    "319", "301",
];
const OUTPUT_FIELDS: [&str; 9] = [
    "PERIODO", "CASILLA", "VISTA", "DSUBDIA", "DCOMPRO", "DFECCOM2", "DCUENTA", "DDH", "DMNIMPOR",
];

struct Movement {
    subjournal: String,
    voucher: String,
    date: String,
    account: String,
    side: String,
    amount_text: String,
    amount: f64,
}

struct Summary {
    subjournal: String,
    account: String,
    amount: f64,
}

struct ResultRows {
    detail: Vec<Movement>,
    summary: Vec<Summary>,
    total: Option<f64>,
}

pub fn run(args: &[OsString]) -> Result<(), Box<dyn Error>> {
    if !matches!(args.len(), 8 | 10) || args.get(2).is_none_or(|value| value != "cttri07") {
        return Err(USAGE.into());
    }
    let period = args[3].to_string_lossy();
    super::validate_period(&period)?;
    let casilla = args[4].to_string_lossy().into_owned();
    if !CASILLAS.contains(&casilla.as_str()) {
        return Err(format!("CTTRI07 does not display casilla {casilla:?}").into());
    }

    let mut headers = Table::read(Path::new(&args[5]))?;
    let mut details = Table::read(Path::new(&args[6]))?;
    let journal = Table::read(Path::new(&args[7]))?;
    validate_table("CTLQFC", &headers)?;
    validate_table("CTLQFD", &details)?;
    validate_table("CTCOMD", &journal)?;

    if args.len() == 10 {
        let draft_header = args[8].to_string_lossy();
        let draft_detail = args[9].to_string_lossy();
        if (draft_header == "-") != (draft_detail == "-") {
            return Err("both formula draft paths must be supplied, or both must be -".into());
        }
        if draft_header != "-" {
            let candidate_headers = Table::read(Path::new(draft_header.as_ref()))?;
            let candidate_details = Table::read(Path::new(draft_detail.as_ref()))?;
            validate_table("CTLQFC draft", &candidate_headers)?;
            validate_table("CTLQFD draft", &candidate_details)?;
            if has_formula(&candidate_headers, &period, &casilla)? {
                headers = candidate_headers;
                details = candidate_details;
            }
        }
    }

    let rows = calculate(&period, &casilla, &headers, &details, &journal)?;
    write_output(&period, &casilla, rows, std::io::stdout().lock())
}

fn calculate(
    period: &str,
    casilla: &str,
    headers: &Table,
    details: &Table,
    journal: &Table,
) -> Result<ResultRows, Box<dyn Error>> {
    let header_period = headers.index("LF_CPERIODO")?;
    let header_casilla = headers.index("LF_CCODRUB")?;
    let header_type = headers.index("LF_CCTIPPAR")?;
    let header_date_mode = headers.index("LF_CCTIPCAL")?;
    let header_amount_mode = headers.index("LF_CCAMBCAL")?;
    let header = headers
        .rows
        .iter()
        .find(|row| row[header_period].trim() == period && row[header_casilla].trim() == casilla);
    let Some(header) = header else {
        return if casilla == "301" {
            calculate_renta(period, journal)
        } else {
            Ok(ResultRows::default())
        };
    };

    match header[header_type].trim() {
        "I" => return Ok(ResultRows::default()),
        "" if casilla == "301" => return calculate_renta(period, journal),
        "P" => {}
        _ => return Ok(ResultRows::default()),
    }

    let detail_period = details.index("LF_DPERIODO")?;
    let detail_casilla = details.index("LF_DCODRUB")?;
    let detail_type = details.index("LF_DCTIPAR")?;
    let detail_value = details.index("LF_DCDETA")?;
    let mut accounts = Vec::new();
    let mut subjournals = Vec::new();
    let mut has_details = false;
    for row in details
        .rows
        .iter()
        .filter(|row| row[detail_period].trim() == period && row[detail_casilla].trim() == casilla)
    {
        has_details = true;
        match row[detail_type].trim() {
            "C" => accounts.push(row[detail_value].trim().to_owned()),
            "S" => subjournals.push(row[detail_value].trim().to_owned()),
            _ => {}
        }
    }
    if !has_details {
        return Ok(ResultRows::default());
    }

    let subjournal_column = journal.index("DSUBDIA")?;
    let voucher_column = journal.index("DCOMPRO")?;
    let date_column = journal.index("DFECCOM2")?;
    let account_column = journal.index("DCUENTA")?;
    let side_column = journal.index("DDH")?;
    let amount_column = journal.index("DMNIMPOR")?;
    let deleted_column = journal.headers.iter().position(|name| name == "_deleted");
    let amount_mode = header[header_amount_mode].trim();
    let mut movements = Vec::new();
    for (index, row) in journal.rows.iter().enumerate() {
        if journal_row_is_deleted(row, deleted_column, index + 2)? {
            continue;
        }
        let subjournal = row[subjournal_column].trim();
        let account = row[account_column].trim();
        if !subjournals.is_empty()
            && !subjournals
                .iter()
                .any(|rule| ventas::matches_rule(subjournal, rule))
        {
            continue;
        }
        if !accounts.is_empty()
            && !accounts
                .iter()
                .any(|rule| ventas::matches_rule(account, rule))
        {
            continue;
        }
        if !ventas::matches_formula_date(
            &row[date_column],
            header[header_date_mode].trim(),
            period,
        )? {
            continue;
        }
        let side = row[side_column].trim();
        if (amount_mode == "D" && side != "D") || (amount_mode == "H" && side != "H") {
            continue;
        }
        let amount = ventas::number(row, amount_column, "CTCOMD", index + 2, "DMNIMPOR", 0.0)?;
        if amount == 0.0 {
            continue;
        }
        movements.push(Movement {
            subjournal: subjournal.to_owned(),
            voucher: row[voucher_column].trim().to_owned(),
            date: row[date_column].trim().to_owned(),
            account: account.to_owned(),
            side: side.to_owned(),
            amount_text: row[amount_column].trim().to_owned(),
            amount,
        });
    }
    movements.sort_by(|left, right| {
        (&left.subjournal, &left.voucher, &left.account).cmp(&(
            &right.subjournal,
            &right.voucher,
            &right.account,
        ))
    });
    let summary = summarize(&movements, !subjournals.is_empty(), !accounts.is_empty());
    Ok(ResultRows {
        detail: movements,
        summary,
        total: Some(0.0),
    })
}

fn calculate_renta(period: &str, journal: &Table) -> Result<ResultRows, Box<dyn Error>> {
    let subjournal_column = journal.index("DSUBDIA")?;
    let voucher_column = journal.index("DCOMPRO")?;
    let date_column = journal.index("DFECCOM2")?;
    let account_column = journal.index("DCUENTA")?;
    let side_column = journal.index("DDH")?;
    let amount_column = journal.index("DMNIMPOR")?;
    let deleted_column = journal.headers.iter().position(|name| name == "_deleted");
    let mut movements = Vec::new();
    let mut total = 0.0;
    for (index, row) in journal.rows.iter().enumerate() {
        if journal_row_is_deleted(row, deleted_column, index + 2)?
            || !row[account_column].trim().starts_with('7')
            || !ventas::matches_formula_date(&row[date_column], "M", period)?
        {
            continue;
        }
        let amount = ventas::number(row, amount_column, "CTCOMD", index + 2, "DMNIMPOR", 0.0)?;
        let side = row[side_column].trim();
        total += if side == "D" { amount } else { -amount };
        movements.push(Movement {
            subjournal: row[subjournal_column].trim().to_owned(),
            voucher: row[voucher_column].trim().to_owned(),
            date: row[date_column].trim().to_owned(),
            account: row[account_column].trim().to_owned(),
            side: side.to_owned(),
            amount_text: row[amount_column].trim().to_owned(),
            amount,
        });
    }
    let summary = summarize(&movements, true, true);
    Ok(ResultRows {
        detail: movements,
        summary,
        total: Some(ventas::round0(total.abs())),
    })
}

fn summarize(movements: &[Movement], group_subjournal: bool, group_account: bool) -> Vec<Summary> {
    let mut summaries: Vec<Summary> = Vec::new();
    for movement in movements {
        let subjournal = if group_subjournal {
            movement.subjournal.as_str()
        } else {
            ""
        };
        let account = if group_account {
            movement.account.as_str()
        } else {
            ""
        };
        let signed_amount = if movement.side == "H" {
            movement.amount
        } else {
            -movement.amount
        };
        if let Some(summary) = summaries
            .iter_mut()
            .find(|summary| summary.subjournal == subjournal && summary.account == account)
        {
            summary.amount += signed_amount;
        } else {
            summaries.push(Summary {
                subjournal: subjournal.to_owned(),
                account: account.to_owned(),
                amount: signed_amount,
            });
        }
    }
    summaries
}

fn write_output(
    period: &str,
    casilla: &str,
    rows: ResultRows,
    output: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut writer = Writer::from_writer(output);
    writer.write_record(OUTPUT_FIELDS)?;
    for movement in rows.detail {
        writer.write_record([
            period,
            casilla,
            "DETALLE",
            &movement.subjournal,
            &movement.voucher,
            &movement.date,
            &movement.account,
            &movement.side,
            &movement.amount_text,
        ])?;
    }
    for summary in rows.summary {
        writer.write_record([
            period,
            casilla,
            "RESUMEN",
            &summary.subjournal,
            "",
            "",
            &summary.account,
            "",
            &summary.amount.to_string(),
        ])?;
    }
    if let Some(total) = rows.total {
        writer.write_record([
            period,
            casilla,
            "TOTAL",
            "",
            "",
            "",
            "",
            "",
            &total.to_string(),
        ])?;
    }
    writer.flush()?;
    Ok(())
}

fn has_formula(headers: &Table, period: &str, casilla: &str) -> Result<bool, Box<dyn Error>> {
    let period_column = headers.index("LF_CPERIODO")?;
    let casilla_column = headers.index("LF_CCODRUB")?;
    Ok(headers
        .rows
        .iter()
        .any(|row| row[period_column].trim() == period && row[casilla_column].trim() == casilla))
}

fn validate_table(name: &str, table: &Table) -> Result<(), Box<dyn Error>> {
    let mut seen = HashSet::new();
    if table
        .headers
        .iter()
        .any(|header| header.is_empty() || !seen.insert(header))
    {
        return Err(format!("{name} CSV has empty or duplicate columns").into());
    }
    for (index, row) in table.rows.iter().enumerate() {
        if row.len() != table.headers.len() {
            return Err(format!("{name} row {} has the wrong number of columns", index + 2).into());
        }
    }
    Ok(())
}

impl Default for ResultRows {
    fn default() -> Self {
        Self {
            detail: Vec::new(),
            summary: Vec::new(),
            total: None,
        }
    }
}
