use crate::{
    contabilidad::importes::{cents, money},
    contabilidad::{
        comprobantes::{
            self,
            conversion::{SeleccionTasa, TipoConversion, TipoConversionDiaria},
        },
        cuentas_bancos, plan_de_cuentas, subdiarios, tipos_documento,
    },
    vouchers::{column, deleted},
};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

const MOVEMENT_HEADERS: [&str; 7] = [
    "movement_type",
    "movement_code",
    "description",
    "document_type",
    "legacy_created_at",
    "legacy_modified_at",
    "legacy_user",
];
const LINE_HEADERS: [&str; 7] = [
    "movement_type",
    "movement_code",
    "sequence",
    "description",
    "account",
    "side",
    "line_type",
];

type Movements = BTreeMap<(String, String), [String; 7]>;
type MovementLines = BTreeMap<(String, String, String), [String; 7]>;

pub(crate) struct BankMovementEquivalenceUpdate {
    pub(crate) line: usize,
    pub(crate) record_key: String,
    pub(crate) field: String,
    pub(crate) source_account: String,
    pub(crate) target_account: String,
}

const BANK_RECEIPT_HEADERS: [&str; 17] = [
    "date",
    "subjournal",
    "voucher",
    "bank_account",
    "movement_type",
    "movement_code",
    "conversion_type",
    "rate_date",
    "rate_selection",
    "custom_rate",
    "document_number",
    "document_date",
    "reference_annex",
    "cost_center",
    "area",
    "payment_method",
    "memo",
];
const RESERVED_VOUCHER_FIELDS: [&str; 9] = [
    "date",
    "subjournal",
    "voucher",
    "account",
    "side",
    "currency",
    "amount",
    "mn_amount",
    "us_amount",
];

fn read_records(
    path: &Path,
    label: &str,
) -> Result<(csv::StringRecord, Vec<csv::StringRecord>), Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let mut seen = HashSet::new();
    if headers
        .iter()
        .any(|header| header.is_empty() || !seen.insert(header))
    {
        return Err(format!("{label} has empty or duplicate columns").into());
    }
    let records = reader.records().collect::<Result<Vec<_>, _>>()?;
    Ok((headers, records))
}

fn record_values(headers: &csv::StringRecord, row: &csv::StringRecord) -> BTreeMap<String, String> {
    headers
        .iter()
        .zip(row.iter())
        .map(|(header, value)| {
            (
                header.to_owned(),
                if value == "-" {
                    String::new()
                } else {
                    value.to_owned()
                },
            )
        })
        .collect()
}

fn check_input_headers(
    headers: &csv::StringRecord,
    required: &[&str],
    native_columns: &HashSet<String>,
    label: &str,
) -> Result<(), Box<dyn Error>> {
    for field in required {
        if !headers.iter().any(|header| header == *field) {
            return Err(format!("{label} is missing {field}").into());
        }
    }
    for header in headers {
        if required.contains(&header)
            || (native_columns.contains(header)
                && !RESERVED_VOUCHER_FIELDS.contains(&header)
                && header != "sequence")
        {
            continue;
        }
        return Err(format!("{label} has unsupported column {header}").into());
    }
    Ok(())
}

fn selected_conversion<'a>(
    receipt: &'a BTreeMap<String, String>,
    rates: &'a Path,
) -> Result<TipoConversion<'a>, Box<dyn Error>> {
    let conversion = receipt["conversion_type"].as_str();
    let rate_date = receipt["rate_date"].as_str();
    let selection = receipt["rate_selection"].as_str();
    let custom_rate = receipt["custom_rate"].as_str();
    match conversion {
        "M" | "V" => {
            if !rate_date.is_empty() || !selection.is_empty() || !custom_rate.is_empty() {
                return Err("M/V conversion uses the voucher date only".into());
            }
            Ok(TipoConversion::Diaria {
                tasas: rates,
                tipo: TipoConversionDiaria::from_code(conversion)
                    .ok_or("conversion_type must be M, V, F, or C")?,
            })
        }
        "F" => {
            if !comprobantes::valid_date(rate_date)
                || !matches!(selection, "buy" | "sell")
                || !custom_rate.is_empty()
            {
                return Err("F conversion needs a rate date and buy or sell selection".into());
            }
            Ok(TipoConversion::Fecha {
                tasas: rates,
                fecha: rate_date,
                seleccion: SeleccionTasa::from_code(selection)
                    .ok_or("F conversion needs a rate date and buy or sell selection")?,
            })
        }
        "C" => {
            if !rate_date.is_empty() || !selection.is_empty() || custom_rate.is_empty() {
                return Err("C conversion needs a custom rate only".into());
            }
            Ok(TipoConversion::Especial { tasa: custom_rate })
        }
        _ => Err("conversion_type must be M, V, F, or C".into()),
    }
}

pub fn generar(
    receipt_path: &Path,
    concepts_path: &Path,
    journal_path: &Path,
    accounts_path: &Path,
    bank_accounts_path: &Path,
    movements_path: &Path,
    details_path: &Path,
    subjournals_path: &Path,
    bank_subjournals_path: &Path,
    document_types_path: &Path,
    rates_path: &Path,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let (receipt_headers, receipt_rows) = read_records(receipt_path, "bank receipt")?;
    let has_voucher_description = receipt_headers.len() == BANK_RECEIPT_HEADERS.len() + 1
        && receipt_headers
            .iter()
            .take(BANK_RECEIPT_HEADERS.len())
            .eq(BANK_RECEIPT_HEADERS)
        && receipt_headers.iter().last() == Some("voucher_description");
    if (receipt_headers.iter().ne(BANK_RECEIPT_HEADERS) && !has_voucher_description)
        || receipt_rows.len() != 1
    {
        return Err(format!(
            "bank receipt must contain the columns {} with optional voucher_description last, and exactly one row",
            BANK_RECEIPT_HEADERS.join(",")
        )
        .into());
    }
    let receipt = record_values(&receipt_headers, &receipt_rows[0]);
    if receipt
        .get("voucher_description")
        .is_some_and(|description| description.chars().count() > 40)
    {
        return Err("voucher_description must contain at most 40 characters".into());
    }
    validate_detail_glosa(&receipt["memo"], "bank movement glosa")?;
    let date = receipt["date"].as_str();
    let voucher = receipt["voucher"].as_str();
    let bank_code = receipt["bank_account"].as_str();
    let movement_type = receipt["movement_type"].as_str();
    let movement_code = receipt["movement_code"].as_str();
    if !comprobantes::valid_date(date)
        || voucher.is_empty()
        || bank_code.is_empty()
        || receipt["document_number"].is_empty()
        || !comprobantes::valid_date(&receipt["document_date"])
    {
        return Err(
            "bank receipt needs a valid date, voucher, bank account, and document reference".into(),
        );
    }
    validate_movement_key(movement_type, movement_code)?;

    let subjournals = subdiarios::load_names(subjournals_path)?;
    let bank_subjournals = subdiarios::load_names(bank_subjournals_path)?;
    if !subjournals.contains_key(&receipt["subjournal"])
        || !bank_subjournals.contains_key(&receipt["subjournal"])
    {
        return Err(format!(
            "bank subjournal {} must exist in Tables 02 and 42",
            receipt["subjournal"]
        )
        .into());
    }

    let movements = load_movements(movements_path)?;
    let movement = movements
        .get(&(movement_type.to_owned(), movement_code.to_owned()))
        .ok_or_else(|| format!("unknown bank movement {movement_type}/{movement_code}"))?;
    let table15_types = tipos_documento::load_names(document_types_path, "15")?;
    let bank_sides = tipos_documento::load_bank_sides(document_types_path)?;
    let document_type = &movement[3];
    if !table15_types.contains_key(document_type) {
        return Err(
            format!("bank movement uses unknown Table 15 document type {document_type}").into(),
        );
    }
    let bank_side = bank_sides
        .get(document_type)
        .ok_or_else(|| format!("bank document type {document_type} has no side"))?;
    let expected_bank_side = if movement_type == "E" { "D" } else { "H" };
    if bank_side != expected_bank_side {
        return Err(format!(
            "bank movement type {movement_type} requires Table 15 side {expected_bank_side}"
        )
        .into());
    }

    let bank_account = cuentas_bancos::load_report_accounts(bank_accounts_path)?
        .into_iter()
        .find(|bank| bank.code == bank_code)
        .ok_or_else(|| format!("unknown bank account {bank_code}"))?;
    if !matches!(bank_account.currency.as_str(), "MN" | "US")
        || bank_account.ledger_account.is_empty()
    {
        return Err(format!("bank account {bank_code} needs a currency and ledger account").into());
    }
    let accounts = plan_de_cuentas::load_account_settings(&fs::read(accounts_path)?)?;
    let bank_ledger_account = accounts.get(&bank_account.ledger_account).ok_or_else(|| {
        format!(
            "unknown bank ledger account {}",
            bank_account.ledger_account
        )
    })?;
    if bank_ledger_account.kind == crate::contabilidad::plan_de_cuentas::TipoCuenta::X {
        return Err(format!(
            "title account {} cannot receive entries",
            bank_account.ledger_account
        )
        .into());
    }
    if bank_ledger_account.bank_reconciliation != "S" {
        return Err(format!(
            "bank ledger account {} must use Table 15 document references",
            bank_account.ledger_account
        )
        .into());
    }
    let movement_lines = load_movement_lines(details_path)?;
    let selected_lines: HashMap<String, [String; 7]> = movement_lines
        .into_iter()
        .filter_map(|((kind, code, sequence), values)| {
            (kind == movement_type && code == movement_code).then_some((sequence, values))
        })
        .collect();
    if selected_lines.is_empty() {
        return Err(format!(
            "bank movement {movement_type}/{movement_code} has no account details"
        )
        .into());
    }

    let (concept_headers, concept_rows) = read_records(concepts_path, "bank concepts")?;
    if concept_rows.is_empty() {
        return Err("bank concepts have no rows".into());
    }
    if concept_rows.len() > 9_998 {
        return Err("bank voucher exceeds the 9,999-line sequence limit".into());
    }
    let mut journal_reader = csv::Reader::from_path(journal_path)?;
    let journal_headers = journal_reader.headers()?.clone();
    let mut journal_columns = HashSet::new();
    if journal_headers
        .iter()
        .any(|header| !journal_columns.insert(header.to_owned()))
    {
        return Err("journal has duplicate columns".into());
    }
    for name in [
        "date",
        "subjournal",
        "voucher",
        "currency",
        "account",
        "side",
        "amount",
    ] {
        if !journal_columns.contains(name) {
            return Err(format!("journal is missing {name} column").into());
        }
    }
    if journal_columns.contains("mn_amount") || journal_columns.contains("us_amount") {
        return Err("journal cannot use reserved bimonetary amount columns".into());
    }
    if journal_columns.contains("voucher_description") {
        return Err("voucher_description is reserved for voucher header metadata".into());
    }
    let mut receipt_native_columns = journal_columns.clone();
    receipt_native_columns.insert("voucher_description".to_owned());
    check_input_headers(
        &receipt_headers,
        &BANK_RECEIPT_HEADERS,
        &receipt_native_columns,
        "bank receipt",
    )?;
    check_input_headers(
        &concept_headers,
        &["movement_sequence", "amount_mn"],
        &journal_columns,
        "bank concepts",
    )?;
    let table06_types = tipos_documento::load_names(document_types_path, "06")?;

    let mut input_headers = csv::StringRecord::new();
    for header in &journal_headers {
        if header != "currency" {
            input_headers.push_field(header);
        }
    }
    if has_voucher_description
        && !input_headers
            .iter()
            .any(|header| header == "voucher_description")
    {
        input_headers.push_field("voucher_description");
    }
    let has_payment_method_column = input_headers
        .iter()
        .any(|header| header == "payment_method");
    if bank_ledger_account.requires_payment_method == "S" && !has_payment_method_column {
        return Err(format!(
            "journal is missing payment_method column for account {}",
            bank_account.ledger_account
        )
        .into());
    }
    comprobantes::validate_payment_method_value(
        &bank_account.ledger_account,
        bank_ledger_account.requires_payment_method == "S",
        Some(&receipt["payment_method"]),
    )
    .map_err(|error| format!("bank receipt: {error}"))?;

    let amount_column = column(&input_headers, "amount")?;
    let mut input_writer = csv::Writer::from_writer(Vec::new());
    input_writer.write_record(&input_headers)?;
    let mut single_line_counts = HashMap::<String, usize>::new();
    for (index, concept_row) in concept_rows.iter().enumerate() {
        if concept_row.len() != concept_headers.len() {
            return Err(format!(
                "bank concept row {} has the wrong number of fields",
                index + 2
            )
            .into());
        }
        let concept = record_values(&concept_headers, concept_row);
        if let Some(memo) = concept.get("memo") {
            validate_detail_glosa(memo, "bank concept glosa")?;
        }
        let line = selected_lines
            .get(&concept["movement_sequence"])
            .ok_or_else(|| {
                format!(
                    "unknown movement detail sequence {}",
                    concept["movement_sequence"]
                )
            })?;
        if line[6] == "S" {
            let count = single_line_counts
                .entry(concept["movement_sequence"].clone())
                .or_default();
            *count += 1;
            if *count > 1 {
                return Err(format!(
                    "bank movement detail sequence {} accepts one concept line",
                    concept["movement_sequence"]
                )
                .into());
            }
        } else if line[6] != "V" {
            return Err(format!("invalid bank movement line type {}", line[6]).into());
        }
        let expected_detail_side = if movement_type == "E" { "H" } else { "D" };
        if line[5] != expected_detail_side {
            return Err(format!(
                "bank movement type {movement_type} requires detail side {expected_detail_side}"
            )
            .into());
        }
        let account = accounts
            .get(&line[4])
            .ok_or_else(|| format!("unknown movement account {}", line[4]))?;
        if account.kind == crate::contabilidad::plan_de_cuentas::TipoCuenta::X {
            return Err(format!("title account {} cannot receive entries", line[4]).into());
        }
        if account.requires_payment_method == "S" && !has_payment_method_column {
            return Err(format!(
                "bank concept row {}: journal is missing payment_method column for account {}",
                index + 2,
                line[4]
            )
            .into());
        }
        comprobantes::validate_payment_method_value(
            &line[4],
            account.requires_payment_method == "S",
            concept.get("payment_method").map(String::as_str),
        )
        .map_err(|error| format!("bank concept row {}: {error}", index + 2))?;
        let amount = cents(&concept["amount_mn"])?;
        if amount <= 0 {
            return Err(
                format!("bank concept row {} amount_mn must be positive", index + 2).into(),
            );
        }
        let concept_document_type = concept
            .get("document_type")
            .map(String::as_str)
            .unwrap_or("");
        if !concept_document_type.is_empty() && !table06_types.contains_key(concept_document_type) {
            return Err(format!(
                "bank concept row {} has unknown Table 06 document type",
                index + 2
            )
            .into());
        }
        for field in ["document_date", "due_date"] {
            if let Some(value) = concept.get(field)
                && !value.is_empty()
                && !comprobantes::valid_date(value)
            {
                return Err(format!("bank concept row {} has invalid {field}", index + 2).into());
            }
        }

        let mut row = vec![String::new(); input_headers.len()];
        for (column, header) in input_headers.iter().enumerate() {
            row[column] = match header {
                "date" => date.to_owned(),
                "subjournal" => receipt["subjournal"].clone(),
                "voucher" => voucher.to_owned(),
                "voucher_description" => receipt
                    .get("voucher_description")
                    .cloned()
                    .unwrap_or_default(),
                "account" => line[4].clone(),
                "side" => line[5].clone(),
                "amount" => money(amount),
                "sequence" => format!("{:04}", index + 2),
                field => concept.get(field).cloned().unwrap_or_default(),
            };
        }
        if row[amount_column].is_empty() {
            return Err("bank concept amount was not written".into());
        }
        input_writer.write_record(row)?;
    }

    let input = input_writer.into_inner()?;
    let conversion = selected_conversion(&receipt, rates_path)?;
    let converted = comprobantes::conversion::convertir_bytes(&input, "MN", conversion)?;
    let mut converted_reader = csv::Reader::from_reader(converted.as_slice());
    let converted_headers = converted_reader.headers()?.clone();
    let mn_column = column(&converted_headers, "mn_amount")?;
    let us_column = column(&converted_headers, "us_amount")?;
    let mut total_mn = 0_i128;
    let mut total_us = 0_i128;
    let mut converted_rows = Vec::new();
    for row in converted_reader.records() {
        let row = row?;
        total_mn = total_mn
            .checked_add(cents(&row[mn_column])?)
            .ok_or("bank MN total overflow")?;
        total_us = total_us
            .checked_add(cents(&row[us_column])?)
            .ok_or("bank US total overflow")?;
        converted_rows.push(row);
    }
    if total_mn <= 0 {
        return Err("bank voucher total must be positive".into());
    }

    let mut bank_row = vec![String::new(); converted_headers.len()];
    for (index, header) in converted_headers.iter().enumerate() {
        bank_row[index] = match header {
            "date" => date.to_owned(),
            "subjournal" => receipt["subjournal"].clone(),
            "voucher" => voucher.to_owned(),
            "account" => bank_account.ledger_account.clone(),
            "side" => expected_bank_side.to_owned(),
            "annex" => bank_account.code.clone(),
            "document_type" => document_type.clone(),
            "document_number" => receipt["document_number"].clone(),
            "document_date" => receipt["document_date"].clone(),
            "reference_annex" | "cost_center" | "area" | "payment_method" | "memo" => {
                receipt.get(header).cloned().unwrap_or_default()
            }
            "sequence" => "0001".to_owned(),
            "mn_amount" => money(total_mn),
            "us_amount" => money(total_us),
            field => receipt.get(field).cloned().unwrap_or_default(),
        };
        if header != "mn_amount"
            && header != "us_amount"
            && header != "sequence"
            && header != "voucher_description"
            && !bank_row[index].is_empty()
            && !journal_columns.contains(header)
        {
            return Err(format!("journal is missing {header} column").into());
        }
    }

    let mut writer = csv::Writer::from_writer(Vec::new());
    writer.write_record(&converted_headers)?;
    writer.write_record(bank_row)?;
    for row in converted_rows {
        writer.write_record(&row)?;
    }
    out.write_all(&writer.into_inner()?)?;
    Ok(())
}

fn validate_detail_glosa(value: &str, label: &str) -> Result<(), Box<dyn Error>> {
    if value.chars().count() > 30 || value.chars().any(char::is_control) {
        return Err(format!("{label} must contain at most 30 printable characters").into());
    }
    Ok(())
}

fn load_movements(path: &Path) -> Result<Movements, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    if reader.headers()?.iter().ne(MOVEMENT_HEADERS) {
        return Err(format!(
            "bank movement columns must be {}",
            MOVEMENT_HEADERS.join(",")
        )
        .into());
    }
    let mut movements = Movements::new();
    for (index, record) in reader.records().enumerate() {
        let record = record?;
        if record.len() != MOVEMENT_HEADERS.len() {
            return Err(format!("row {}: expected seven bank movement fields", index + 2).into());
        }
        let values: [String; 7] = std::array::from_fn(|column| record[column].to_owned());
        let key = (values[0].clone(), values[1].clone());
        validate_movement_key(&key.0, &key.1)
            .map_err(|error| format!("row {}: {error}", index + 2))?;
        if movements.insert(key.clone(), values).is_some() {
            return Err(format!(
                "row {}: duplicate bank movement {}/{}",
                index + 2,
                key.0,
                key.1
            )
            .into());
        }
    }
    Ok(movements)
}

fn write_movements(movements: Movements, out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(MOVEMENT_HEADERS)?;
    for values in movements.into_values() {
        writer.write_record(values)?;
    }
    writer.flush()?;
    Ok(())
}

fn load_movement_lines(path: &Path) -> Result<MovementLines, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    if reader.headers()?.iter().ne(LINE_HEADERS) {
        return Err(format!(
            "bank movement detail columns must be {}",
            LINE_HEADERS.join(",")
        )
        .into());
    }
    let mut lines = MovementLines::new();
    for (index, record) in reader.records().enumerate() {
        let record = record?;
        if record.len() != LINE_HEADERS.len() {
            return Err(format!(
                "row {}: expected seven bank movement detail fields",
                index + 2
            )
            .into());
        }
        let values: [String; 7] = std::array::from_fn(|column| record[column].to_owned());
        let key = (values[0].clone(), values[1].clone(), values[2].clone());
        validate_movement_key(&key.0, &key.1)
            .map_err(|error| format!("row {}: {error}", index + 2))?;
        validate_sequence(&key.2).map_err(|error| format!("row {}: {error}", index + 2))?;
        if lines.insert(key.clone(), values).is_some() {
            return Err(format!(
                "row {}: duplicate bank movement detail {}/{}/{}",
                index + 2,
                key.0,
                key.1,
                key.2
            )
            .into());
        }
    }
    Ok(lines)
}

fn write_movement_lines(lines: MovementLines, out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(LINE_HEADERS)?;
    for values in lines.into_values() {
        writer.write_record(values)?;
    }
    writer.flush()?;
    Ok(())
}

pub fn inicializar_movimientos(out: impl Write) -> Result<(), Box<dyn Error>> {
    write_movements(Movements::new(), out)
}

pub fn inicializar_detalles(out: impl Write) -> Result<(), Box<dyn Error>> {
    write_movement_lines(MovementLines::new(), out)
}

fn validate_movement_key(kind: &str, code: &str) -> Result<(), Box<dyn Error>> {
    if !matches!(kind, "E" | "S")
        || code.is_empty()
        || code.len() > 2
        || !code.bytes().all(|byte| byte.is_ascii_alphanumeric())
    {
        return Err(
            "movement type must be E or S and code must contain one or two letters or digits"
                .into(),
        );
    }
    Ok(())
}

fn validate_sequence(sequence: &str) -> Result<(), Box<dyn Error>> {
    if sequence.len() != 1 || !sequence.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err("movement sequence must be one digit".into());
    }
    Ok(())
}

fn validate_movement(
    kind: &str,
    code: &str,
    description: &str,
    document_type: &str,
    document_types_path: &Path,
) -> Result<(), Box<dyn Error>> {
    validate_movement_key(kind, code)?;
    if description.trim().is_empty() || description.chars().count() > 30 {
        return Err("movement description must contain one to thirty characters".into());
    }
    if !tipos_documento::load_names(document_types_path, "15")?.contains_key(document_type) {
        return Err(format!("unknown Table 15 document type {document_type}").into());
    }
    Ok(())
}

fn validate_movement_line(
    movements: &Movements,
    kind: &str,
    code: &str,
    sequence: &str,
    description: &str,
    account: &str,
    side: &str,
    line_type: &str,
    accounts_path: &Path,
) -> Result<(), Box<dyn Error>> {
    validate_movement_key(kind, code)?;
    validate_sequence(sequence)?;
    if !movements.contains_key(&(kind.to_owned(), code.to_owned())) {
        return Err(format!("unknown bank movement {kind}/{code}").into());
    }
    if description.trim().is_empty() || description.chars().count() > 10 {
        return Err("movement detail description must contain one to ten characters".into());
    }
    let expected_side = if kind == "E" { "H" } else { "D" };
    if side != expected_side {
        return Err(format!("movement type {kind} requires side {expected_side}").into());
    }
    if !matches!(line_type, "S" | "V") {
        return Err("movement line type must be S or V".into());
    }
    let chart = plan_de_cuentas::load_account_settings(&fs::read(accounts_path)?)?;
    let account_settings = chart
        .get(account)
        .ok_or_else(|| format!("unknown movement account {account}"))?;
    if account_settings.kind == crate::contabilidad::plan_de_cuentas::TipoCuenta::X {
        return Err(format!("title account {account} cannot receive entries").into());
    }
    Ok(())
}

pub fn agregar_movimiento(
    path: &Path,
    document_types_path: &Path,
    kind: &str,
    code: &str,
    description: &str,
    document_type: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate_movement(kind, code, description, document_type, document_types_path)?;
    let mut movements = load_movements(path)?;
    let key = (kind.to_owned(), code.to_owned());
    if movements.contains_key(&key) {
        return Err(format!("bank movement {kind}/{code} already exists").into());
    }
    movements.insert(
        key,
        [
            kind.to_owned(),
            code.to_owned(),
            description.to_owned(),
            document_type.to_owned(),
            String::new(),
            String::new(),
            String::new(),
        ],
    );
    write_movements(movements, out)
}

pub fn modificar_movimiento(
    path: &Path,
    document_types_path: &Path,
    kind: &str,
    code: &str,
    description: &str,
    document_type: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate_movement(kind, code, description, document_type, document_types_path)?;
    let mut movements = load_movements(path)?;
    let current = movements
        .get_mut(&(kind.to_owned(), code.to_owned()))
        .ok_or_else(|| format!("unknown bank movement {kind}/{code}"))?;
    current[2] = description.to_owned();
    current[3] = document_type.to_owned();
    write_movements(movements, out)
}

pub fn eliminar_movimiento(
    path: &Path,
    details_path: &Path,
    kind: &str,
    code: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate_movement_key(kind, code)?;
    let mut movements = load_movements(path)?;
    let lines = load_movement_lines(details_path)?;
    if lines
        .keys()
        .any(|(line_kind, line_code, _)| line_kind == kind && line_code == code)
    {
        return Err(format!("bank movement {kind}/{code} still has account details").into());
    }
    if movements
        .remove(&(kind.to_owned(), code.to_owned()))
        .is_none()
    {
        return Err(format!("unknown bank movement {kind}/{code}").into());
    }
    write_movements(movements, out)
}

pub fn consultar_movimientos(
    path: &Path,
    query: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let movements = load_movements(path)?;
    let query = query.to_lowercase();
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(MOVEMENT_HEADERS)?;
    for values in movements.into_values().filter(|values| {
        query.is_empty()
            || values[..4]
                .iter()
                .any(|value| value.to_lowercase().contains(&query))
    }) {
        writer.write_record(values)?;
    }
    writer.flush()?;
    Ok(())
}

pub fn agregar_detalle(
    path: &Path,
    movements_path: &Path,
    accounts_path: &Path,
    kind: &str,
    code: &str,
    sequence: &str,
    description: &str,
    account: &str,
    side: &str,
    line_type: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let movements = load_movements(movements_path)?;
    validate_movement_line(
        &movements,
        kind,
        code,
        sequence,
        description,
        account,
        side,
        line_type,
        accounts_path,
    )?;
    let mut lines = load_movement_lines(path)?;
    let key = (kind.to_owned(), code.to_owned(), sequence.to_owned());
    if lines.contains_key(&key) {
        return Err(format!("bank movement detail {kind}/{code}/{sequence} already exists").into());
    }
    lines.insert(
        key,
        [
            kind.to_owned(),
            code.to_owned(),
            sequence.to_owned(),
            description.to_owned(),
            account.to_owned(),
            side.to_owned(),
            line_type.to_owned(),
        ],
    );
    write_movement_lines(lines, out)
}

pub fn modificar_detalle(
    path: &Path,
    movements_path: &Path,
    accounts_path: &Path,
    kind: &str,
    code: &str,
    sequence: &str,
    description: &str,
    account: &str,
    side: &str,
    line_type: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let movements = load_movements(movements_path)?;
    validate_movement_line(
        &movements,
        kind,
        code,
        sequence,
        description,
        account,
        side,
        line_type,
        accounts_path,
    )?;
    let mut lines = load_movement_lines(path)?;
    let current = lines
        .get_mut(&(kind.to_owned(), code.to_owned(), sequence.to_owned()))
        .ok_or_else(|| format!("unknown bank movement detail {kind}/{code}/{sequence}"))?;
    current[3] = description.to_owned();
    current[4] = account.to_owned();
    current[5] = side.to_owned();
    current[6] = line_type.to_owned();
    write_movement_lines(lines, out)
}

pub(crate) fn aplicar_equivalencias_detalles(
    path: &Path,
    source_accounts_path: &Path,
    target_accounts_path: &Path,
    updates: &[BankMovementEquivalenceUpdate],
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut lines = load_movement_lines(path)?;
    let source_accounts = plan_de_cuentas::load_account_settings(&fs::read(source_accounts_path)?)?;

    for update in updates {
        if update.field != "account" {
            return Err(format!(
                "row {}: unsupported bank movement detail field {}",
                update.line, update.field
            )
            .into());
        }
        let key_parts: Vec<_> = update.record_key.split('/').collect();
        if key_parts.len() != 3 {
            return Err(format!(
                "row {}: bank movement detail record_key must be MOVEMENT_TYPE/MOVEMENT_CODE/SEQUENCE",
                update.line
            )
            .into());
        }
        let key = (
            key_parts[0].to_owned(),
            key_parts[1].to_owned(),
            key_parts[2].to_owned(),
        );
        let current = lines.get_mut(&key).ok_or_else(|| {
            format!(
                "row {}: unknown bank movement detail {}/{}/{}",
                update.line, key.0, key.1, key.2
            )
        })?;
        if current[4] != update.source_account {
            return Err(format!(
                "row {}: source_account does not match bank movement detail {}/{}/{}",
                update.line, key.0, key.1, key.2
            )
            .into());
        }
        let source = source_accounts.get(&current[4]).ok_or_else(|| {
            format!(
                "row {}: source account {} is not in the source chart",
                update.line, current[4]
            )
        })?;
        if source.kind == crate::contabilidad::plan_de_cuentas::TipoCuenta::X {
            return Err(format!(
                "row {}: source account {} is a title account",
                update.line, current[4]
            )
            .into());
        }
        current[4] = update.target_account.clone();
    }

    let target_accounts = plan_de_cuentas::load_account_settings(&fs::read(target_accounts_path)?)?;
    for (key, values) in &lines {
        let target = target_accounts.get(&values[4]).ok_or_else(|| {
            format!(
                "bank movement detail {}/{}/{} references unknown target account {}",
                key.0, key.1, key.2, values[4]
            )
        })?;
        if target.kind == crate::contabilidad::plan_de_cuentas::TipoCuenta::X {
            return Err(format!(
                "bank movement detail {}/{}/{} references title target account {}",
                key.0, key.1, key.2, values[4]
            )
            .into());
        }
    }
    write_movement_lines(lines, out)
}

pub fn eliminar_detalle(
    path: &Path,
    kind: &str,
    code: &str,
    sequence: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate_movement_key(kind, code)?;
    validate_sequence(sequence)?;
    let mut lines = load_movement_lines(path)?;
    if lines
        .remove(&(kind.to_owned(), code.to_owned(), sequence.to_owned()))
        .is_none()
    {
        return Err(format!("unknown bank movement detail {kind}/{code}/{sequence}").into());
    }
    write_movement_lines(lines, out)
}

pub fn consultar_detalles(
    path: &Path,
    kind: &str,
    code: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate_movement_key(kind, code)?;
    let lines = load_movement_lines(path)?;
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(LINE_HEADERS)?;
    for values in lines
        .into_values()
        .filter(|values| values[0] == kind && values[1] == code)
    {
        writer.write_record(values)?;
    }
    writer.flush()?;
    Ok(())
}

pub fn importar_movimientos(path: &Path, out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let deleted_column = column(&headers, "_deleted")?;
    let movement_type = column(&headers, "CTIPMOV")?;
    let movement_code = column(&headers, "CCODMOV")?;
    let description = column(&headers, "CDESMOV")?;
    let document_type = column(&headers, "CTIPDOC")?;
    let created_at = column(&headers, "CFECCRE")?;
    let modified_at = column(&headers, "CFECMOD")?;
    let user = column(&headers, "CUSER")?;
    let mut movements = BTreeMap::new();

    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let row_number = index + 2;
        if row.len() != headers.len() {
            return Err(format!("row {row_number}: wrong number of CBC columns").into());
        }
        if deleted(&row[deleted_column])? {
            continue;
        }
        let kind = row[movement_type].trim().to_owned();
        let code = row[movement_code].trim().to_owned();
        if !matches!(kind.as_str(), "E" | "S")
            || code.is_empty()
            || code.len() > 2
            || !code.bytes().all(|byte| byte.is_ascii_alphanumeric())
            || row[description].trim().is_empty()
            || row[document_type].trim().is_empty()
        {
            return Err(format!("row {row_number}: invalid bank movement key").into());
        }
        let values = [
            kind.clone(),
            code.clone(),
            row[description].trim_end().to_owned(),
            row[document_type].trim().to_owned(),
            row[created_at].to_owned(),
            row[modified_at].to_owned(),
            row[user].to_owned(),
        ];
        if movements
            .insert((kind.clone(), code.clone()), values)
            .is_some()
        {
            return Err(format!("row {row_number}: duplicate bank movement {kind}/{code}").into());
        }
    }

    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(MOVEMENT_HEADERS)?;
    for values in movements.into_values() {
        writer.write_record(values)?;
    }
    writer.flush()?;
    Ok(())
}

pub fn importar_detalles(path: &Path, out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let deleted_column = column(&headers, "_deleted")?;
    let movement_type = column(&headers, "DTIPMOV")?;
    let movement_code = column(&headers, "DCODMOV")?;
    let sequence = column(&headers, "DSECUE")?;
    let description = column(&headers, "DDESCRI")?;
    let account = column(&headers, "DCUENTA")?;
    let side = column(&headers, "DDH")?;
    let line_type = column(&headers, "DTIPLIN")?;
    let mut lines = BTreeMap::new();

    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let row_number = index + 2;
        if row.len() != headers.len() {
            return Err(format!("row {row_number}: wrong number of CBD columns").into());
        }
        if deleted(&row[deleted_column])? {
            continue;
        }
        let kind = row[movement_type].trim().to_owned();
        let code = row[movement_code].trim().to_owned();
        let number = row[sequence].trim().to_owned();
        let expected_side = if kind == "E" { "H" } else { "D" };
        if !matches!(kind.as_str(), "E" | "S")
            || code.is_empty()
            || code.len() > 2
            || !code.bytes().all(|byte| byte.is_ascii_alphanumeric())
            || number.is_empty()
            || number.len() > 1
            || !number.bytes().all(|byte| byte.is_ascii_digit())
            || row[description].trim().is_empty()
            || row[account].trim().is_empty()
            || row[side].trim() != expected_side
            || !matches!(row[line_type].trim(), "S" | "V")
        {
            return Err(format!("row {row_number}: invalid bank movement detail key").into());
        }
        let values = [
            kind.clone(),
            code.clone(),
            number.clone(),
            row[description].trim_end().to_owned(),
            row[account].trim().to_owned(),
            row[side].trim().to_owned(),
            row[line_type].trim().to_owned(),
        ];
        if lines
            .insert((kind.clone(), code.clone(), number.clone()), values)
            .is_some()
        {
            return Err(format!(
                "row {row_number}: duplicate bank movement detail {kind}/{code}/{number}"
            )
            .into());
        }
    }

    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(LINE_HEADERS)?;
    for values in lines.into_values() {
        writer.write_record(values)?;
    }
    writer.flush()?;
    Ok(())
}
