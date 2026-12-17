use crate::{
    contabilidad::importes::cents,
    contabilidad::{balance_comprobacion, balance_general_analitico, ganancias_perdidas},
    vouchers::column,
};
use std::{
    collections::{BTreeMap, HashMap},
    error::Error,
    io::Write,
    path::Path,
};

const CONFIG_HEADERS: [&str; 5] = [
    "ratio_code",
    "ratio_description",
    "item_sequence",
    "formula",
    "item_description",
];
const REPORT_HEADERS: [&str; 10] = [
    "record_type",
    "parity",
    "period",
    "currency",
    "ratio_code",
    "ratio_description",
    "item_sequence",
    "formula",
    "item_description",
    "value",
];

#[derive(Clone)]
struct Item {
    sequence: String,
    formula: String,
    description: String,
    value: f64,
}

struct Ratio {
    description: String,
    items: BTreeMap<String, Item>,
}

pub fn crear(out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(CONFIG_HEADERS)?;
    writer.flush()?;
    Ok(())
}

pub fn listar(path: &Path, out: impl Write) -> Result<(), Box<dyn Error>> {
    escribir_configuracion(load(path)?, out)
}

pub fn consultar(path: &Path, query: &str, out: impl Write) -> Result<(), Box<dyn Error>> {
    let query = query.to_lowercase();
    let ratios = load(path)?;
    escribir_configuracion(
        ratios.into_iter().filter(|(code, ratio)| {
            query.is_empty()
                || code.to_lowercase().contains(&query)
                || ratio.description.to_lowercase().contains(&query)
                || ratio.items.values().any(|item| {
                    item.description.to_lowercase().contains(&query)
                        || item.formula.to_lowercase().contains(&query)
                })
        }),
        out,
    )
}

pub fn agregar(
    path: &Path,
    code: &str,
    description: &str,
    sequence: &str,
    formula: &str,
    item_description: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate_code(code)?;
    validate_description(description, "ratio")?;
    validate_item(sequence, formula, item_description)?;
    let mut ratios = load(path)?;
    let ratio = ratios.entry(code.to_owned()).or_insert_with(|| Ratio {
        description: description.to_owned(),
        items: BTreeMap::new(),
    });
    if ratio.description != description {
        return Err(format!("ratio {code} already has a different description").into());
    }
    if ratio.items.contains_key(sequence) {
        return Err(format!("ratio {code} already has item {sequence}").into());
    }
    ratio.items.insert(
        sequence.to_owned(),
        Item {
            sequence: sequence.to_owned(),
            formula: formula.to_owned(),
            description: item_description.to_owned(),
            value: 0.0,
        },
    );
    escribir_configuracion(ratios, out)
}

pub fn modificar_item(
    path: &Path,
    code: &str,
    sequence: &str,
    formula: &str,
    item_description: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate_code(code)?;
    validate_item(sequence, formula, item_description)?;
    let mut ratios = load(path)?;
    let item = ratios
        .get_mut(code)
        .and_then(|ratio| ratio.items.get_mut(sequence))
        .ok_or_else(|| format!("unknown ratio item {code}/{sequence}"))?;
    item.formula = formula.to_owned();
    item.description = item_description.to_owned();
    escribir_configuracion(ratios, out)
}

pub fn eliminar(path: &Path, code: &str, out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut ratios = load(path)?;
    if ratios.remove(code).is_none() {
        return Err(format!("unknown ratio {code}").into());
    }
    escribir_configuracion(ratios, out)
}

pub fn eliminar_item(
    path: &Path,
    code: &str,
    sequence: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut ratios = load(path)?;
    let ratio = ratios
        .get_mut(code)
        .ok_or_else(|| format!("unknown ratio {code}"))?;
    if ratio.items.remove(sequence).is_none() {
        return Err(format!("unknown ratio item {code}/{sequence}").into());
    }
    if ratio.items.is_empty() {
        ratios.remove(code);
    }
    escribir_configuracion(ratios, out)
}

pub fn emitir(
    configuration: &Path,
    periods: &Path,
    states: &Path,
    journal: &Path,
    accounts: &Path,
    rates: &Path,
    formats: &Path,
    month: &str,
    currency: &str,
    cost_centers: Option<&Path>,
    annexes: Option<&Path>,
    document_types: Option<&Path>,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut ratios = load(configuration)?;
    if ratios.is_empty() {
        return Err("at least one ratio is required".into());
    }
    let values = load_operand_values(
        periods,
        states,
        journal,
        accounts,
        rates,
        formats,
        month,
        currency,
        cost_centers,
        annexes,
        document_types,
    )?;

    let mut writer = csv::Writer::from_writer(Vec::new());
    writer.write_record(REPORT_HEADERS)?;
    writer.write_record([
        "criteria", "partial", month, currency, "", "", "", "", "", "",
    ])?;
    for (code, ratio) in &mut ratios {
        let mut item_values = HashMap::<String, f64>::new();
        for item in ratio.items.values_mut() {
            item.value = evaluate_formula(&item.formula, &values, &item_values)?;
            if !item.value.is_finite() {
                return Err(format!("ratio {code} item {} is not finite", item.sequence).into());
            }
            item_values.insert(item.sequence.clone(), item.value);
            writer.write_record([
                "ratio_item".to_owned(),
                "partial".to_owned(),
                month.to_owned(),
                currency.to_owned(),
                code.clone(),
                ratio.description.clone(),
                item.sequence.clone(),
                item.formula.clone(),
                item.description.clone(),
                format!("{:.6}", item.value),
            ])?;
        }
    }
    writer.flush()?;
    out.write_all(&writer.into_inner()?)?;
    Ok(())
}

fn load(path: &Path) -> Result<BTreeMap<String, Ratio>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    if headers.iter().ne(CONFIG_HEADERS) {
        return Err("ratio CSV columns must be ratio_code,ratio_description,item_sequence,formula,item_description".into());
    }
    let code = column(&headers, "ratio_code")?;
    let description = column(&headers, "ratio_description")?;
    let sequence = column(&headers, "item_sequence")?;
    let formula = column(&headers, "formula")?;
    let item_description = column(&headers, "item_description")?;
    let mut ratios = BTreeMap::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let row_number = index + 2;
        let code = row[code].to_owned();
        let description = row[description].to_owned();
        let sequence = row[sequence].to_owned();
        let formula = row[formula].to_owned();
        let item_description = row[item_description].to_owned();
        validate_code(&code).map_err(|error| format!("row {row_number}: {error}"))?;
        validate_description(&description, "ratio")
            .map_err(|error| format!("row {row_number}: {error}"))?;
        validate_item(&sequence, &formula, &item_description)
            .map_err(|error| format!("row {row_number}: {error}"))?;
        let ratio = ratios.entry(code.clone()).or_insert_with(|| Ratio {
            description: description.clone(),
            items: BTreeMap::new(),
        });
        if ratio.description != description {
            return Err(
                format!("row {row_number}: ratio {code} has inconsistent descriptions").into(),
            );
        }
        if ratio
            .items
            .insert(
                sequence.clone(),
                Item {
                    sequence: sequence.clone(),
                    formula,
                    description: item_description,
                    value: 0.0,
                },
            )
            .is_some()
        {
            return Err(format!("row {row_number}: duplicate ratio item {code}/{sequence}").into());
        }
    }
    Ok(ratios)
}

fn validate_code(code: &str) -> Result<(), Box<dyn Error>> {
    if code.is_empty() || code.len() > 8 || !code.bytes().all(|byte| byte.is_ascii_alphanumeric()) {
        return Err("ratio code must contain one to eight ASCII letters or digits".into());
    }
    Ok(())
}

fn validate_description(value: &str, label: &str) -> Result<(), Box<dyn Error>> {
    if value.trim().is_empty() || value.chars().count() > 120 {
        return Err(format!("{label} description must contain 1 to 120 characters").into());
    }
    Ok(())
}

fn validate_item(sequence: &str, formula: &str, description: &str) -> Result<(), Box<dyn Error>> {
    if sequence.len() != 2
        || !sequence.bytes().all(|byte| byte.is_ascii_digit())
        || sequence == "00"
    {
        return Err("item sequence must be two digits from 01 to 99".into());
    }
    validate_description(description, "item")?;
    let tokens = lex(formula)?;
    let mut resolver = |_operand: &str| Ok(1.0);
    let mut position = 0;
    parse_sum(&tokens, &mut position, &mut resolver)?;
    if position != tokens.len() {
        return Err("invalid ratio formula syntax".into());
    }
    Ok(())
}

fn escribir_configuracion(
    ratios: impl IntoIterator<Item = (String, Ratio)>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(CONFIG_HEADERS)?;
    for (code, ratio) in ratios {
        for item in ratio.items.values() {
            writer.write_record([
                code.clone(),
                ratio.description.clone(),
                item.sequence.clone(),
                item.formula.clone(),
                item.description.clone(),
            ])?;
        }
    }
    writer.flush()?;
    Ok(())
}

#[derive(Clone)]
enum Token {
    Operand(String),
    Add,
    Subtract,
    Multiply,
    Divide,
    Open,
    Close,
}

fn lex(formula: &str) -> Result<Vec<Token>, Box<dyn Error>> {
    let bytes = formula.as_bytes();
    let mut tokens = Vec::new();
    let mut index = 0;
    while index < bytes.len() {
        match bytes[index] {
            b' ' | b'\t' => index += 1,
            b'+' => {
                tokens.push(Token::Add);
                index += 1;
            }
            b'-' => {
                tokens.push(Token::Subtract);
                index += 1;
            }
            b'*' => {
                tokens.push(Token::Multiply);
                index += 1;
            }
            b'/' => {
                tokens.push(Token::Divide);
                index += 1;
            }
            b'(' => {
                tokens.push(Token::Open);
                index += 1;
            }
            b')' => {
                tokens.push(Token::Close);
                index += 1;
            }
            prefix @ (b'B' | b'F' | b'N' | b'C' | b'V' | b'I') => {
                let start = index;
                index += 1;
                let digit_start = index;
                while index < bytes.len() && bytes[index].is_ascii_digit() {
                    index += 1;
                }
                if digit_start == index {
                    return Err("ratio operand requires a numeric suffix".into());
                }
                if prefix == b'V' && index < bytes.len() && bytes[index] == b'.' {
                    index += 1;
                    let fraction_start = index;
                    while index < bytes.len() && bytes[index].is_ascii_digit() {
                        index += 1;
                    }
                    if fraction_start == index {
                        return Err("V operands must contain digits after the decimal point".into());
                    }
                }
                if prefix == b'I' && index - digit_start != 2 {
                    return Err("I operands must reference a two-digit item sequence".into());
                }
                tokens.push(Token::Operand(formula[start..index].to_owned()));
            }
            _ => return Err("ratio formula contains an unsupported character".into()),
        }
    }
    if tokens.is_empty() {
        return Err("ratio formula cannot be empty".into());
    }
    Ok(tokens)
}

fn parse_sum(
    tokens: &[Token],
    position: &mut usize,
    resolve: &mut impl FnMut(&str) -> Result<f64, Box<dyn Error>>,
) -> Result<f64, Box<dyn Error>> {
    let mut value = parse_product(tokens, position, resolve)?;
    loop {
        let operator = match tokens.get(*position) {
            Some(Token::Add) => 1,
            Some(Token::Subtract) => -1,
            _ => break,
        };
        *position += 1;
        let right = parse_product(tokens, position, resolve)?;
        value = if operator == 1 {
            value + right
        } else {
            value - right
        };
    }
    Ok(value)
}

fn parse_product(
    tokens: &[Token],
    position: &mut usize,
    resolve: &mut impl FnMut(&str) -> Result<f64, Box<dyn Error>>,
) -> Result<f64, Box<dyn Error>> {
    let mut value = parse_factor(tokens, position, resolve)?;
    loop {
        let operator = match tokens.get(*position) {
            Some(Token::Multiply) => '*',
            Some(Token::Divide) => '/',
            _ => break,
        };
        *position += 1;
        let right = parse_factor(tokens, position, resolve)?;
        if operator == '/' && right == 0.0 {
            return Err("ratio formula divides by zero".into());
        }
        value = if operator == '*' {
            value * right
        } else {
            value / right
        };
    }
    Ok(value)
}

fn parse_factor(
    tokens: &[Token],
    position: &mut usize,
    resolve: &mut impl FnMut(&str) -> Result<f64, Box<dyn Error>>,
) -> Result<f64, Box<dyn Error>> {
    match tokens.get(*position) {
        Some(Token::Operand(operand)) => {
            *position += 1;
            resolve(operand)
        }
        Some(Token::Open) => {
            *position += 1;
            let value = parse_sum(tokens, position, resolve)?;
            if !matches!(tokens.get(*position), Some(Token::Close)) {
                return Err("ratio formula has unclosed parentheses".into());
            }
            *position += 1;
            Ok(value)
        }
        _ => Err("ratio formula expected an operand or opening parenthesis".into()),
    }
}

fn evaluate_formula(
    formula: &str,
    values: &HashMap<String, f64>,
    items: &HashMap<String, f64>,
) -> Result<f64, Box<dyn Error>> {
    let tokens = lex(formula)?;
    let mut resolver = |operand: &str| {
        let (kind, value) = operand.split_at(1);
        match kind {
            "V" => value
                .parse::<f64>()
                .map_err(|_| "invalid numeric ratio operand".into()),
            "I" => items.get(value).copied().ok_or_else(|| {
                format!("ratio item references missing or later item {value}").into()
            }),
            _ => values
                .get(operand)
                .copied()
                .ok_or_else(|| format!("ratio operand {operand} has no balance value").into()),
        }
    };
    let mut position = 0;
    let result = parse_sum(&tokens, &mut position, &mut resolver)?;
    if position != tokens.len() {
        return Err("invalid ratio formula syntax".into());
    }
    Ok(result)
}

fn load_operand_values(
    periods: &Path,
    states: &Path,
    journal: &Path,
    accounts: &Path,
    rates: &Path,
    formats: &Path,
    month: &str,
    currency: &str,
    cost_centers: Option<&Path>,
    annexes: Option<&Path>,
    document_types: Option<&Path>,
) -> Result<HashMap<String, f64>, Box<dyn Error>> {
    let mut cents_by_operand = HashMap::<String, i128>::new();
    initialize_codes(formats, "10", "B", &mut cents_by_operand)?;
    initialize_codes(formats, "11", "F", &mut cents_by_operand)?;
    initialize_codes(formats, "13", "N", &mut cents_by_operand)?;
    initialize_accounts(accounts, &mut cents_by_operand)?;

    let mut balance = Vec::new();
    balance_comprobacion::emitir(
        periods,
        states,
        journal,
        accounts,
        rates,
        month,
        balance_comprobacion::Filters {
            currency: Some(currency),
            ..balance_comprobacion::Filters::default()
        },
        cost_centers,
        annexes,
        document_types,
        &mut balance,
    )?;
    add_balance_operands(&balance, "C", &mut cents_by_operand)?;

    let mut balance_sheet = Vec::new();
    balance_general_analitico::emitir(
        periods,
        states,
        journal,
        accounts,
        rates,
        formats,
        month,
        currency,
        "10",
        cost_centers,
        annexes,
        document_types,
        &mut balance_sheet,
    )?;
    add_format_operands(&balance_sheet, "B", &mut cents_by_operand)?;

    for (table, prefix) in [("11", "F"), ("13", "N")] {
        let workpaper = ganancias_perdidas::load_workpaper(
            periods,
            states,
            journal,
            accounts,
            rates,
            formats,
            month,
            currency,
            table,
            cost_centers,
            annexes,
            document_types,
        )?;
        let empty_totals = ganancias_perdidas::Totals::default();
        for (account_code, account) in &workpaper.accounts {
            if account.format_code.is_empty() {
                continue;
            }
            let totals = workpaper.totals.get(account_code).unwrap_or(&empty_totals);
            let value = totals
                .accumulated_debit
                .checked_sub(totals.accumulated_credit)
                .ok_or("ratio income balance overflow")?;
            add_operand(
                &format!("{prefix}{}", account.format_code),
                value,
                &mut cents_by_operand,
            )?;
        }
    }

    Ok(cents_by_operand
        .into_iter()
        .map(|(key, value)| (key, value as f64 / 100.0))
        .collect())
}

fn initialize_codes(
    formats: &Path,
    table_code: &str,
    prefix: &str,
    values: &mut HashMap<String, i128>,
) -> Result<(), Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(formats)?;
    let headers = reader.headers()?.clone();
    let table = column(&headers, "table")?;
    let code = column(&headers, "code")?;
    let mut seen = std::collections::HashSet::new();
    for row in reader.records() {
        let row = row?;
        if row[table].trim() != table_code {
            continue;
        }
        let code = row[code].trim();
        if code.is_empty() {
            continue;
        }
        let operand = format!("{prefix}{code}");
        if !seen.insert(operand.clone()) {
            return Err(format!("duplicate Table {table_code} rubric {code}").into());
        }
        values.insert(operand, 0);
    }
    Ok(())
}

fn initialize_accounts(
    accounts: &Path,
    values: &mut HashMap<String, i128>,
) -> Result<(), Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(accounts)?;
    let headers = reader.headers()?.clone();
    let code = column(&headers, "code")?;
    for row in reader.records() {
        let row = row?;
        if !row[code].is_empty() {
            values.insert(format!("C{}", &row[code]), 0);
        }
    }
    Ok(())
}

fn add_balance_operands(
    data: &[u8],
    prefix: &str,
    values: &mut HashMap<String, i128>,
) -> Result<(), Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let code = column(&headers, "account")?;
    let debit = column(&headers, "debit_balance")?;
    let credit = column(&headers, "credit_balance")?;
    for row in reader.records() {
        let row = row?;
        let signed = cents(&row[debit])?
            .checked_sub(cents(&row[credit])?)
            .ok_or("account balance overflow")?;
        add_operand(&format!("{prefix}{}", &row[code]), signed, values)?;
    }
    Ok(())
}

fn add_format_operands(
    data: &[u8],
    prefix: &str,
    values: &mut HashMap<String, i128>,
) -> Result<(), Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let code = column(&headers, "format_code")?;
    let debit = column(&headers, "debit_balance")?;
    let credit = column(&headers, "credit_balance")?;
    for row in reader.records() {
        let row = row?;
        let signed = cents(&row[debit])?
            .checked_sub(cents(&row[credit])?)
            .ok_or("rubric balance overflow")?;
        add_operand(&format!("{prefix}{}", &row[code]), signed, values)?;
    }
    Ok(())
}

fn add_operand(
    key: &str,
    value: i128,
    values: &mut HashMap<String, i128>,
) -> Result<(), Box<dyn Error>> {
    let total = values.entry(key.to_owned()).or_default();
    *total = total.checked_add(value).ok_or("ratio operand overflow")?;
    Ok(())
}
