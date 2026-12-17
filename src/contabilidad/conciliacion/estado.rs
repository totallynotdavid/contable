use crate::contabilidad::importes::cents;
use crate::contabilidad::{comprobantes, conciliacion::proceso};
use std::{
    collections::{HashMap, HashSet},
    error::Error,
    io::Write,
    path::Path,
};

const HEADERS: [&str; 24] = [
    "record",
    "bank",
    "month",
    "run",
    "statement",
    "comparison_type",
    "statement_item",
    "statement_date",
    "statement_side",
    "statement_document_type",
    "statement_document_number",
    "statement_amount",
    "accounting_subjournal",
    "accounting_voucher",
    "accounting_sequence",
    "accounting_date",
    "accounting_side",
    "accounting_document_type",
    "accounting_document_number",
    "accounting_document_date",
    "accounting_amount",
    "comparison_status",
    "match_result",
    "statement_situation",
];
const LEGACY_HEADERS: [&str; 23] = [
    "record",
    "bank",
    "month",
    "run",
    "statement",
    "comparison_type",
    "statement_item",
    "statement_date",
    "statement_side",
    "statement_document_type",
    "statement_document_number",
    "statement_amount",
    "accounting_subjournal",
    "accounting_voucher",
    "accounting_sequence",
    "accounting_date",
    "accounting_side",
    "accounting_document_type",
    "accounting_document_number",
    "accounting_document_date",
    "accounting_amount",
    "comparison_status",
    "match_result",
];
const CONTROL_HEADERS: [&str; 5] = ["bank", "next_run", "month", "run", "statement"];

type Row = Vec<String>;
type RunKey = (String, String);

pub(super) struct PendingItems {
    pub(super) has_definitive_run: bool,
    pub(super) statements: Vec<proceso::StatementMovement>,
    pub(super) accounting: Vec<proceso::AccountingMovement>,
}

pub(super) fn definitivo(
    bank_accounts_path: &Path,
    document_types_path: &Path,
    statements_path: &Path,
    statement_movements_path: &Path,
    accounting_movements_path: &Path,
    bank: &str,
    statement: &str,
    manual_pairs_path: Option<&Path>,
    history_path: &Path,
    initial_entries_path: Option<&Path>,
    date_mode: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let (month, _) =
        proceso::periodo_statement(bank_accounts_path, statements_path, bank, statement)?;
    let mut history = read_history(history_path)?;
    let last_month = history
        .iter()
        .filter(|row| row[0] == "RUN" && row[1] == bank)
        .map(|row| row[2].as_str())
        .max();
    if last_month.is_some_and(|last_month| month.as_str() <= last_month) {
        return Err(format!(
            "definitive month {month} must follow the last definitive month {} for bank {bank}",
            last_month.unwrap()
        )
        .into());
    }
    let mut comparison = Vec::new();
    proceso::comparar(
        bank_accounts_path,
        document_types_path,
        statements_path,
        statement_movements_path,
        accounting_movements_path,
        bank,
        statement,
        manual_pairs_path,
        Some(history_path),
        initial_entries_path,
        date_mode,
        &mut comparison,
    )?;

    let last_run = history
        .iter()
        .filter(|row| row[0] == "RUN" && row[1] == bank)
        .map(|row| row[3].parse::<u32>())
        .collect::<Result<Vec<_>, _>>()?
        .into_iter()
        .max()
        .unwrap_or_default();
    let next_run = last_run
        .checked_add(1)
        .filter(|run| *run <= 9999)
        .ok_or("definitive run number exceeds 9999")?;
    let run = format!("{next_run:04}");

    let mut run_row = vec![String::new(); HEADERS.len()];
    run_row[0] = "RUN".to_owned();
    run_row[1] = bank.to_owned();
    run_row[2] = month.clone();
    run_row[3] = run.clone();
    run_row[4] = statement.to_owned();
    history.push(run_row);

    let mut report = csv::Reader::from_reader(comparison.as_slice());
    if report.headers()?.iter().ne(proceso::REPORT_HEADERS) {
        return Err("invalid reconciliation comparison columns".into());
    }
    for record in report.records() {
        let record = record?;
        if &record[0] != bank || &record[1] != statement {
            return Err("comparison row does not match the selected bank statement".into());
        }
        let mut row = vec![String::new(); HEADERS.len()];
        row[0] = "ROW".to_owned();
        row[1] = bank.to_owned();
        row[2] = month.clone();
        row[3] = run.clone();
        row[4] = statement.to_owned();
        for (target, value) in row[5..].iter_mut().zip(record.iter().skip(2)) {
            *target = value.to_owned();
        }
        history.push(row);
    }
    validate_history(&history)?;
    write_history(&history, out)
}

pub fn transferir_pendientes(
    path: &Path,
    bank: &str,
    target_year: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    if bank.is_empty() {
        return Err("bank code cannot be empty".into());
    }
    let (target_month, source_month) = transfer_months(target_year)?;
    let mut history = read_history(path)?;
    let latest = history
        .iter()
        .filter(|row| row[0] == "RUN" && row[1] == bank)
        .max_by_key(|row| row[3].parse::<u32>().unwrap_or_default())
        .filter(|row| row[2] == source_month)
        .ok_or_else(|| {
            format!(
                "bank {bank} must have a definitive reconciliation for {source_month} before transfer to {target_year}"
            )
        })?;
    if history
        .iter()
        .any(|row| row[0] == "TRANSFER" && row[1] == bank && row[2] == target_month)
    {
        return Err(format!(
            "pending items for bank {bank} were already transferred to {target_year}"
        )
        .into());
    }

    let mut transfer = vec![String::new(); HEADERS.len()];
    transfer[0] = "TRANSFER".to_owned();
    transfer[1] = bank.to_owned();
    transfer[2] = target_month;
    transfer[3] = latest[3].clone();
    transfer[4] = latest[4].clone();
    history.push(transfer);

    validate_history(&history)?;
    write_history(&history, out)
}

pub(super) fn pendientes(
    path: &Path,
    bank: &str,
    month: &str,
) -> Result<PendingItems, Box<dyn Error>> {
    validate_month(month)?;
    let history = read_history(path)?;
    let latest = history
        .iter()
        .filter(|row| row[0] == "RUN" && row[1] == bank)
        .max_by_key(|row| row[3].parse::<u32>().unwrap_or_default());
    let Some(latest) = latest else {
        return Ok(PendingItems {
            has_definitive_run: false,
            statements: Vec::new(),
            accounting: Vec::new(),
        });
    };
    if latest[2].as_str() >= month {
        return Err(format!(
            "comparison month {month} must follow the latest definitive month {} for bank {bank}",
            latest[2]
        )
        .into());
    }
    if latest[2][..4] < month[..4] {
        let (target_month, source_month) = transfer_months(&month[..4])?;
        if latest[2] != source_month {
            return Err(format!(
                "bank {bank} needs a definitive reconciliation for {source_month} before carrying pending items into {}",
                &month[..4]
            )
            .into());
        }
        let transferred = history.iter().any(|row| {
            row[0] == "TRANSFER"
                && row[1] == bank
                && row[2] == target_month
                && row[3] == latest[3]
                && row[4] == latest[4]
        });
        if !transferred {
            return Err(format!(
                "pending items for bank {bank} require transfer into {} before comparison",
                &month[..4]
            )
            .into());
        }
    }

    let bank = latest[1].as_str();
    let run = latest[3].as_str();
    let mut statements = Vec::new();
    let mut accounting = Vec::new();
    for row in history
        .iter()
        .filter(|row| row[0] == "ROW" && row[1] == bank && row[3] == run && row[21] == "PENDIENTE")
    {
        match row[5].as_str() {
            "ESTADO" => {
                let item = if row[6].starts_with("CF:") {
                    row[6].clone()
                } else {
                    format!("CF:{}:{}:{}", row[2], row[4], row[6])
                };
                statements.push(proceso::StatementMovement {
                    item,
                    date: row[7].clone(),
                    side: row[8].clone(),
                    document_type: row[9].clone(),
                    document_number: row[10].clone(),
                    amount: cents(&row[11])?,
                    situation: row[23].clone(),
                });
            }
            "CONTABLE" => accounting.push(proceso::AccountingMovement {
                subjournal: row[12].clone(),
                voucher: row[13].clone(),
                sequence: row[14].clone(),
                date: row[15].clone(),
                side: row[16].clone(),
                document_type: row[17].clone(),
                document_number: row[18].clone(),
                document_date: row[19].clone(),
                amount: cents(&row[20])?,
            }),
            _ => return Err("pending reconciliation row has an unsupported type".into()),
        }
    }
    Ok(PendingItems {
        has_definitive_run: true,
        statements,
        accounting,
    })
}

pub fn desconciliar(
    path: &Path,
    bank: &str,
    scope: &str,
    keep_manual: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    if bank.is_empty() {
        return Err("bank code cannot be empty".into());
    }
    if !matches!(scope, "ultima" | "todas") {
        return Err("undo scope must be ultima or todas".into());
    }
    if !matches!(keep_manual, "S" | "N") {
        return Err("keep manual matches must be S or N".into());
    }

    let history = read_history(path)?;
    let runs: Vec<_> = history
        .iter()
        .filter(|row| row[0] == "RUN" && row[1] == bank)
        .collect();
    if runs.is_empty() {
        return Err(format!("bank {bank} has no definitive reconciliation").into());
    }
    let selected_runs: HashSet<String> = if scope == "ultima" {
        let last = runs
            .iter()
            .max_by_key(|row| row[3].parse::<u32>().unwrap_or_default())
            .unwrap();
        [last[3].clone()].into()
    } else {
        runs.iter().map(|row| row[3].clone()).collect()
    };

    let preserve_manual = keep_manual == "S";
    let mut result = Vec::new();
    let mut manual_keys = HashSet::new();
    for row in &history {
        let selected = row[1] == bank && selected_runs.contains(&row[3]);
        if selected && matches!(row[0].as_str(), "RUN" | "ROW" | "TRANSFER") {
            if preserve_manual && row[0] == "ROW" && is_manual_match(row) {
                let mut reservation = row.clone();
                reservation[0] = "MANUAL".to_owned();
                if manual_keys.insert(manual_key(&reservation)) {
                    result.push(reservation);
                }
            }
            continue;
        }
        if row[0] == "MANUAL" && row[1] == bank && scope == "todas" && !preserve_manual {
            continue;
        }
        if row[0] == "MANUAL" {
            if !manual_keys.insert(manual_key(row)) {
                continue;
            }
        }
        result.push(row.clone());
    }

    validate_history(&result)?;
    write_history(&result, out)
}

pub fn exportar_manuales(
    path: &Path,
    bank: &str,
    statement: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let history = read_history(path)?;
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(proceso::MANUAL_PAIR_HEADERS)?;
    for row in history
        .iter()
        .filter(|row| row[0] == "MANUAL" && row[1] == bank && row[4] == statement)
    {
        writer.write_record([
            row[1].as_str(),
            row[4].as_str(),
            row[6].as_str(),
            row[12].as_str(),
            row[13].as_str(),
            row[14].as_str(),
        ])?;
    }
    writer.flush()?;
    Ok(())
}

pub fn consultar_control(path: &Path, query: &str, out: impl Write) -> Result<(), Box<dyn Error>> {
    let history = read_history(path)?;
    let mut next_runs = HashMap::new();
    for row in history.iter().filter(|row| row[0] == "RUN") {
        let run = parse_run(&row[3])?;
        next_runs
            .entry(row[1].clone())
            .and_modify(|last: &mut u32| *last = (*last).max(run))
            .or_insert(run);
    }

    let query = query.trim().to_lowercase();
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(CONTROL_HEADERS)?;
    for row in history.iter().filter(|row| row[0] == "RUN") {
        let searchable = [
            row[1].as_str(),
            row[2].as_str(),
            row[3].as_str(),
            row[4].as_str(),
        ]
        .join(" ")
        .to_lowercase();
        if !query.is_empty() && !searchable.contains(&query) {
            continue;
        }
        let next_run = next_runs[&row[1]]
            .checked_add(1)
            .filter(|run| *run <= 9999)
            .map(|run| format!("{run:04}"))
            .unwrap_or_default();
        writer.write_record([
            row[1].as_str(),
            next_run.as_str(),
            row[2].as_str(),
            row[3].as_str(),
            row[4].as_str(),
        ])?;
    }
    writer.flush()?;
    Ok(())
}

pub(super) fn filas_historial(path: &Path) -> Result<Vec<Vec<String>>, Box<dyn Error>> {
    read_history(path)
}

fn read_history(path: &Path) -> Result<Vec<Row>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let legacy = headers.iter().eq(LEGACY_HEADERS);
    if !legacy && headers.iter().ne(HEADERS) {
        return Err("reconciliation history columns are invalid".into());
    }
    let mut rows: Vec<_> = reader
        .records()
        .map(|record| record.map(|record| record.iter().map(str::to_owned).collect::<Vec<_>>()))
        .collect::<Result<_, _>>()?;
    if legacy {
        for row in &mut rows {
            row.push(if matches!(row[5].as_str(), "ESTADO" | "CONCILIADO") {
                "P".to_owned()
            } else {
                String::new()
            });
        }
    }
    validate_history(&rows)?;
    Ok(rows)
}

fn validate_history(rows: &[Row]) -> Result<(), Box<dyn Error>> {
    let mut runs: HashMap<RunKey, (String, String)> = HashMap::new();
    let mut months = HashSet::new();
    let mut manual_keys = HashSet::new();
    let mut transfer_years = HashSet::new();
    let mut bank_runs: HashMap<String, Vec<(u32, String)>> = HashMap::new();

    for (index, row) in rows.iter().enumerate() {
        let row_number = index + 2;
        if row.len() != HEADERS.len() {
            return Err(format!("row {row_number}: invalid reconciliation history width").into());
        }
        if row[1].is_empty() {
            return Err(format!("row {row_number}: bank code cannot be empty").into());
        }
        validate_month(&row[2])
            .map_err(|_| format!("row {row_number}: invalid reconciliation month"))?;
        validate_statement(&row[4])
            .map_err(|_| format!("row {row_number}: invalid statement number"))?;
        let run_number = parse_run(&row[3])
            .map_err(|_| format!("row {row_number}: invalid definitive run number"))?;

        match row[0].as_str() {
            "RUN" => {
                if row[5..].iter().any(|value| !value.is_empty()) {
                    return Err(
                        format!("row {row_number}: run record contains comparison data").into(),
                    );
                }
                let key = (row[1].clone(), row[3].clone());
                if runs.insert(key, (row[2].clone(), row[4].clone())).is_some() {
                    return Err(format!("row {row_number}: duplicate definitive run").into());
                }
                if !months.insert((row[1].clone(), row[2].clone())) {
                    return Err(
                        format!("row {row_number}: bank already has a definitive month").into(),
                    );
                }
                bank_runs
                    .entry(row[1].clone())
                    .or_default()
                    .push((run_number, row[2].clone()));
            }
            "ROW" | "MANUAL" => {
                validate_comparison_row(row, row_number)?;
                if row[0] == "MANUAL" && !manual_keys.insert(manual_key(row)) {
                    return Err(format!("row {row_number}: duplicate retained manual match").into());
                }
            }
            "TRANSFER" => {
                let (target_month, _) = transfer_months(&row[2][..4])
                    .map_err(|_| format!("row {row_number}: invalid transfer year"))?;
                if row[2] != target_month || row[5..].iter().any(|value| !value.is_empty()) {
                    return Err(format!("row {row_number}: invalid annual transfer record").into());
                }
                if !transfer_years.insert((row[1].clone(), row[2].clone())) {
                    return Err(format!(
                        "row {row_number}: pending items were already transferred for this year"
                    )
                    .into());
                }
            }
            _ => {
                return Err(format!("row {row_number}: invalid reconciliation record type").into());
            }
        }
    }

    for (index, row) in rows.iter().enumerate() {
        let row_number = index + 2;
        if row[0] == "ROW" {
            let key = (row[1].clone(), row[3].clone());
            if runs.get(&key) != Some(&(row[2].clone(), row[4].clone())) {
                return Err(format!("row {row_number}: comparison row has no matching run").into());
            }
        } else if row[0] == "TRANSFER" {
            let (_, source_month) = transfer_months(&row[2][..4])
                .map_err(|_| format!("row {row_number}: invalid transfer year"))?;
            let key = (row[1].clone(), row[3].clone());
            if runs.get(&key) != Some(&(source_month, row[4].clone())) {
                return Err(format!(
                    "row {row_number}: annual transfer has no matching December run"
                )
                .into());
            }
        }
    }

    for (bank, bank_runs) in &mut bank_runs {
        bank_runs.sort_by_key(|(run, _)| *run);
        let mut previous_month = "";
        for (index, (run, month)) in bank_runs.iter().enumerate() {
            if *run != (index + 1) as u32 || month.as_str() <= previous_month {
                return Err(
                    format!("bank {bank}: definitive runs must be sequential by month").into(),
                );
            }
            previous_month = month;
        }
    }
    Ok(())
}

fn validate_comparison_row(row: &[String], row_number: usize) -> Result<(), Box<dyn Error>> {
    if !matches!(row[5].as_str(), "CONCILIADO" | "ESTADO" | "CONTABLE") {
        return Err(format!("row {row_number}: invalid comparison row type").into());
    }
    if !matches!(row[21].as_str(), "CANCELADO" | "PENDIENTE")
        || !matches!(
            row[22].as_str(),
            "MANUAL" | "COINCIDE" | "SIN_COINCIDENCIA" | "AMBIGUO" | "REQUIERE_MANUAL"
        )
    {
        return Err(format!("row {row_number}: invalid comparison status").into());
    }
    let matched = row[5] == "CONCILIADO";
    if matched != (row[21] == "CANCELADO")
        || (row[21] == "CANCELADO" && !matches!(row[22].as_str(), "MANUAL" | "COINCIDE"))
        || (row[21] == "PENDIENTE"
            && !matches!(
                row[22].as_str(),
                "SIN_COINCIDENCIA" | "AMBIGUO" | "REQUIERE_MANUAL"
            ))
    {
        return Err(format!("row {row_number}: inconsistent comparison result").into());
    }
    if row[0] == "MANUAL" && !is_manual_match(row) {
        return Err(format!("row {row_number}: retained record is not a manual match").into());
    }

    if row[5] == "ESTADO" {
        if !matches!(row[23].as_str(), "P" | "R") {
            return Err(format!("row {row_number}: invalid statement situation").into());
        }
        require_fields(row, &[6, 7, 8, 9, 10, 11], row_number)?;
        if row[12..21].iter().any(|value| !value.is_empty()) {
            return Err(format!("row {row_number}: statement-only row has accounting data").into());
        }
    } else if row[5] == "CONTABLE" {
        if !row[23].is_empty() {
            return Err(
                format!("row {row_number}: accounting-only row has statement situation").into(),
            );
        }
        if row[6..12].iter().any(|value| !value.is_empty()) {
            return Err(format!("row {row_number}: accounting-only row has statement data").into());
        }
        require_fields(row, &[12, 13, 14, 15, 16, 17, 18, 20], row_number)?;
    } else {
        if !matches!(row[23].as_str(), "P" | "R") {
            return Err(format!("row {row_number}: invalid statement situation").into());
        }
        require_fields(
            row,
            &[6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 20],
            row_number,
        )?;
        if row[8] != row[16] || cents(&row[11])? != cents(&row[20])? {
            return Err(format!("row {row_number}: matched movement values differ").into());
        }
    }

    if (row[22] == "REQUIERE_MANUAL" && row[23] != "R")
        || (row[23] == "R" && !matches!(row[22].as_str(), "MANUAL" | "REQUIERE_MANUAL"))
    {
        return Err(
            format!("row {row_number}: inconsistent manual reconciliation situation").into(),
        );
    }

    for side_index in [8, 16] {
        if !row[side_index].is_empty() && !matches!(row[side_index].as_str(), "D" | "H") {
            return Err(format!("row {row_number}: invalid movement side").into());
        }
    }
    for date_index in [7, 15] {
        let date = &row[date_index];
        if !date.is_empty()
            && (!comprobantes::valid_date(date)
                || date
                    .get(..7)
                    .is_none_or(|date_month| date_month > row[2].as_str()))
        {
            return Err(format!(
                "row {row_number}: comparison date is after its reconciliation month"
            )
            .into());
        }
    }
    if !row[19].is_empty() && !comprobantes::valid_date(&row[19]) {
        return Err(format!("row {row_number}: invalid accounting document date").into());
    }
    for amount_index in [11, 20] {
        if !row[amount_index].is_empty() && cents(&row[amount_index])? <= 0 {
            return Err(format!("row {row_number}: movement amount must be positive").into());
        }
    }
    Ok(())
}

fn require_fields(
    row: &[String],
    indexes: &[usize],
    row_number: usize,
) -> Result<(), Box<dyn Error>> {
    if indexes.iter().any(|index| row[*index].is_empty()) {
        return Err(format!("row {row_number}: comparison movement data is incomplete").into());
    }
    Ok(())
}

fn is_manual_match(row: &[String]) -> bool {
    row[5] == "CONCILIADO" && row[21] == "CANCELADO" && row[22] == "MANUAL"
}

fn manual_key(row: &[String]) -> (String, String, String, String, String, String) {
    (
        row[1].clone(),
        row[4].clone(),
        row[6].clone(),
        row[12].clone(),
        row[13].clone(),
        row[14].clone(),
    )
}

fn write_history(rows: &[Row], out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(HEADERS)?;
    for row in rows {
        writer.write_record(row)?;
    }
    writer.flush()?;
    Ok(())
}

fn validate_month(month: &str) -> Result<(), Box<dyn Error>> {
    if month.len() != 7
        || month.as_bytes().get(4) != Some(&b'-')
        || !comprobantes::valid_date(&format!("{month}-01"))
    {
        return Err("month must be a valid YYYY-MM value".into());
    }
    Ok(())
}

fn validate_statement(statement: &str) -> Result<(), Box<dyn Error>> {
    if statement.len() != 6 || !statement.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err("statement number must contain six digits".into());
    }
    if statement == "000000" {
        return Err("statement number cannot be 000000".into());
    }
    Ok(())
}

fn transfer_months(target_year: &str) -> Result<(String, String), Box<dyn Error>> {
    if target_year.len() != 4 || !target_year.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err("target year must contain four digits".into());
    }
    let target_year = target_year.parse::<u32>()?;
    let source_year = target_year
        .checked_sub(1)
        .filter(|year| *year > 0)
        .ok_or("target year must follow a supported prior year")?;
    Ok((
        format!("{target_year:04}-01"),
        format!("{source_year:04}-12"),
    ))
}

fn parse_run(run: &str) -> Result<u32, Box<dyn Error>> {
    if run.len() != 4 || !run.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err("run number must contain four digits".into());
    }
    let number = run.parse::<u32>()?;
    if number == 0 {
        return Err("run number cannot be 0000".into());
    }
    Ok(number)
}
