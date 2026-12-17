use crate::{
    contabilidad::comprobantes,
    contabilidad::importes::{cents, money},
    vouchers::{column, deleted},
};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    error::Error,
    fs,
    io::Write,
    path::Path,
};
use time::{Date, format_description};

struct Workpaper {
    month: String,
    currency: String,
    movements: Vec<Movement>,
}

struct Movement {
    date: String,
    subjournal: String,
    voucher: String,
    memo: String,
    debit: String,
    credit: String,
    financial_entity: String,
    account_number: String,
    payment_method: String,
    counterparty_name: String,
    counterparty_ruc: String,
}

struct Mapping {
    cuo: String,
    entry_number: String,
    cash_account: String,
    unit_code: String,
    cost_center: String,
    origin_currency: String,
    cash_document_type: String,
    document_series: String,
    cash_document_number: String,
    accounting_date: String,
    due_date: String,
    reference_glosa: String,
    structured_reference: String,
    transaction_number: String,
    document_type: String,
    document_number: String,
    person_name: String,
}

pub fn emitir_11(
    report: &Path,
    movement_map: &Path,
    general_tables: &Path,
    ruc: &str,
    currency: &str,
    output_dir: &Path,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate_ruc(ruc)?;
    let currency_flag = currency_flag(currency)?;
    let workpaper = load_workpaper(report, false)?;
    if workpaper.currency != currency {
        return Err(format!(
            "report currency {} does not match requested {currency}",
            workpaper.currency
        )
        .into());
    }
    if workpaper.movements.is_empty() {
        return Err("the report contains no movements".into());
    }
    let mappings = load_mappings(movement_map, false)?;
    validate_mapping_count(&mappings, workpaper.movements.len())?;
    let tables = load_general_codes(general_tables)?;
    let origin_currencies = table(&tables, "04")?;
    let cash_document_types = table(&tables, "10")?;

    let mut seen_keys = HashSet::new();
    let mut output = Vec::new();
    let period = ple_period(&workpaper.month);
    for (index, movement) in workpaper.movements.iter().enumerate() {
        let number = index + 1;
        let mapping = &mappings[&number];
        validate_cuo(&mapping.cuo)?;
        validate_entry_number(&mapping.entry_number, number)?;
        let account = required_digits(&mapping.cash_account, "cash account", 24)?.to_owned();
        let unit_code = optional_text(&mapping.unit_code, "unit code", 24)?.to_owned();
        let cost_center = optional_text(&mapping.cost_center, "cost center", 24)?.to_owned();
        let origin_currency = required_code(&mapping.origin_currency, "origin currency", 3)?;
        if !origin_currencies.contains(origin_currency) {
            return Err(format!(
                "movement {number}: origin currency {origin_currency} is not active in Table 04"
            )
            .into());
        }
        let document_type =
            required_numeric_code(&mapping.cash_document_type, "cash-book document type", 2)?;
        if !cash_document_types.contains(document_type) {
            return Err(format!(
                "movement {number}: document type {document_type} is not active in Table 10"
            )
            .into());
        }
        let serial = optional_text(&mapping.document_series, "document series", 20)?.to_owned();
        let document_number =
            optional_text(&mapping.cash_document_number, "document number", 24)?.to_owned();
        let accounting_date = optional_date(&mapping.accounting_date, "accounting date", number)?;
        let due_date = optional_date(&mapping.due_date, "due date", number)?;
        let operation_date = format_date(&movement.date, &workpaper.month, number)?;
        let description = required_text(&movement.memo, "description", 200)?.to_owned();
        let reference_glosa =
            optional_text(&mapping.reference_glosa, "reference glosa", 200)?.to_owned();
        let structured_reference =
            required_text(&mapping.structured_reference, "structured reference", 92)?.to_owned();
        let (debit, credit) = amounts(&movement.debit, &movement.credit, number, true)?;
        let key = (
            mapping.cuo.clone(),
            mapping.entry_number.clone(),
            account.clone(),
        );
        if !seen_keys.insert(key) {
            return Err(format!(
                "movement {number}: duplicate CUO, entry number, and cash account key"
            )
            .into());
        }
        append_line(
            &mut output,
            &[
                period.clone(),
                mapping.cuo.clone(),
                mapping.entry_number.clone(),
                account,
                unit_code,
                cost_center,
                origin_currency.to_owned(),
                document_type.to_owned(),
                serial,
                document_number,
                accounting_date,
                due_date,
                operation_date,
                description,
                reference_glosa,
                debit,
                credit,
                structured_reference,
                "1".to_owned(),
            ],
        );
    }

    write_output(
        &output,
        ruc,
        &workpaper.month,
        "010100",
        currency_flag,
        output_dir,
        &mut out,
    )
}

pub fn emitir_12(
    report: &Path,
    movement_map: &Path,
    general_tables: &Path,
    ruc: &str,
    output_dir: &Path,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate_ruc(ruc)?;
    let workpaper = load_workpaper(report, true)?;
    if workpaper.movements.is_empty() {
        return Err("the report contains no movements".into());
    }
    let currency_flag = currency_flag(&workpaper.currency)?;
    let mappings = load_mappings(movement_map, true)?;
    validate_mapping_count(&mappings, workpaper.movements.len())?;
    let tables = load_general_codes(general_tables)?;
    let financial_entities = table(&tables, "03")?;
    let payment_methods = table(&tables, "01")?;
    let document_types = table(&tables, "02")?;

    let mut seen_keys = HashSet::new();
    let mut output = Vec::new();
    let period = ple_period(&workpaper.month);
    for (index, movement) in workpaper.movements.iter().enumerate() {
        let number = index + 1;
        let mapping = &mappings[&number];
        validate_cuo(&mapping.cuo)?;
        validate_entry_number(&mapping.entry_number, number)?;
        let entity = required_digits(&movement.financial_entity, "financial entity", 2)?;
        if !financial_entities.contains(entity) {
            return Err(format!(
                "movement {number}: financial entity {entity} is not active in Table 03"
            )
            .into());
        }
        let account_number = required_text(&movement.account_number, "bank account number", 30)?;
        let payment_method = required_digits(&movement.payment_method, "payment method", 3)?;
        if !payment_methods.contains(payment_method) {
            return Err(format!(
                "movement {number}: payment method {payment_method} is not active in Table 01"
            )
            .into());
        }
        let date = format_date(&movement.date, &workpaper.month, number)?;
        let description = required_text(&movement.memo, "description", 200)?.to_owned();
        let transaction_number =
            required_text(&mapping.transaction_number, "transaction number", 20)?.to_owned();
        let (document_type, document_number) =
            document_identity(mapping, movement, number, document_types)?;
        let person_name = if mapping.person_name.trim().is_empty() {
            movement.counterparty_name.trim()
        } else {
            mapping.person_name.trim()
        };
        let person_name = if person_name.eq_ignore_ascii_case("varios") {
            "Varios"
        } else {
            person_name
        };
        let person_name = required_text(person_name, "counterparty name", 200)?.to_owned();
        let (debit, credit) = amounts(&movement.debit, &movement.credit, number, false)?;
        let key = (
            mapping.cuo.clone(),
            mapping.entry_number.clone(),
            entity.to_owned(),
            account_number.to_owned(),
        );
        if !seen_keys.insert(key) {
            return Err(format!(
                "movement {number}: duplicate CUO, entry number, financial entity, and account key"
            )
            .into());
        }
        append_line(
            &mut output,
            &[
                period.clone(),
                mapping.cuo.clone(),
                mapping.entry_number.clone(),
                entity.to_owned(),
                account_number.to_owned(),
                date,
                payment_method.to_owned(),
                description,
                document_type,
                document_number,
                person_name,
                transaction_number,
                debit,
                credit,
                "1".to_owned(),
            ],
        );
    }

    write_output(
        &output,
        ruc,
        &workpaper.month,
        "010200",
        currency_flag,
        output_dir,
        &mut out,
    )
}

fn load_workpaper(path: &Path, bank_report: bool) -> Result<Workpaper, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let record_type = column(&headers, "record_type")?;
    let period = column(&headers, "period")?;
    let currency = column(&headers, "currency")?;
    let date = column(&headers, "date")?;
    let subjournal = column(&headers, "subjournal")?;
    let voucher = column(&headers, "voucher")?;
    let memo = column(&headers, "memo")?;
    let debit = column(&headers, "debit")?;
    let credit = column(&headers, "credit")?;
    let scope = column(&headers, "scope")?;
    let bank_columns = if bank_report {
        Some((
            column(&headers, "financial_entity")?,
            column(&headers, "account_number")?,
            column(&headers, "payment_method")?,
            column(&headers, "counterparty_name")?,
            column(&headers, "counterparty_ruc")?,
        ))
    } else {
        None
    };

    let mut selected_month = None;
    let mut selected_currency = None;
    let mut movements = Vec::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let row_number = index + 2;
        if row.len() != headers.len() {
            return Err(format!("workpaper row {row_number}: wrong number of columns").into());
        }
        match row.get(record_type).unwrap_or_default() {
            "criteria" => {
                if selected_month.is_some() {
                    return Err("workpaper has more than one criteria row".into());
                }
                let value = row.get(period).unwrap_or_default();
                validate_month(value)?;
                let code = row.get(currency).unwrap_or_default();
                currency_flag(code)?;
                selected_month = Some(value.to_owned());
                selected_currency = Some(code.to_owned());
            }
            "movement" => {
                if row.get(scope) != Some("partial") {
                    return Err(format!(
                        "workpaper row {row_number}: movement is not marked partial"
                    )
                    .into());
                }
                let values = bank_columns.map(|(entity, account, method, name, ruc)| {
                    [entity, account, method, name, ruc]
                        .map(|index| row.get(index).unwrap_or_default().to_owned())
                });
                let [
                    financial_entity,
                    account_number,
                    payment_method,
                    counterparty_name,
                    counterparty_ruc,
                ] = values.unwrap_or_default();
                movements.push(Movement {
                    date: row.get(date).unwrap_or_default().to_owned(),
                    subjournal: row.get(subjournal).unwrap_or_default().to_owned(),
                    voucher: row.get(voucher).unwrap_or_default().to_owned(),
                    memo: row.get(memo).unwrap_or_default().to_owned(),
                    debit: row.get(debit).unwrap_or_default().to_owned(),
                    credit: row.get(credit).unwrap_or_default().to_owned(),
                    financial_entity,
                    account_number,
                    payment_method,
                    counterparty_name,
                    counterparty_ruc,
                });
            }
            "opening_balance" | "account_total" | "contra_total" | "general_total" => {}
            value => {
                return Err(
                    format!("workpaper row {row_number}: unsupported record type {value}").into(),
                );
            }
        }
    }
    let month = selected_month.ok_or("workpaper is missing its criteria row")?;
    let currency = selected_currency.ok_or("workpaper is missing its currency")?;
    for (index, movement) in movements.iter().enumerate() {
        if movement.subjournal.trim().is_empty() || movement.voucher.trim().is_empty() {
            return Err(format!("movement {}: missing voucher identity", index + 1).into());
        }
    }
    Ok(Workpaper {
        month,
        currency,
        movements,
    })
}

fn load_mappings(
    path: &Path,
    bank_report: bool,
) -> Result<BTreeMap<usize, Mapping>, Box<dyn Error>> {
    const CASH_HEADERS: [&str; 14] = [
        "movement",
        "cuo",
        "entry_number",
        "cash_account",
        "unit_code",
        "cost_center",
        "origin_currency",
        "document_type",
        "document_series",
        "document_number",
        "accounting_date",
        "due_date",
        "reference_glosa",
        "structured_reference",
    ];
    const BANK_HEADERS: [&str; 7] = [
        "movement",
        "cuo",
        "entry_number",
        "transaction_number",
        "document_type",
        "document_number",
        "person_name",
    ];
    let expected = if bank_report {
        BANK_HEADERS.as_slice()
    } else {
        CASH_HEADERS.as_slice()
    };
    let mut reader = csv::Reader::from_path(path)?;
    if reader.headers()?.iter().ne(expected.iter().copied()) {
        return Err(format!("movement map columns must be {}", expected.join(",")).into());
    }
    let mut mappings = BTreeMap::new();
    for (index, record) in reader.records().enumerate() {
        let record = record?;
        let row_number = index + 2;
        if record.len() != expected.len() {
            return Err(format!("map row {row_number}: wrong number of columns").into());
        }
        let movement = record[0]
            .parse::<usize>()
            .map_err(|_| format!("map row {row_number}: movement must be a positive row number"))?;
        if movement == 0 {
            return Err(format!("map row {row_number}: movement numbers start at 1").into());
        }
        let get = |index| record.get(index).unwrap_or_default().trim().to_owned();
        let mapping = if bank_report {
            Mapping {
                cuo: get(1),
                entry_number: get(2),
                transaction_number: get(3),
                document_type: get(4),
                document_number: get(5),
                person_name: get(6),
                ..Mapping::default()
            }
        } else {
            Mapping {
                cuo: get(1),
                entry_number: get(2),
                cash_account: get(3),
                unit_code: get(4),
                cost_center: get(5),
                origin_currency: get(6),
                cash_document_type: get(7),
                document_series: get(8),
                cash_document_number: get(9),
                accounting_date: get(10),
                due_date: get(11),
                reference_glosa: get(12),
                structured_reference: get(13),
                ..Mapping::default()
            }
        };
        if mappings.insert(movement, mapping).is_some() {
            return Err(format!("map row {row_number}: duplicate movement {movement}").into());
        }
    }
    Ok(mappings)
}

impl Default for Mapping {
    fn default() -> Self {
        Self {
            cuo: String::new(),
            entry_number: String::new(),
            cash_account: String::new(),
            unit_code: String::new(),
            cost_center: String::new(),
            origin_currency: String::new(),
            cash_document_type: String::new(),
            document_series: String::new(),
            cash_document_number: String::new(),
            accounting_date: String::new(),
            due_date: String::new(),
            reference_glosa: String::new(),
            structured_reference: String::new(),
            transaction_number: String::new(),
            document_type: String::new(),
            document_number: String::new(),
            person_name: String::new(),
        }
    }
}

fn validate_mapping_count(
    mappings: &BTreeMap<usize, Mapping>,
    movement_count: usize,
) -> Result<(), Box<dyn Error>> {
    if mappings.len() != movement_count {
        return Err(format!(
            "movement map has {} rows; workpaper has {movement_count} movements",
            mappings.len()
        )
        .into());
    }
    for number in 1..=movement_count {
        if !mappings.contains_key(&number) {
            return Err(format!("movement map is missing movement {number}").into());
        }
    }
    Ok(())
}

fn load_general_codes(path: &Path) -> Result<HashMap<String, HashSet<String>>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let table = column(&headers, "TCOD")?;
    let code = column(&headers, "TCLAVE")?;
    let deleted_column = column(&headers, "_deleted")?;
    let mut tables = HashMap::<String, HashSet<String>>::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let row_number = index + 2;
        if row.len() != headers.len() {
            return Err(format!("general-table row {row_number}: wrong number of columns").into());
        }
        if deleted(&row[deleted_column])? {
            continue;
        }
        let table_code = row[table].trim();
        let value = row[code].trim();
        if matches!(table_code, "01" | "02" | "03" | "04" | "10") && !value.is_empty() {
            tables
                .entry(table_code.to_owned())
                .or_default()
                .insert(value.to_owned());
        }
    }
    Ok(tables)
}

fn table<'a>(
    tables: &'a HashMap<String, HashSet<String>>,
    code: &str,
) -> Result<&'a HashSet<String>, Box<dyn Error>> {
    tables
        .get(code)
        .ok_or_else(|| format!("general-table export has no active Table {code} codes").into())
}

fn document_identity(
    mapping: &Mapping,
    movement: &Movement,
    number: usize,
    valid_types: &HashSet<String>,
) -> Result<(String, String), Box<dyn Error>> {
    let (kind, document) = match (
        mapping.document_type.as_str(),
        mapping.document_number.as_str(),
    ) {
        ("", "")
            if movement.counterparty_ruc.len() == 11
                && movement
                    .counterparty_ruc
                    .bytes()
                    .all(|byte| byte.is_ascii_digit()) =>
        {
            ("6".to_owned(), movement.counterparty_ruc.clone())
        }
        ("", "") => ("-".to_owned(), "-".to_owned()),
        ("-", "-") => ("-".to_owned(), "-".to_owned()),
        (kind, document) if !kind.is_empty() && !document.is_empty() => {
            (kind.to_owned(), document.to_owned())
        }
        _ => {
            return Err(format!(
                "movement {number}: document type and number must both be supplied or both be blank"
            )
            .into());
        }
    };
    if kind == "-" {
        return Ok((kind, document));
    }
    if kind.chars().count() != 1 || !valid_types.contains(&kind) {
        return Err(
            format!("movement {number}: document type {kind} is not active in Table 02").into(),
        );
    }
    let max_document_length = match kind.as_str() {
        "1" => 8,
        "4" | "7" => 12,
        "6" => 11,
        _ => 15,
    };
    let document =
        required_text(&document, "identity document number", max_document_length)?.to_owned();
    if matches!(kind.as_str(), "1" | "6" | "A")
        && !document.bytes().all(|byte| byte.is_ascii_digit())
    {
        return Err(
            format!("movement {number}: document number must be numeric for type {kind}").into(),
        );
    }
    if kind == "1" && document.len() != 8 || kind == "6" && document.len() != 11 {
        return Err(
            format!("movement {number}: invalid length for identity document type {kind}").into(),
        );
    }
    Ok((kind, document))
}

fn amounts(
    debit: &str,
    credit: &str,
    movement: usize,
    allow_both_zero: bool,
) -> Result<(String, String), Box<dyn Error>> {
    let debit_cents = nonnegative_amount(debit, "debit", movement)?;
    let credit_cents = nonnegative_amount(credit, "credit", movement)?;
    if debit_cents > 0 && credit_cents > 0 {
        return Err(format!("movement {movement}: debit and credit are exclusive").into());
    }
    if !allow_both_zero && debit_cents == 0 && credit_cents == 0 {
        return Err(format!("movement {movement}: debit and credit cannot both be zero").into());
    }
    Ok((money(debit_cents), money(credit_cents)))
}

fn nonnegative_amount(value: &str, label: &str, movement: usize) -> Result<i128, Box<dyn Error>> {
    let amount = cents(value).map_err(|error| format!("movement {movement}: {label}: {error}"))?;
    if value.trim_start().starts_with('-') || amount < 0 || amount >= 10_i128.pow(22) {
        return Err(format!(
            "movement {movement}: {label} must be between 0.00 and 99999999999999999999.99"
        )
        .into());
    }
    Ok(amount)
}

fn validate_entry_number(value: &str, movement: usize) -> Result<(), Box<dyn Error>> {
    if !(2..=10).contains(&value.chars().count())
        || !matches!(value.chars().next(), Some('A' | 'M' | 'C'))
        || !value.bytes().all(|byte| byte.is_ascii_alphanumeric())
    {
        return Err(format!(
            "movement {movement}: entry number must be 2 to 10 characters and start with A, M, or C"
        )
        .into());
    }
    validate_field(value, "entry number")
}

fn format_date(value: &str, month: &str, movement: usize) -> Result<String, Box<dyn Error>> {
    let date = parse_iso_date(value, &format!("movement {movement}: invalid date {value}"))?;
    if !value.starts_with(month) || !comprobantes::valid_date(value) {
        return Err(format!("movement {movement}: operation date is outside {month}").into());
    }
    Ok(format!(
        "{:02}/{:02}/{:04}",
        date.day(),
        u8::from(date.month()),
        date.year()
    ))
}

fn optional_date(value: &str, label: &str, movement: usize) -> Result<String, Box<dyn Error>> {
    if value.trim().is_empty() {
        return Ok(String::new());
    }
    let date = parse_iso_date(
        value,
        &format!("movement {movement}: invalid {label} {value}"),
    )?;
    if label == "accounting date" {
        let accounting_month = format!("{:04}-{:02}", date.year(), u8::from(date.month()));
        if accounting_month.as_str() > &value[..7] {
            return Err(format!(
                "movement {movement}: accounting date is after the reported month"
            )
            .into());
        }
    }
    Ok(format!(
        "{:02}/{:02}/{:04}",
        date.day(),
        u8::from(date.month()),
        date.year()
    ))
}

fn parse_iso_date(value: &str, error: &str) -> Result<Date, Box<dyn Error>> {
    if !comprobantes::valid_date(value) {
        return Err(error.to_owned().into());
    }
    let format = format_description::parse_borrowed::<3>("[year]-[month]-[day]")?;
    Date::parse(value, &format).map_err(|_| error.to_owned().into())
}

fn validate_month(month: &str) -> Result<(), Box<dyn Error>> {
    if month.len() != 7
        || month.as_bytes().get(4) != Some(&b'-')
        || !month.bytes().enumerate().all(|(index, byte)| {
            if index == 4 {
                byte == b'-'
            } else {
                byte.is_ascii_digit()
            }
        })
        || !comprobantes::valid_date(&format!("{month}-01"))
    {
        return Err("workpaper period must use YYYY-MM".into());
    }
    Ok(())
}

fn ple_period(month: &str) -> String {
    format!("{}00", month.replace('-', ""))
}

fn currency_flag(currency: &str) -> Result<&'static str, Box<dyn Error>> {
    match currency {
        "MN" => Ok("1"),
        "US" => Ok("2"),
        _ => Err("currency must be MN or US".into()),
    }
}

fn validate_ruc(ruc: &str) -> Result<(), Box<dyn Error>> {
    if ruc.len() != 11 || !ruc.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err("company RUC must contain 11 digits".into());
    }
    Ok(())
}

fn validate_cuo(cuo: &str) -> Result<(), Box<dyn Error>> {
    required_text(cuo, "CUO", 40)?;
    if cuo == "-" || cuo.contains('&') {
        return Err("CUO cannot use '-' or '&'".into());
    }
    Ok(())
}

fn required_digits<'a>(value: &'a str, label: &str, max: usize) -> Result<&'a str, Box<dyn Error>> {
    if value.is_empty() || value.len() > max || !value.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(format!("{label} must contain 1 to {max} digits").into());
    }
    Ok(value)
}

fn required_code<'a>(
    value: &'a str,
    label: &str,
    length: usize,
) -> Result<&'a str, Box<dyn Error>> {
    if value.chars().count() != length || !value.bytes().all(|byte| byte.is_ascii_alphanumeric()) {
        return Err(format!("{label} must contain {length} characters").into());
    }
    validate_field(value, label)?;
    Ok(value)
}

fn required_numeric_code<'a>(
    value: &'a str,
    label: &str,
    length: usize,
) -> Result<&'a str, Box<dyn Error>> {
    if value.len() != length || !value.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(format!("{label} must contain {length} digits").into());
    }
    Ok(value)
}

fn required_text<'a>(value: &'a str, label: &str, max: usize) -> Result<&'a str, Box<dyn Error>> {
    let value = value.trim();
    if value.is_empty() || value.chars().count() > max {
        return Err(format!("{label} must contain 1 to {max} characters").into());
    }
    validate_field(value, label)?;
    Ok(value)
}

fn optional_text<'a>(value: &'a str, label: &str, max: usize) -> Result<&'a str, Box<dyn Error>> {
    let value = value.trim();
    if value.chars().count() > max {
        return Err(format!("{label} must contain at most {max} characters").into());
    }
    validate_field(value, label)?;
    Ok(value)
}

fn validate_field(value: &str, label: &str) -> Result<(), Box<dyn Error>> {
    if value
        .chars()
        .any(|character| character.is_control() || character == '|')
    {
        return Err(format!("{label} contains a PLE delimiter or control character").into());
    }
    Ok(())
}

fn append_line(output: &mut Vec<u8>, fields: &[String]) {
    for field in fields {
        output.extend_from_slice(field.as_bytes());
        output.push(b'|');
    }
    output.extend_from_slice(b"\r\n");
}

fn write_output(
    data: &[u8],
    ruc: &str,
    month: &str,
    book_code: &str,
    currency_flag: &str,
    output_dir: &Path,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    if !output_dir.is_dir() {
        return Err(format!("output directory does not exist: {}", output_dir.display()).into());
    }
    let filename = format!(
        "LE{ruc}{}00{book_code}0011{currency_flag}1.TXT",
        month.replace('-', "")
    );
    let output_path = output_dir.join(filename);
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&output_path)?;
    if let Err(error) = file.write_all(data) {
        let _ = fs::remove_file(&output_path);
        return Err(error.into());
    }
    writeln!(out, "{}", output_path.display())?;
    Ok(())
}
