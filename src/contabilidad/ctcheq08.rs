use crate::{
    contabilidad::{ctcheq01, plan_de_cuentas},
    vouchers::{column, deleted},
};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

const HEADERS: [&str; 4] = ["code", "account", "side", "name"];
const DETAIL_REQUIRED: [&str; 2] = ["concept_code", "amount"];
const RESERVED_DETAIL_FIELDS: [&str; 10] = [
    "date",
    "subjournal",
    "voucher",
    "currency",
    "account",
    "side",
    "amount",
    "mn_amount",
    "us_amount",
    "sequence",
];
const MAX_CONCEPT_NAME: usize = 36;

type Concepts = BTreeMap<String, [String; 4]>;

pub(crate) struct AutomaticChequeEquivalenceUpdate {
    pub(crate) line: usize,
    pub(crate) record_key: String,
    pub(crate) field: String,
    pub(crate) source_account: String,
    pub(crate) target_account: String,
}

fn validate_code(code: &str) -> Result<(), Box<dyn Error>> {
    if code.is_empty() || code.len() > 8 || !code.bytes().all(|byte| byte.is_ascii_alphanumeric()) {
        return Err("Table 60 code must contain one to eight letters or digits".into());
    }
    Ok(())
}

fn validate_concept(
    values: &[String; 4],
    accounts: &HashMap<String, plan_de_cuentas::AccountSettings>,
) -> Result<(), Box<dyn Error>> {
    validate_code(&values[0])?;
    let account = accounts
        .get(&values[1])
        .ok_or_else(|| format!("unknown Table 60 account {}", values[1]))?;
    if account.kind == crate::contabilidad::plan_de_cuentas::TipoCuenta::X {
        return Err(format!("title account {} cannot receive cheque entries", values[1]).into());
    }
    if account.registration_mode != plan_de_cuentas::ModoRegistroCuenta::Manual {
        return Err(format!(
            "Table 60 account {} must use manual registration",
            values[1]
        )
        .into());
    }
    if !matches!(values[2].as_str(), "D" | "H") {
        return Err("Table 60 side must be D or H".into());
    }
    if values[3].trim().is_empty() || values[3].chars().count() > MAX_CONCEPT_NAME {
        return Err("Table 60 concept name must contain one to 36 characters".into());
    }
    Ok(())
}

fn load(data: &[u8], accounts: &[u8]) -> Result<Concepts, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    if reader.headers()?.iter().ne(HEADERS) {
        return Err("Table 60 CSV columns must be code,account,side,name".into());
    }
    let chart = plan_de_cuentas::load_account_settings(accounts)?;
    let mut concepts = Concepts::new();
    for (index, record) in reader.records().enumerate() {
        let record = record?;
        if record.len() != HEADERS.len() {
            return Err(format!("row {}: expected four Table 60 fields", index + 2).into());
        }
        let values: [String; 4] = std::array::from_fn(|column| record[column].to_owned());
        validate_concept(&values, &chart).map_err(|error| format!("row {}: {error}", index + 2))?;
        if concepts.insert(values[0].clone(), values.clone()).is_some() {
            return Err(format!("row {}: duplicate Table 60 code {}", index + 2, values[0]).into());
        }
    }
    Ok(concepts)
}

fn write(concepts: Concepts, out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(HEADERS)?;
    for values in concepts.into_values() {
        writer.write_record(values)?;
    }
    writer.flush()?;
    Ok(())
}

pub fn inicializar(out: impl Write) -> Result<(), Box<dyn Error>> {
    write(Concepts::new(), out)
}

pub fn importar(
    legacy_path: &Path,
    accounts_path: &Path,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let data = fs::read(legacy_path)?;
    let chart = plan_de_cuentas::load_account_settings(&fs::read(accounts_path)?)?;
    let mut reader = csv::Reader::from_reader(data.as_slice());
    let headers = reader.headers()?.clone();
    let deleted_column = column(&headers, "_deleted")?;
    let table_column = column(&headers, "TCOD")?;
    let code_column = column(&headers, "TCLAVE")?;
    let description_column = column(&headers, "TDESCRI")?;
    let mut concepts = Concepts::new();

    for (index, record) in reader.records().enumerate() {
        let record = record?;
        let row_number = index + 2;
        if record.len() != headers.len() {
            return Err(format!("row {row_number}: wrong number of Table 60 columns").into());
        }
        if deleted(&record[deleted_column])? || record[table_column].trim() != "60" {
            continue;
        }
        let code = record[code_column].trim().to_owned();
        let description = record[description_column].trim_end();
        let chars: Vec<_> = description.chars().collect();
        if chars.len() < 25 {
            return Err(format!(
                "row {row_number}: Table 60 description is shorter than 25 characters"
            )
            .into());
        }
        let account: String = chars[..14].iter().collect::<String>().trim().to_owned();
        let side = chars[14].to_string();
        let name: String = chars[24..].iter().collect::<String>().trim().to_owned();
        let values = [code, account, side, name];
        validate_concept(&values, &chart).map_err(|error| format!("row {row_number}: {error}"))?;
        if concepts.insert(values[0].clone(), values.clone()).is_some() {
            return Err(format!("row {row_number}: duplicate Table 60 code {}", values[0]).into());
        }
    }
    write(concepts, out)
}

pub fn agregar(
    path: &Path,
    accounts_path: &Path,
    code: &str,
    account: &str,
    side: &str,
    name: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let chart_data = fs::read(accounts_path)?;
    let chart = plan_de_cuentas::load_account_settings(&chart_data)?;
    let mut concepts = load(&fs::read(path)?, &chart_data)?;
    let values = [
        code.to_owned(),
        account.to_owned(),
        side.to_owned(),
        name.to_owned(),
    ];
    validate_concept(&values, &chart)?;
    if concepts.insert(code.to_owned(), values).is_some() {
        return Err(format!("Table 60 code {code} already exists").into());
    }
    write(concepts, out)
}

pub fn modificar(
    path: &Path,
    accounts_path: &Path,
    code: &str,
    account: &str,
    side: &str,
    name: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let chart_data = fs::read(accounts_path)?;
    let chart = plan_de_cuentas::load_account_settings(&chart_data)?;
    let mut concepts = load(&fs::read(path)?, &chart_data)?;
    let values = [
        code.to_owned(),
        account.to_owned(),
        side.to_owned(),
        name.to_owned(),
    ];
    validate_concept(&values, &chart)?;
    let current = concepts
        .get_mut(code)
        .ok_or_else(|| format!("unknown Table 60 code {code}"))?;
    *current = values;
    write(concepts, out)
}

pub(crate) fn aplicar_equivalencias(
    path: &Path,
    source_accounts_path: &Path,
    target_accounts_path: &Path,
    updates: &[AutomaticChequeEquivalenceUpdate],
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let source_accounts = fs::read(source_accounts_path)?;
    let target_chart = plan_de_cuentas::load_account_settings(&fs::read(target_accounts_path)?)?;
    let mut concepts = load(&fs::read(path)?, &source_accounts)?;
    for update in updates {
        if update.field != "account" {
            return Err(format!(
                "row {}: unsupported automatic-cheque account field {}",
                update.line, update.field
            )
            .into());
        }
        let concept = concepts.get_mut(&update.record_key).ok_or_else(|| {
            format!(
                "row {}: unknown Table 60 concept {}",
                update.line, update.record_key
            )
        })?;
        if concept[1] != update.source_account {
            return Err(format!(
                "row {}: source_account does not match Table 60 concept {}",
                update.line, update.record_key
            )
            .into());
        }
        concept[1] = update.target_account.clone();
    }
    for (code, concept) in &concepts {
        validate_concept(concept, &target_chart)
            .map_err(|error| format!("Table 60 concept {code}: {error}"))?;
    }
    write(concepts, out)
}

pub fn eliminar(
    path: &Path,
    accounts_path: &Path,
    code: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate_code(code)?;
    let mut concepts = load(&fs::read(path)?, &fs::read(accounts_path)?)?;
    if concepts.remove(code).is_none() {
        return Err(format!("unknown Table 60 code {code}").into());
    }
    write(concepts, out)
}

pub fn consultar(
    path: &Path,
    accounts_path: &Path,
    query: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let concepts = load(&fs::read(path)?, &fs::read(accounts_path)?)?;
    let query = query.to_lowercase();
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(HEADERS)?;
    for values in concepts.into_values().filter(|values| {
        query.is_empty()
            || values
                .iter()
                .any(|value| value.to_lowercase().contains(&query))
    }) {
        writer.write_record(values)?;
    }
    writer.flush()?;
    Ok(())
}

fn build_details(
    detail_path: &Path,
    concepts_path: &Path,
    journal_path: &Path,
    accounts_path: &Path,
) -> Result<Vec<u8>, Box<dyn Error>> {
    let chart_data = fs::read(accounts_path)?;
    let accounts = plan_de_cuentas::load_account_settings(&chart_data)?;
    let concepts = load(&fs::read(concepts_path)?, &chart_data)?;
    let (input_headers, input_rows) = read_detail_records(detail_path)?;
    let mut journal_reader = csv::Reader::from_path(journal_path)?;
    let journal_headers = journal_reader.headers()?.clone();
    let mut journal_columns = HashSet::new();
    journal_columns.extend(journal_headers.iter().map(str::to_owned));

    for header in &input_headers {
        if DETAIL_REQUIRED.contains(&header) {
            continue;
        }
        if !journal_columns.contains(header) || RESERVED_DETAIL_FIELDS.contains(&header) {
            return Err(format!("cheque concept details have unsupported column {header}").into());
        }
    }
    if !journal_columns.contains("memo") {
        return Err("journal needs a memo column to preserve Table 60 cheque concepts".into());
    }
    let concept_code_column = column(&input_headers, "concept_code")?;
    let amount_column = column(&input_headers, "amount")?;
    let memo_column = input_headers.iter().position(|field| field == "memo");
    let mut native_headers = csv::StringRecord::new();
    native_headers.push_field("account");
    native_headers.push_field("side");
    native_headers.push_field("amount");
    for header in &input_headers {
        if header != "concept_code" && header != "amount" {
            native_headers.push_field(header);
        }
    }
    if !input_headers.iter().any(|header| header == "memo") {
        native_headers.push_field("memo");
    }

    let mut writer = csv::Writer::from_writer(Vec::new());
    writer.write_record(&native_headers)?;
    if input_rows.is_empty() {
        return Err("automatic cheque details have no rows".into());
    }
    for (index, row) in input_rows.iter().enumerate() {
        let concept_code = &row[concept_code_column];
        let concept = concepts
            .get(concept_code)
            .ok_or_else(|| format!("row {}: unknown Table 60 concept {concept_code}", index + 2))?;
        let account = accounts
            .get(&concept[1])
            .ok_or_else(|| format!("row {}: unknown Table 60 account {}", index + 2, concept[1]))?;
        if account.registration_mode != plan_de_cuentas::ModoRegistroCuenta::Manual
            || account.kind == crate::contabilidad::plan_de_cuentas::TipoCuenta::X
        {
            return Err(format!(
                "row {}: Table 60 account {} must be a manual posting account",
                index + 2,
                concept[1]
            )
            .into());
        }
        let mut output = vec![String::new(); native_headers.len()];
        for (column, header) in native_headers.iter().enumerate() {
            output[column] = match header {
                "account" => concept[1].clone(),
                "side" => concept[2].clone(),
                "amount" => row[amount_column].to_owned(),
                "memo" => {
                    let entered = memo_column.map(|position| &row[position]).unwrap_or("");
                    if entered.is_empty() {
                        concept[3].clone()
                    } else {
                        entered.to_owned()
                    }
                }
                field => input_headers
                    .iter()
                    .position(|input| input == field)
                    .map(|position| row[position].to_owned())
                    .unwrap_or_default(),
            };
        }
        writer.write_record(output)?;
    }
    Ok(writer.into_inner()?)
}

fn read_detail_records(
    path: &Path,
) -> Result<(csv::StringRecord, Vec<csv::StringRecord>), Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let mut seen = HashSet::new();
    if headers
        .iter()
        .any(|header| header.is_empty() || !seen.insert(header))
    {
        return Err("automatic cheque details have empty or duplicate columns".into());
    }
    for required in DETAIL_REQUIRED {
        if !headers.iter().any(|header| header == required) {
            return Err(format!("automatic cheque details are missing {required}").into());
        }
    }
    let rows = reader.records().collect::<Result<Vec<_>, _>>()?;
    if rows.iter().any(|row| row.len() != headers.len()) {
        return Err("automatic cheque details have a row with the wrong number of fields".into());
    }
    Ok((headers, rows))
}

pub fn generar(
    receipt_path: &Path,
    details_path: &Path,
    concepts_path: &Path,
    journal_path: &Path,
    accounts_path: &Path,
    bank_accounts_path: &Path,
    subjournals_path: &Path,
    document_types_path: &Path,
    rates_path: &Path,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let details = build_details(details_path, concepts_path, journal_path, accounts_path)?;
    ctcheq01::generar_desde_datos(
        receipt_path,
        &details,
        journal_path,
        accounts_path,
        bank_accounts_path,
        subjournals_path,
        document_types_path,
        rates_path,
        out,
    )
}
