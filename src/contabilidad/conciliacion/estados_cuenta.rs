use crate::contabilidad::{
    comprobantes::valid_date,
    cuentas_bancos,
    importes::{cents, money},
    tipos_documento,
};
use std::{collections::BTreeMap, error::Error, fs, io::Write, path::Path};

pub(super) const STATEMENT_HEADERS: [&str; 8] = [
    "bank",
    "number",
    "start_date",
    "end_date",
    "balance_date",
    "charges",
    "credits",
    "opening_balance",
];
const STATEMENT_LEGACY_METADATA_HEADERS: [&str; 3] =
    ["legacy_ec_user", "legacy_ec_date", "legacy_ec_tipori"];
const STATEMENT_VIEW_HEADERS: [&str; 9] = [
    "bank",
    "number",
    "currency",
    "start_date",
    "end_date",
    "balance_date",
    "charges",
    "credits",
    "opening_balance",
];
const STATEMENT_DETAIL_HEADERS: [&str; 18] = [
    "record_type",
    "bank",
    "statement",
    "currency",
    "start_date",
    "end_date",
    "balance_date",
    "opening_balance",
    "charges",
    "credits",
    "item",
    "date",
    "reference",
    "document_type",
    "document_number",
    "side",
    "amount",
    "situation",
];
pub(super) const LEGACY_MOVEMENT_HEADERS: [&str; 8] = [
    "bank",
    "statement",
    "item",
    "date",
    "reference",
    "document_type",
    "document_number",
    "amount",
];
pub(super) const MOVEMENT_HEADERS: [&str; 9] = [
    "bank",
    "statement",
    "item",
    "date",
    "reference",
    "document_type",
    "document_number",
    "amount",
    "situation",
];
const SOURCE_DOCUMENT_NUMBER_HEADER: &str = "source_document_number";
const SOURCE_RUNNING_BALANCE_HEADER: &str = "source_running_balance";
const LEGACY_ED_CA_HEADER: &str = "legacy_ed_ca";
const CTESTC_INSERT_HEADERS: [&str; 16] = [
    "EC_CODBAN",
    "EC_NUMEST",
    "EC_FECINI",
    "EC_FECFIN",
    "EC_FECSAL",
    "EC_CODMON",
    "EC_SALANT",
    "EC_CARGOS",
    "EC_ABONOS",
    "EC_SIT",
    "EC_DATE",
    "EC_USER",
    "EC_FECINI2",
    "EC_FECFIN2",
    "EC_FECSAL2",
    "EC_TIPORI",
];
const CTESTD_INSERT_HEADERS: [&str; 22] = [
    "ED_CODBAN",
    "ED_NUMEST",
    "ED_ITEM",
    "ED_FECMOV",
    "ED_GLOSA",
    "ED_TIPDOCB",
    "ED_NUMDOCB",
    "ED_CA",
    "ED_CODMON",
    "ED_IMPORTB",
    "ED_ESTADO",
    "ED_ANO",
    "ED_SUBDIA",
    "ED_COMPRO",
    "ED_IMPORT",
    "ED_SECUE",
    "ED_CONFOR",
    "ED_CONFEC",
    "ED_CONNRO",
    "ED_CONPRO",
    "ED_FECMOV2",
    "ED_CONFEC2",
];
const REPORT_HEADERS: [&str; 12] = [
    "bank",
    "statement",
    "currency",
    "opening_balance",
    "movement_count",
    "charges",
    "charges_from_movements",
    "charge_difference",
    "credits",
    "credits_from_movements",
    "credit_difference",
    "status",
];

#[derive(Clone)]
pub(super) struct Statement {
    pub(super) bank: String,
    pub(super) number: String,
    pub(super) currency: String,
    pub(super) start_date: String,
    pub(super) end_date: String,
    pub(super) charges: Option<i128>,
    pub(super) credits: Option<i128>,
    pub(super) opening_balance: Option<i128>,
    pub(super) legacy_ec_user: Option<String>,
    pub(super) legacy_ec_date: Option<String>,
    pub(super) legacy_ec_tipori: Option<String>,
}

type MovementKey = (String, String, u32);

pub struct MovementInput {
    pub bank: String,
    pub statement: String,
    pub item: String,
    pub date: String,
    pub reference: String,
    pub document_type: String,
    pub document_number: String,
    pub amount: String,
}

pub(super) struct ImportedMovement {
    pub(super) row_number: usize,
    pub(super) date: String,
    pub(super) reference: String,
    pub(super) document_type: String,
    pub(super) document_number: String,
    pub(super) source_document_number: String,
    pub(super) source_running_balance: String,
    pub(super) amount: String,
}

pub struct StatementInput {
    pub bank: String,
    pub number: String,
    pub start_date: String,
    pub end_date: String,
    pub balance_date: String,
    pub charges: Option<String>,
    pub credits: Option<String>,
    pub opening_balance: Option<String>,
}

struct Movement {
    bank: String,
    statement: String,
    item: String,
    date: String,
    reference: String,
    document_type: String,
    document_number: String,
    source_document_number: Option<String>,
    source_running_balance: Option<String>,
    legacy_ed_ca: Option<String>,
    amount: i128,
    situation: String,
}

struct ValidatedMovements {
    rows: BTreeMap<MovementKey, (Movement, String)>,
    totals: BTreeMap<(String, String), MovementTotals>,
}

pub(super) struct QueryMovement {
    pub(super) bank: String,
    pub(super) statement: String,
    pub(super) item: String,
    pub(super) date: String,
    pub(super) document: String,
    pub(super) side: String,
    pub(super) amount: i128,
}

pub(super) struct StatementDetailMovement {
    pub(super) item: String,
    pub(super) date: String,
    pub(super) reference: String,
    pub(super) document_type: String,
    pub(super) document_number: String,
    pub(super) charge: i128,
    pub(super) credit: i128,
    pub(super) running_balance: i128,
}

pub(super) struct StatementDetail {
    pub(super) statement: Statement,
    pub(super) account_number: String,
    pub(super) final_balance: i128,
    pub(super) movements: Vec<StatementDetailMovement>,
}

#[derive(Clone, Copy, Default)]
struct MovementTotals {
    count: usize,
    charges: i128,
    credits: i128,
}

fn last_day(year: u32, month: u32) -> Option<u32> {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => Some(31),
        4 | 6 | 9 | 11 => Some(30),
        2 if year % 400 == 0 || (year % 4 == 0 && year % 100 != 0) => Some(29),
        2 => Some(28),
        _ => None,
    }
}

fn statement_number(value: &str) -> Result<u32, Box<dyn Error>> {
    if value.len() != 6 || !value.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err("statement number must contain six digits".into());
    }
    let number = value.parse::<u32>()?;
    if number == 0 {
        return Err("statement number cannot be 000000".into());
    }
    Ok(number)
}

fn date(value: &str, row: usize, field: &str) -> Result<(), Box<dyn Error>> {
    if !valid_date(value) {
        return Err(format!("row {row}: invalid {field}").into());
    }
    Ok(())
}

pub(super) fn parse_statements(
    data: &[u8],
    currencies: &BTreeMap<String, String>,
) -> Result<BTreeMap<(String, String), Statement>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    if headers
        .iter()
        .take(STATEMENT_HEADERS.len())
        .ne(STATEMENT_HEADERS)
    {
        return Err(format!(
            "statement columns must start with {}",
            STATEMENT_HEADERS.join(",")
        )
        .into());
    }
    let mut metadata_columns = [None; STATEMENT_LEGACY_METADATA_HEADERS.len()];
    for (column, header) in headers.iter().enumerate().skip(STATEMENT_HEADERS.len()) {
        let Some(metadata_index) = STATEMENT_LEGACY_METADATA_HEADERS
            .iter()
            .position(|known| *known == header)
        else {
            return Err(format!("unsupported statement metadata column {header}").into());
        };
        if metadata_columns[metadata_index].replace(column).is_some() {
            return Err(format!("duplicate statement metadata column {header}").into());
        }
    }

    let mut statements = BTreeMap::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let row_number = index + 2;
        if row.len() != headers.len() {
            return Err(format!(
                "row {row_number}: expected {} statement fields",
                headers.len()
            )
            .into());
        }
        let bank = row[0].to_owned();
        let number = row[1].to_owned();
        let bank_number =
            statement_number(&number).map_err(|error| format!("row {row_number}: {error}"))?;
        let currency = currencies
            .get(&bank)
            .ok_or_else(|| format!("row {row_number}: unknown bank account {bank}"))?
            .clone();
        if !matches!(currency.as_str(), "MN" | "US") {
            return Err(format!(
                "row {row_number}: bank account {bank} has invalid currency {currency:?}"
            )
            .into());
        }
        date(&row[2], row_number, "start date")?;
        date(&row[3], row_number, "end date")?;
        date(&row[4], row_number, "balance date")?;
        if row[4] != row[3] {
            return Err(format!("row {row_number}: balance date must equal end date").into());
        }

        let (charges, credits, opening_balance) = if bank_number < 100 {
            if row[2] != row[3] {
                return Err(format!(
                    "row {row_number}: initial statement start and end dates must match"
                )
                .into());
            }
            let year = row[3][..4].parse::<u32>()?;
            let month = row[3][5..7].parse::<u32>()?;
            let end_day = last_day(year, month)
                .ok_or_else(|| format!("row {row_number}: invalid initial statement month"))?;
            if row[3][8..].parse::<u32>()? != end_day {
                return Err(format!(
                    "row {row_number}: initial statement date must be the last day of a month"
                )
                .into());
            }
            if !row[5].is_empty() || !row[6].is_empty() {
                return Err(format!(
                    "row {row_number}: initial statement charges and credits must be blank"
                )
                .into());
            }
            let opening_balance = cents(&row[7])
                .map_err(|error| format!("row {row_number}: invalid opening balance: {error}"))?;
            (None, None, Some(opening_balance))
        } else {
            let charges = cents(&row[5])
                .map_err(|error| format!("row {row_number}: invalid charges: {error}"))?;
            let credits = cents(&row[6])
                .map_err(|error| format!("row {row_number}: invalid credits: {error}"))?;
            if charges < 0 || credits < 0 {
                return Err(
                    format!("row {row_number}: charges and credits cannot be negative").into(),
                );
            }
            let opening_balance = if row[7].is_empty() {
                None
            } else {
                Some(cents(&row[7]).map_err(|error| {
                    format!("row {row_number}: invalid opening balance: {error}")
                })?)
            };
            if opening_balance.is_some() {
                if row[2] > row[3] {
                    return Err(format!(
                        "row {row_number}: statement start date must not exceed its end date"
                    )
                    .into());
                }
            } else {
                let start = &row[2];
                let end = &row[3];
                let year = start[..4].parse::<u32>()?;
                let month = start[5..7].parse::<u32>()?;
                let end_day = last_day(year, month)
                    .ok_or_else(|| format!("row {row_number}: invalid statement month"))?;
                if &start[8..] != "01"
                    || &start[..7] != &end[..7]
                    || end[8..].parse::<u32>()? != end_day
                {
                    return Err(format!(
                        "row {row_number}: monthly statement dates must cover one full calendar month unless an opening balance is supplied"
                    )
                    .into());
                }
            }
            (Some(charges), Some(credits), opening_balance)
        };

        let statement = Statement {
            bank: bank.clone(),
            number: number.clone(),
            currency,
            start_date: row[2].to_owned(),
            end_date: row[3].to_owned(),
            charges,
            credits,
            opening_balance,
            legacy_ec_user: metadata_columns[0].map(|column| row[column].to_owned()),
            legacy_ec_date: metadata_columns[1].map(|column| row[column].to_owned()),
            legacy_ec_tipori: metadata_columns[2].map(|column| row[column].to_owned()),
        };
        if statements
            .insert((bank.clone(), number.clone()), statement)
            .is_some()
        {
            return Err(format!("duplicate bank statement {bank}/{number}").into());
        }
    }
    Ok(statements)
}

fn parse_statement_input(
    input: &StatementInput,
    currencies: &BTreeMap<String, String>,
) -> Result<Statement, Box<dyn Error>> {
    let mut data = Vec::new();
    {
        let mut writer = csv::Writer::from_writer(&mut data);
        writer.write_record(STATEMENT_HEADERS)?;
        writer.write_record([
            input.bank.as_str(),
            input.number.as_str(),
            input.start_date.as_str(),
            input.end_date.as_str(),
            input.balance_date.as_str(),
            input.charges.as_deref().unwrap_or_default(),
            input.credits.as_deref().unwrap_or_default(),
            input.opening_balance.as_deref().unwrap_or_default(),
        ])?;
        writer.flush()?;
    }
    let key = (input.bank.clone(), input.number.clone());
    parse_statements(&data, currencies)?
        .remove(&key)
        .ok_or_else(|| "internal error: parsed statement was not found".into())
}

fn write_statements(
    statements: &BTreeMap<(String, String), Statement>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let metadata_columns = std::array::from_fn(|index| {
        statements.values().any(|statement| match index {
            0 => statement.legacy_ec_user.is_some(),
            1 => statement.legacy_ec_date.is_some(),
            2 => statement.legacy_ec_tipori.is_some(),
            _ => false,
        })
    });
    let mut writer = csv::Writer::from_writer(out);
    let mut headers: Vec<_> = STATEMENT_HEADERS.to_vec();
    headers.extend(
        STATEMENT_LEGACY_METADATA_HEADERS
            .iter()
            .zip(metadata_columns)
            .filter_map(|(header, include)| include.then_some(*header)),
    );
    writer.write_record(headers)?;
    for statement in statements.values() {
        write_statement_row(&mut writer, statement, metadata_columns)?;
    }
    writer.flush()?;
    Ok(())
}

fn write_statement_row<W: Write>(
    writer: &mut csv::Writer<W>,
    statement: &Statement,
    metadata_columns: [bool; STATEMENT_LEGACY_METADATA_HEADERS.len()],
) -> Result<(), csv::Error> {
    let charges = statement.charges.map(money).unwrap_or_default();
    let credits = statement.credits.map(money).unwrap_or_default();
    let opening_balance = statement.opening_balance.map(money).unwrap_or_default();
    let mut row = vec![
        statement.bank.as_str(),
        statement.number.as_str(),
        statement.start_date.as_str(),
        statement.end_date.as_str(),
        statement.end_date.as_str(),
        charges.as_str(),
        credits.as_str(),
        opening_balance.as_str(),
    ];
    if metadata_columns[0] {
        row.push(statement.legacy_ec_user.as_deref().unwrap_or_default());
    }
    if metadata_columns[1] {
        row.push(statement.legacy_ec_date.as_deref().unwrap_or_default());
    }
    if metadata_columns[2] {
        row.push(statement.legacy_ec_tipori.as_deref().unwrap_or_default());
    }
    writer.write_record(row)
}

pub fn buscar_estados(
    bank_accounts_path: &Path,
    statements_path: &Path,
    query: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let currencies = cuentas_bancos::load_currencies(bank_accounts_path)?;
    let statements = parse_statements(&fs::read(statements_path)?, &currencies)?;
    let query = query.to_lowercase();
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(STATEMENT_VIEW_HEADERS)?;
    for statement in statements.values() {
        if query.is_empty()
            || statement.bank.to_lowercase().contains(&query)
            || statement.number.to_lowercase().contains(&query)
        {
            write_statement_view_row(&mut writer, statement)?;
        }
    }
    writer.flush()?;
    Ok(())
}

pub fn consultar_estado(
    bank_accounts_path: &Path,
    statements_path: &Path,
    bank: &str,
    number: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let currencies = cuentas_bancos::load_currencies(bank_accounts_path)?;
    let statements = parse_statements(&fs::read(statements_path)?, &currencies)?;
    let key = (bank.to_owned(), number.to_owned());
    let statement = statements
        .get(&key)
        .ok_or_else(|| format!("bank statement {bank}/{number} not found"))?;
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(STATEMENT_VIEW_HEADERS)?;
    write_statement_view_row(&mut writer, statement)?;
    writer.flush()?;
    Ok(())
}

fn write_statement_view_row<W: Write>(
    writer: &mut csv::Writer<W>,
    statement: &Statement,
) -> Result<(), csv::Error> {
    let charges = statement.charges.map(money).unwrap_or_default();
    let credits = statement.credits.map(money).unwrap_or_default();
    let opening_balance = statement.opening_balance.map(money).unwrap_or_default();
    writer.write_record([
        statement.bank.as_str(),
        statement.number.as_str(),
        statement.currency.as_str(),
        statement.start_date.as_str(),
        statement.end_date.as_str(),
        statement.end_date.as_str(),
        charges.as_str(),
        credits.as_str(),
        opening_balance.as_str(),
    ])
}

fn select_statements<'a>(
    statements: &'a BTreeMap<(String, String), Statement>,
    currencies: &BTreeMap<String, String>,
    selection: &str,
    range_start: &str,
    range_end: &str,
    date_start: &str,
    date_end: &str,
) -> Result<Vec<&'a Statement>, Box<dyn Error>> {
    let number_range = match selection {
        "numero" => {
            statement_number(range_start)?;
            statement_number(range_end)?;
            if range_start > range_end {
                return Err("statement number range start must not exceed its end".into());
            }
            Some((range_start, range_end))
        }
        "banco" => {
            if !currencies.contains_key(range_start) {
                return Err(format!("unknown bank account {range_start}").into());
            }
            if !currencies.contains_key(range_end) {
                return Err(format!("unknown bank account {range_end}").into());
            }
            if range_start > range_end {
                return Err("bank range start must not exceed its end".into());
            }
            None
        }
        _ => return Err("selection must be numero or banco".into()),
    };
    if !valid_date(date_start) {
        return Err("invalid report start date".into());
    }
    if !valid_date(date_end) {
        return Err("invalid report end date".into());
    }
    if date_start > date_end {
        return Err("report start date must not exceed its end".into());
    }

    let mut selected: Vec<_> = statements
        .values()
        .filter(|statement| {
            let selected_by_range = match number_range {
                Some((start, end)) => {
                    statement.number.as_str() >= start && statement.number.as_str() <= end
                }
                None => {
                    statement.bank.as_str() >= range_start && statement.bank.as_str() <= range_end
                }
            };
            selected_by_range
                && statement.end_date.as_str() >= date_start
                && statement.end_date.as_str() <= date_end
        })
        .collect();
    selected.sort_by(|left, right| {
        if selection == "numero" {
            left.number
                .cmp(&right.number)
                .then_with(|| left.bank.cmp(&right.bank))
        } else {
            left.bank
                .cmp(&right.bank)
                .then_with(|| left.number.cmp(&right.number))
        }
    });
    Ok(selected)
}

pub fn relacion(
    bank_accounts_path: &Path,
    statements_path: &Path,
    selection: &str,
    range_start: &str,
    range_end: &str,
    date_start: &str,
    date_end: &str,
    currency: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let currencies = cuentas_bancos::load_currencies(bank_accounts_path)?;
    let statements = parse_statements(&fs::read(statements_path)?, &currencies)?;
    if !matches!(currency, "MN" | "US" | "-") {
        return Err("currency must be MN, US, or -".into());
    }

    let selected = select_statements(
        &statements,
        &currencies,
        selection,
        range_start,
        range_end,
        date_start,
        date_end,
    )?;
    let selected: Vec<_> = selected
        .into_iter()
        .filter(|statement| currency == "-" || statement.currency == currency)
        .collect();

    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(STATEMENT_VIEW_HEADERS)?;
    for statement in selected {
        write_statement_view_row(&mut writer, statement)?;
    }
    writer.flush()?;
    Ok(())
}

pub fn imprimir(
    bank_accounts_path: &Path,
    document_types_path: &Path,
    statements_path: &Path,
    movements_path: &Path,
    selection: &str,
    range_start: &str,
    range_end: &str,
    date_start: &str,
    date_end: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let currencies = cuentas_bancos::load_currencies(bank_accounts_path)?;
    let statements = parse_statements(&fs::read(statements_path)?, &currencies)?;
    let document_sides = tipos_documento::load_bank_sides(document_types_path)?;
    let movements = read_movements(&fs::read(movements_path)?, &statements, &document_sides)?;
    let selected = select_statements(
        &statements,
        &currencies,
        selection,
        range_start,
        range_end,
        date_start,
        date_end,
    )?;

    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(STATEMENT_DETAIL_HEADERS)?;
    for statement in selected {
        let charges = statement.charges.map(money).unwrap_or_default();
        let credits = statement.credits.map(money).unwrap_or_default();
        let opening_balance = statement.opening_balance.map(money).unwrap_or_default();
        writer.write_record([
            "ESTADO",
            statement.bank.as_str(),
            statement.number.as_str(),
            statement.currency.as_str(),
            statement.start_date.as_str(),
            statement.end_date.as_str(),
            statement.end_date.as_str(),
            opening_balance.as_str(),
            charges.as_str(),
            credits.as_str(),
            "",
            "",
            "",
            "",
            "",
            "",
            "",
            "",
        ])?;

        let statement_start = (statement.bank.clone(), statement.number.clone(), 0);
        let statement_end = (statement.bank.clone(), statement.number.clone(), u32::MAX);
        for (_, (movement, side)) in movements.rows.range(statement_start..=statement_end) {
            let amount = money(movement.amount);
            writer.write_record([
                "MOVIMIENTO",
                movement.bank.as_str(),
                movement.statement.as_str(),
                statement.currency.as_str(),
                "",
                "",
                "",
                "",
                "",
                "",
                movement.item.as_str(),
                movement.date.as_str(),
                movement.reference.as_str(),
                movement.document_type.as_str(),
                movement.document_number.as_str(),
                side.as_str(),
                amount.as_str(),
                movement.situation.as_str(),
            ])?;
        }
    }
    writer.flush()?;
    Ok(())
}

pub fn agregar_estado(
    bank_accounts_path: &Path,
    document_types_path: &Path,
    statements_path: &Path,
    movements_path: &Path,
    input: &StatementInput,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let (mut statements, document_sides) =
        load_statement_context(bank_accounts_path, document_types_path, statements_path)?;
    read_movements(&fs::read(movements_path)?, &statements, &document_sides)?;
    let currencies = cuentas_bancos::load_currencies(bank_accounts_path)?;
    let statement = parse_statement_input(input, &currencies)?;
    let key = (statement.bank.clone(), statement.number.clone());
    if statements.contains_key(&key) {
        return Err(format!("duplicate bank statement {}/{}", key.0, key.1).into());
    }
    statements.insert(key, statement);
    write_statements(&statements, out)
}

pub(super) fn registrar_importacion_sql(
    bank_accounts_path: &Path,
    document_types_path: &Path,
    statements_path: &Path,
    movements_path: &Path,
    input: &StatementInput,
    inputs: &[ImportedMovement],
    statements_out: &Path,
    movements_out: &Path,
) -> Result<(), Box<dyn Error>> {
    if inputs.is_empty() {
        return Err("statement import has no movements".into());
    }
    if statements_out == movements_out {
        return Err("statement and movement output paths must be different".into());
    }

    let (mut statements, document_sides) =
        load_statement_context(bank_accounts_path, document_types_path, statements_path)?;
    let mut movements = read_movements(&fs::read(movements_path)?, &statements, &document_sides)?;
    let currencies = cuentas_bancos::load_currencies(bank_accounts_path)?;
    let statement = parse_statement_input(input, &currencies)?;
    let key = (statement.bank.clone(), statement.number.clone());
    if key.1.parse::<u32>()? < 100 {
        return Err(
            "imported statements with movements must use a number of at least 000100".into(),
        );
    }
    if statements.contains_key(&key) {
        return Err(format!("duplicate bank statement {}/{}", key.0, key.1).into());
    }
    statements.insert(key.clone(), statement);

    let mut next_item = movements
        .rows
        .keys()
        .filter(|(existing_bank, existing_statement, _)| {
            existing_bank == &key.0 && existing_statement == &key.1
        })
        .map(|(_, _, item)| *item)
        .max()
        .unwrap_or(0);
    for input in inputs {
        next_item = next_item
            .checked_add(1)
            .filter(|item| *item <= 9999)
            .ok_or("statement movement item limit (9999) exceeded")?;
        let item = format!("{next_item:04}");
        let fields = [
            key.0.as_str(),
            key.1.as_str(),
            item.as_str(),
            input.date.as_str(),
            input.reference.as_str(),
            input.document_type.as_str(),
            input.document_number.as_str(),
            input.amount.as_str(),
        ];
        let (movement_key, mut movement, side) = parse_movement(
            fields,
            "P",
            None,
            Some(input.row_number),
            &statements,
            &document_sides,
        )?;
        movement.source_document_number = (!input.source_document_number.is_empty())
            .then(|| input.source_document_number.clone());
        movement.source_running_balance = (!input.source_running_balance.is_empty())
            .then(|| input.source_running_balance.clone());
        movements.rows.insert(movement_key, (movement, side));
    }

    let mut statements_csv = Vec::new();
    write_statements(&statements, &mut statements_csv)?;
    let mut movements_csv = Vec::new();
    write_movements(&movements.rows, &mut movements_csv)?;
    write_new_output_pair(
        statements_out,
        &statements_csv,
        movements_out,
        &movements_csv,
    )
}

pub(super) fn proyectar_tablas_sql(
    bank_accounts_path: &Path,
    document_types_path: &Path,
    statements_path: &Path,
    movements_path: &Path,
    bank: &str,
    number: &str,
    user: &str,
    created_date: &str,
    allow_duplicate_period: bool,
    ctestc_out: &Path,
    ctestd_out: &Path,
) -> Result<(), Box<dyn Error>> {
    if ctestc_out == ctestd_out {
        return Err("CTESTC and CTESTD output paths must be different".into());
    }
    if !valid_date(created_date) {
        return Err("creation date must use YYYY-MM-DD".into());
    }
    if user.trim().is_empty() {
        return Err("legacy user is required".into());
    }

    let (statements, document_sides) =
        load_statement_context(bank_accounts_path, document_types_path, statements_path)?;
    let key = (bank.to_owned(), number.to_owned());
    let statement = statements
        .get(&key)
        .ok_or_else(|| format!("bank statement {bank}/{number} not found"))?;
    let projected_number = projected_statement_number(&statements, &key, allow_duplicate_period)?;
    if number.parse::<u32>()? < 100 {
        return Err(
            "SQL projection requires an imported statement numbered 000100 or later".into(),
        );
    }
    ensure_legacy_width(bank, 18, "EC_CODBAN")?;

    let opening_balance = statement
        .opening_balance
        .ok_or("SQL projection requires a statement opening balance")?;
    let charges = statement
        .charges
        .ok_or("SQL projection requires statement charge totals")?;
    let credits = statement
        .credits
        .ok_or("SQL projection requires statement credit totals")?;
    let movements = read_movements(&fs::read(movements_path)?, &statements, &document_sides)?;
    let movement_range =
        (bank.to_owned(), number.to_owned(), 0)..=(bank.to_owned(), number.to_owned(), u32::MAX);
    let selected: Vec<_> = movements.rows.range(movement_range).collect();
    if selected.is_empty() {
        return Err("SQL projection requires at least one statement movement".into());
    }

    let mut ctestc = csv::Writer::from_writer(Vec::new());
    ctestc.write_record(CTESTC_INSERT_HEADERS)?;
    let start = legacy_date(&statement.start_date);
    let end = legacy_date(&statement.end_date);
    ctestc.write_record([
        bank,
        projected_number.as_str(),
        &start,
        &end,
        &start,
        &statement.currency,
        &money(opening_balance),
        &money(charges),
        &money(credits),
        "F",
        created_date,
        user.trim(),
        &statement.start_date,
        &statement.end_date,
        &statement.start_date,
        "A",
    ])?;
    ctestc.flush()?;
    let ctestc = ctestc.into_inner()?;

    let mut ctestd = csv::Writer::from_writer(Vec::new());
    ctestd.write_record(CTESTD_INSERT_HEADERS)?;
    for ((_, _, item_number), (movement, side)) in selected {
        if movement.situation != "P" {
            return Err(format!(
                "movement {} is not pending; the recovered SQL import writes ED_ESTADO=P",
                movement.item
            )
            .into());
        }
        if *item_number > 9999 {
            return Err(format!(
                "movement item {} exceeds the native four-digit field",
                movement.item
            )
            .into());
        }
        let reference = movement.reference.trim();
        let document_type = movement.document_type.trim();
        let document_number = movement
            .source_document_number
            .as_deref()
            .filter(|value| !value.is_empty())
            .unwrap_or(&movement.document_number)
            .trim();
        ensure_legacy_width(reference, 20, "ED_GLOSA import value")?;
        ensure_legacy_width(document_type, 2, "ED_TIPDOCB")?;
        ensure_legacy_width(document_number, 20, "ED_NUMDOCB")?;
        ensure_legacy_width(bank, 18, "ED_CODBAN")?;
        if movement.amount > 999_999_999 {
            return Err(format!(
                "movement item {} exceeds the native ED_IMPORTB N(9,2) field",
                movement.item
            )
            .into());
        }
        let item = format!("{item_number:04}");
        let date = legacy_date(&movement.date);
        ctestd.write_record([
            bank,
            projected_number.as_str(),
            &item,
            &date,
            reference,
            document_type,
            document_number,
            side,
            &statement.currency,
            &money(movement.amount),
            "P",
            "",
            "",
            "",
            "0.00",
            "",
            "",
            "",
            "",
            "",
            &movement.date,
            "",
        ])?;
    }
    ctestd.flush()?;
    let ctestd = ctestd.into_inner()?;
    write_new_output_pair(ctestc_out, &ctestc, ctestd_out, &ctestd)
}

fn projected_statement_number(
    statements: &BTreeMap<(String, String), Statement>,
    selected_key: &(String, String),
    allow_duplicate_period: bool,
) -> Result<String, Box<dyn Error>> {
    let selected = statements
        .get(selected_key)
        .ok_or("selected statement is missing")?;
    let mut number_exists = false;
    let mut maximum_number = 0u32;
    for (key, statement) in statements {
        if key == selected_key {
            continue;
        }
        if statement.bank == selected.bank
            && statement.start_date == selected.start_date
            && statement.end_date == selected.end_date
            && !allow_duplicate_period
        {
            return Err(
                "an existing statement has the same bank and date range; pass --allow-duplicate-period to confirm the legacy prompt".into(),
            );
        }
        let existing_number = statement_number(&statement.number)?;
        number_exists |= statement.number == selected.number;
        maximum_number = maximum_number.max(existing_number);
    }
    if !number_exists {
        return Ok(selected.number.clone());
    }
    let next_number = maximum_number
        .checked_add(1)
        .filter(|number| *number <= 999_999)
        .ok_or("no six-digit statement number remains")?;
    Ok(format!("{next_number:06}"))
}

fn ensure_legacy_width(value: &str, width: usize, field: &str) -> Result<(), Box<dyn Error>> {
    if value.chars().count() > width {
        return Err(format!("{field} exceeds its recovered {width}-character field width").into());
    }
    Ok(())
}

fn legacy_date(value: &str) -> String {
    format!("{}{}{}", &value[2..4], &value[5..7], &value[8..10])
}

fn write_new_output_pair(
    first_path: &Path,
    first_data: &[u8],
    second_path: &Path,
    second_data: &[u8],
) -> Result<(), Box<dyn Error>> {
    write_new_output(first_path, first_data)?;
    if let Err(error) = write_new_output(second_path, second_data) {
        let _ = fs::remove_file(first_path);
        return Err(error.into());
    }
    Ok(())
}

fn write_new_output(path: &Path, data: &[u8]) -> std::io::Result<()> {
    use std::fs::OpenOptions;
    use std::io::Write as _;

    let mut file = OpenOptions::new().write(true).create_new(true).open(path)?;
    let result = file.write_all(data).and_then(|()| file.sync_all());
    drop(file);
    if result.is_err() {
        let _ = fs::remove_file(path);
    }
    result
}

pub fn modificar_estado(
    bank_accounts_path: &Path,
    document_types_path: &Path,
    statements_path: &Path,
    movements_path: &Path,
    input: &StatementInput,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let (mut statements, document_sides) =
        load_statement_context(bank_accounts_path, document_types_path, statements_path)?;
    let key = (input.bank.clone(), input.number.clone());
    if !statements.contains_key(&key) {
        return Err(format!("bank statement {}/{} not found", key.0, key.1).into());
    }
    let currencies = cuentas_bancos::load_currencies(bank_accounts_path)?;
    let mut statement = parse_statement_input(input, &currencies)?;
    let existing = statements
        .get(&key)
        .ok_or_else(|| format!("bank statement {}/{} not found", key.0, key.1))?;
    statement.legacy_ec_user = existing.legacy_ec_user.clone();
    statement.legacy_ec_date = existing.legacy_ec_date.clone();
    statement.legacy_ec_tipori = existing.legacy_ec_tipori.clone();
    statements.insert(key, statement);
    read_movements(&fs::read(movements_path)?, &statements, &document_sides)?;
    write_statements(&statements, out)
}

pub fn eliminar_estado(
    bank_accounts_path: &Path,
    document_types_path: &Path,
    statements_path: &Path,
    movements_path: &Path,
    bank: &str,
    number: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let (mut statements, document_sides) =
        load_statement_context(bank_accounts_path, document_types_path, statements_path)?;
    let movements = read_movements(&fs::read(movements_path)?, &statements, &document_sides)?;
    let key = (bank.to_owned(), number.to_owned());
    if !statements.contains_key(&key) {
        return Err(format!("bank statement {bank}/{number} not found").into());
    }
    if movements
        .rows
        .keys()
        .any(|(movement_bank, movement_statement, _)| {
            movement_bank == bank && movement_statement == number
        })
    {
        return Err(format!("bank statement {bank}/{number} still has movements").into());
    }
    statements.remove(&key);
    write_statements(&statements, out)
}

fn add_total(total: &mut i128, amount: i128, row: usize) -> Result<(), Box<dyn Error>> {
    *total = total
        .checked_add(amount)
        .ok_or_else(|| format!("row {row}: movement total overflow"))?;
    Ok(())
}

fn movement_error(row: Option<usize>, message: &str) -> Box<dyn Error> {
    match row {
        Some(row) => format!("row {row}: {message}").into(),
        None => message.to_owned().into(),
    }
}

fn movement_item_number(item: &str, row: Option<usize>) -> Result<u32, Box<dyn Error>> {
    item.parse::<u32>()
        .ok()
        .filter(|number| *number > 0)
        .filter(|_| !item.is_empty() && item.bytes().all(|byte| byte.is_ascii_digit()))
        .ok_or_else(|| movement_error(row, "item must be a positive integer"))
}

fn movement_situation(value: &str, row: Option<usize>) -> Result<String, Box<dyn Error>> {
    let value = if value.is_empty() { "P" } else { value };
    if matches!(value, "P" | "R") {
        Ok(value.to_owned())
    } else {
        Err(movement_error(
            row,
            "situation must be P (pending) or R (manual reconciliation)",
        ))
    }
}

fn parse_movement(
    fields: [&str; 8],
    situation: &str,
    legacy_ed_ca: Option<&str>,
    row_number: Option<usize>,
    statements: &BTreeMap<(String, String), Statement>,
    document_sides: &BTreeMap<String, String>,
) -> Result<(MovementKey, Movement, String), Box<dyn Error>> {
    let [
        bank,
        number,
        item,
        date,
        reference,
        document_type,
        document_number,
        amount,
    ] = fields;
    let item_number = movement_item_number(item, row_number)?;
    let key = (bank.to_owned(), number.to_owned());
    let statement = statements.get(&key).ok_or_else(|| {
        movement_error(
            row_number,
            &format!("unknown bank statement {bank}/{number}"),
        )
    })?;
    if statement.number.parse::<u32>()? < 100 {
        return Err(movement_error(
            row_number,
            "initial statements cannot contain movements",
        ));
    }
    if !valid_date(date) {
        return Err(movement_error(row_number, "invalid movement date"));
    }
    if date < statement.start_date.as_str() || date > statement.end_date.as_str() {
        return Err(movement_error(
            row_number,
            &format!("movement date is outside statement {bank}/{number}"),
        ));
    }
    if !tipos_documento::BANK_RECONCILIATION_DOCUMENTS.contains(&document_type) {
        return Err(movement_error(
            row_number,
            &format!("unsupported bank document type {document_type}"),
        ));
    }
    let side = match legacy_ed_ca.filter(|side| !side.is_empty()) {
        Some(side @ ("D" | "H")) => side,
        Some(_) => return Err(movement_error(row_number, "legacy ED_CA must be D or H")),
        None => document_sides
            .get(document_type)
            .map(String::as_str)
            .ok_or_else(|| {
                movement_error(
                    row_number,
                    &format!("missing Table 15 document type {document_type}"),
                )
            })?,
    };
    if document_type == "CH" {
        if document_number.len() != 4 || !document_number.bytes().all(|byte| byte.is_ascii_digit())
        {
            return Err(movement_error(
                row_number,
                "cheque document number must contain its last four digits",
            ));
        }
    }
    let amount = cents(amount)
        .map_err(|error| movement_error(row_number, &format!("invalid amount: {error}")))?;
    if amount <= 0 {
        return Err(movement_error(
            row_number,
            "amount must be greater than zero",
        ));
    }
    let situation = movement_situation(situation, row_number)?;
    Ok((
        (bank.to_owned(), number.to_owned(), item_number),
        Movement {
            bank: bank.to_owned(),
            statement: number.to_owned(),
            item: item.to_owned(),
            date: date.to_owned(),
            reference: reference.to_owned(),
            document_type: document_type.to_owned(),
            document_number: document_number.to_owned(),
            source_document_number: None,
            source_running_balance: None,
            legacy_ed_ca: legacy_ed_ca.map(str::to_owned),
            amount,
            situation,
        },
        side.to_owned(),
    ))
}

fn read_movements(
    data: &[u8],
    statements: &BTreeMap<(String, String), Statement>,
    document_sides: &BTreeMap<String, String>,
) -> Result<ValidatedMovements, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let (has_situation, source_document_number, source_running_balance, legacy_ed_ca) = if headers
        .iter()
        .eq(LEGACY_MOVEMENT_HEADERS)
    {
        (false, None, None, None)
    } else if headers
        .iter()
        .take(MOVEMENT_HEADERS.len())
        .eq(MOVEMENT_HEADERS)
    {
        let mut source_document_number = None;
        let mut source_running_balance = None;
        let mut legacy_ed_ca = None;
        for (index, header) in headers.iter().enumerate().skip(MOVEMENT_HEADERS.len()) {
            match header {
                SOURCE_DOCUMENT_NUMBER_HEADER if source_document_number.is_none() => {
                    source_document_number = Some(index);
                }
                SOURCE_RUNNING_BALANCE_HEADER if source_running_balance.is_none() => {
                    source_running_balance = Some(index);
                }
                LEGACY_ED_CA_HEADER if legacy_ed_ca.is_none() => {
                    legacy_ed_ca = Some(index);
                }
                _ => {
                    return Err(format!("unsupported statement movement column {header}").into());
                }
            }
        }
        (
            true,
            source_document_number,
            source_running_balance,
            legacy_ed_ca,
        )
    } else {
        return Err(format!(
            "statement movement columns must start with {} or {}",
            LEGACY_MOVEMENT_HEADERS.join(","),
            MOVEMENT_HEADERS.join(",")
        )
        .into());
    };

    let mut rows = BTreeMap::new();
    let mut totals: BTreeMap<(String, String), MovementTotals> = BTreeMap::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let row_number = index + 2;
        let expected_fields = if has_situation { headers.len() } else { 8 };
        if row.len() != expected_fields {
            return Err(
                format!("row {row_number}: expected {expected_fields} movement fields").into(),
            );
        }
        let fields = [
            row.get(0).unwrap_or_default(),
            row.get(1).unwrap_or_default(),
            row.get(2).unwrap_or_default(),
            row.get(3).unwrap_or_default(),
            row.get(4).unwrap_or_default(),
            row.get(5).unwrap_or_default(),
            row.get(6).unwrap_or_default(),
            row.get(7).unwrap_or_default(),
        ];
        let situation = if has_situation { &row[8] } else { "P" };
        let legacy_ed_ca_value = legacy_ed_ca.map(|column| row[column].trim().to_owned());
        let (key, mut movement, side) = parse_movement(
            fields,
            situation,
            legacy_ed_ca_value.as_deref(),
            Some(row_number),
            statements,
            document_sides,
        )?;
        movement.source_document_number =
            source_document_number.map(|column| row[column].trim().to_owned());
        movement.source_running_balance =
            source_running_balance.map(|column| row[column].trim().to_owned());
        movement.legacy_ed_ca = legacy_ed_ca_value;
        if rows.contains_key(&key) {
            return Err(format!("row {row_number}: duplicate movement item {}", key.2).into());
        }
        let statement_key = (movement.bank.clone(), movement.statement.clone());
        let entry = totals.entry(statement_key).or_default();
        entry.count += 1;
        if side == "H" {
            add_total(&mut entry.charges, movement.amount, row_number)?;
        } else {
            add_total(&mut entry.credits, movement.amount, row_number)?;
        }
        rows.insert(key, (movement, side));
    }
    Ok(ValidatedMovements { rows, totals })
}

pub(super) fn movements_for_query(
    bank_accounts_path: &Path,
    document_types_path: &Path,
    statements_path: &Path,
    movements_path: &Path,
) -> Result<Vec<QueryMovement>, Box<dyn Error>> {
    let (statements, document_sides) =
        load_statement_context(bank_accounts_path, document_types_path, statements_path)?;
    let validated = read_movements(&fs::read(movements_path)?, &statements, &document_sides)?;
    let movements = validated
        .rows
        .into_values()
        .map(|(movement, side)| QueryMovement {
            bank: movement.bank,
            statement: movement.statement,
            item: movement.item,
            date: movement.date,
            document: format!("{}-{}", movement.document_type, movement.document_number),
            side,
            amount: movement.amount,
        })
        .collect();
    Ok(movements)
}

pub(super) fn statement_detail(
    bank_accounts_path: &Path,
    document_types_path: &Path,
    statements_path: &Path,
    movements_path: &Path,
    bank: &str,
    number: &str,
) -> Result<StatementDetail, Box<dyn Error>> {
    let (statements, document_sides) =
        load_statement_context(bank_accounts_path, document_types_path, statements_path)?;
    let statement = statements
        .get(&(bank.to_owned(), number.to_owned()))
        .cloned()
        .ok_or_else(|| format!("bank statement {bank}/{number} not found"))?;
    let account_number = cuentas_bancos::load_report_accounts(bank_accounts_path)?
        .into_iter()
        .find(|account| account.code == bank)
        .map(|account| account.account_number)
        .ok_or_else(|| format!("unknown bank account {bank}"))?;
    let movements = read_movements(&fs::read(movements_path)?, &statements, &document_sides)?;

    let opening_balance = statement.opening_balance.unwrap_or_default();
    let charges = statement.charges.unwrap_or_default();
    let credits = statement.credits.unwrap_or_default();
    let final_balance = opening_balance
        .checked_sub(charges)
        .and_then(|balance| balance.checked_add(credits))
        .ok_or_else(|| format!("statement {number} final balance overflow"))?;
    let mut running_balance = opening_balance;
    let mut details = Vec::new();
    for ((movement_bank, movement_number, _), (movement, side)) in movements.rows {
        if movement_bank != bank || movement_number != number {
            continue;
        }
        let (charge, credit) = if side == "H" {
            (movement.amount, 0)
        } else {
            (0, movement.amount)
        };
        running_balance = running_balance
            .checked_sub(charge)
            .and_then(|balance| balance.checked_add(credit))
            .ok_or_else(|| format!("statement {number} movement balance overflow"))?;
        details.push(StatementDetailMovement {
            item: movement.item,
            date: movement.date,
            reference: movement.reference,
            document_type: movement.document_type,
            document_number: movement.document_number,
            charge,
            credit,
            running_balance,
        });
    }

    Ok(StatementDetail {
        statement,
        account_number,
        final_balance,
        movements: details,
    })
}

fn write_movements(
    movements: &BTreeMap<MovementKey, (Movement, String)>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    let include_source_document_number = movements
        .values()
        .any(|(movement, _)| movement.source_document_number.is_some());
    let include_source_running_balance = movements
        .values()
        .any(|(movement, _)| movement.source_running_balance.is_some());
    let include_legacy_ed_ca = movements
        .values()
        .any(|(movement, _)| movement.legacy_ed_ca.is_some());
    let mut headers = MOVEMENT_HEADERS.to_vec();
    if include_source_document_number {
        headers.push(SOURCE_DOCUMENT_NUMBER_HEADER);
    }
    if include_source_running_balance {
        headers.push(SOURCE_RUNNING_BALANCE_HEADER);
    }
    if include_legacy_ed_ca {
        headers.push(LEGACY_ED_CA_HEADER);
    }
    writer.write_record(&headers)?;
    for (_, (movement, _)) in movements {
        let amount = money(movement.amount);
        let mut fields = vec![
            movement.bank.as_str(),
            movement.statement.as_str(),
            movement.item.as_str(),
            movement.date.as_str(),
            movement.reference.as_str(),
            movement.document_type.as_str(),
            movement.document_number.as_str(),
            amount.as_str(),
            movement.situation.as_str(),
        ];
        if include_source_document_number {
            fields.push(movement.source_document_number.as_deref().unwrap_or(""));
        }
        if include_source_running_balance {
            fields.push(movement.source_running_balance.as_deref().unwrap_or(""));
        }
        if include_legacy_ed_ca {
            fields.push(movement.legacy_ed_ca.as_deref().unwrap_or(""));
        }
        writer.write_record(&fields)?;
    }
    writer.flush()?;
    Ok(())
}

fn load_statement_context(
    bank_accounts_path: &Path,
    document_types_path: &Path,
    statements_path: &Path,
) -> Result<
    (
        BTreeMap<(String, String), Statement>,
        BTreeMap<String, String>,
    ),
    Box<dyn Error>,
> {
    let currencies = cuentas_bancos::load_currencies(bank_accounts_path)?;
    let statements = parse_statements(&fs::read(statements_path)?, &currencies)?;
    let document_sides = tipos_documento::load_bank_sides(document_types_path)?;
    Ok((statements, document_sides))
}

fn movement_key(bank: &str, statement: &str, item: &str) -> Result<MovementKey, Box<dyn Error>> {
    let item_number = movement_item_number(item, None)?;
    Ok((bank.to_owned(), statement.to_owned(), item_number))
}

pub fn agregar_movimiento(
    bank_accounts_path: &Path,
    document_types_path: &Path,
    statements_path: &Path,
    movements_path: &Path,
    input: &MovementInput,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let (statements, document_sides) =
        load_statement_context(bank_accounts_path, document_types_path, statements_path)?;
    let mut movements = read_movements(&fs::read(movements_path)?, &statements, &document_sides)?;
    let fields = [
        input.bank.as_str(),
        input.statement.as_str(),
        input.item.as_str(),
        input.date.as_str(),
        input.reference.as_str(),
        input.document_type.as_str(),
        input.document_number.as_str(),
        input.amount.as_str(),
    ];
    let (key, movement, side) =
        parse_movement(fields, "P", None, None, &statements, &document_sides)?;
    if movements.rows.contains_key(&key) {
        return Err(format!("duplicate movement item {}", key.2).into());
    }
    movements.rows.insert(key, (movement, side));
    write_movements(&movements.rows, out)
}

pub fn modificar_movimiento(
    bank_accounts_path: &Path,
    document_types_path: &Path,
    statements_path: &Path,
    movements_path: &Path,
    input: &MovementInput,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let (statements, document_sides) =
        load_statement_context(bank_accounts_path, document_types_path, statements_path)?;
    let mut movements = read_movements(&fs::read(movements_path)?, &statements, &document_sides)?;
    let key = movement_key(&input.bank, &input.statement, &input.item)?;
    if !movements.rows.contains_key(&key) {
        return Err(format!(
            "statement movement {}/{}/{} not found",
            input.bank, input.statement, input.item
        )
        .into());
    }
    let previous = &movements.rows[&key].0;
    let situation = previous.situation.clone();
    let preserve_source_document_number = previous.document_type == input.document_type
        && previous.document_number == input.document_number;
    let source_document_number = previous.source_document_number.clone();
    let source_running_balance = previous.source_running_balance.clone();
    let legacy_ed_ca = (previous.document_type == input.document_type)
        .then(|| previous.legacy_ed_ca.as_deref())
        .flatten();
    let fields = [
        input.bank.as_str(),
        input.statement.as_str(),
        input.item.as_str(),
        input.date.as_str(),
        input.reference.as_str(),
        input.document_type.as_str(),
        input.document_number.as_str(),
        input.amount.as_str(),
    ];
    let (updated_key, mut movement, side) = parse_movement(
        fields,
        &situation,
        legacy_ed_ca,
        None,
        &statements,
        &document_sides,
    )?;
    if preserve_source_document_number {
        movement.source_document_number = source_document_number;
    }
    movement.source_running_balance = source_running_balance;
    movements.rows.insert(updated_key, (movement, side));
    write_movements(&movements.rows, out)
}

pub fn cambiar_situacion(
    bank_accounts_path: &Path,
    document_types_path: &Path,
    statements_path: &Path,
    movements_path: &Path,
    bank: &str,
    statement: &str,
    item: &str,
    situation: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let (statements, document_sides) =
        load_statement_context(bank_accounts_path, document_types_path, statements_path)?;
    let mut movements = read_movements(&fs::read(movements_path)?, &statements, &document_sides)?;
    let key = movement_key(bank, statement, item)?;
    let movement = movements
        .rows
        .get_mut(&key)
        .map(|(movement, _)| movement)
        .ok_or_else(|| format!("statement movement {bank}/{statement}/{item} not found"))?;
    movement.situation = movement_situation(situation, None)?;
    write_movements(&movements.rows, out)
}

pub fn eliminar_movimiento(
    bank_accounts_path: &Path,
    document_types_path: &Path,
    statements_path: &Path,
    movements_path: &Path,
    bank: &str,
    statement: &str,
    item: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let (statements, document_sides) =
        load_statement_context(bank_accounts_path, document_types_path, statements_path)?;
    let mut movements = read_movements(&fs::read(movements_path)?, &statements, &document_sides)?;
    let key = movement_key(bank, statement, item)?;
    if movements.rows.remove(&key).is_none() {
        return Err(format!("statement movement {bank}/{statement}/{item} not found").into());
    }
    write_movements(&movements.rows, out)
}

pub fn verificar(
    bank_accounts_path: &Path,
    document_types_path: &Path,
    statements_path: &Path,
    movements_path: &Path,
    out: impl Write,
) -> Result<bool, Box<dyn Error>> {
    let (statements, document_sides) =
        load_statement_context(bank_accounts_path, document_types_path, statements_path)?;
    let movements = read_movements(&fs::read(movements_path)?, &statements, &document_sides)?;

    let mut balanced = true;
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(REPORT_HEADERS)?;
    for (key, statement) in statements {
        let movement_totals = movements.totals.get(&key).copied().unwrap_or_default();
        let (charges, charge_difference, credits, credit_difference, status) =
            match (statement.charges, statement.credits) {
                (Some(charges), Some(credits)) => {
                    let charge_difference = charges - movement_totals.charges;
                    let credit_difference = credits - movement_totals.credits;
                    let matches = charge_difference == 0 && credit_difference == 0;
                    balanced &= matches;
                    (
                        money(charges),
                        money(charge_difference),
                        money(credits),
                        money(credit_difference),
                        if matches { "BALANCED" } else { "DIFFERENCE" },
                    )
                }
                (None, None) => (
                    String::new(),
                    String::new(),
                    String::new(),
                    String::new(),
                    "INITIAL",
                ),
                _ => return Err("internal error: incomplete statement totals".into()),
            };
        writer.write_record([
            statement.bank,
            statement.number,
            statement.currency,
            statement.opening_balance.map(money).unwrap_or_default(),
            movement_totals.count.to_string(),
            charges,
            money(movement_totals.charges),
            charge_difference,
            credits,
            money(movement_totals.credits),
            credit_difference,
            status.to_owned(),
        ])?;
    }
    writer.flush()?;
    Ok(balanced)
}
