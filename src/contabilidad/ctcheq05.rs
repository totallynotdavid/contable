use crate::{
    contabilidad::importes::cents,
    contabilidad::{
        anexos, ctcheq06,
        plan_de_cuentas::{load_account_settings, load_catalog},
    },
    vouchers::deleted,
};
use csv::{ReaderBuilder, StringRecord, Writer};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

const HEADERS: [&str; 11] = [
    "record_type",
    "parity",
    "bank_account",
    "cheque_number",
    "cheque_date",
    "line_number",
    "line_text",
    "unmapped_controls",
    "characters_per_inch",
    "page_width",
    "page_height",
];
const PARITY: &str = "partial";

struct Control {
    name: String,
    row: usize,
    column: usize,
    value_type: String,
    display_format: String,
    width: usize,
    state: String,
    kind: String,
    label: String,
}

struct Voucher {
    cheque: HashMap<String, String>,
    details: Vec<HashMap<String, String>>,
    totals: Vec<HashMap<String, String>>,
}

struct ChequeExtra {
    concept: String,
    user: String,
    different_date: String,
}

fn column(headers: &StringRecord, name: &str) -> Result<usize, Box<dyn Error>> {
    headers
        .iter()
        .position(|header| header == name)
        .ok_or_else(|| format!("expected format column {name}").into())
}

fn validate_headers(headers: &StringRecord) -> Result<(), Box<dyn Error>> {
    let mut seen = HashSet::new();
    if headers
        .iter()
        .any(|header| header.is_empty() || !seen.insert(header))
    {
        return Err("format CSV has empty or duplicate columns".into());
    }
    Ok(())
}

fn parse_position(value: &str, label: &str) -> Result<usize, Box<dyn Error>> {
    if value.len() != 3 || !value.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(format!("{label} must contain three digits from 000 to 999").into());
    }
    Ok(value.parse()?)
}

fn read_format(path: &Path) -> Result<Vec<Control>, Box<dyn Error>> {
    let mut reader = ReaderBuilder::new().flexible(true).from_path(path)?;
    let headers = reader.headers()?.clone();
    validate_headers(&headers)?;
    if headers.iter().ne([
        "control",
        "row",
        "column",
        "value_type",
        "display_format",
        "width",
        "field_state",
        "field_kind",
        "label",
    ]) {
        return Err("format columns must be control,row,column,value_type,display_format,width,field_state,field_kind,label".into());
    }
    let mut controls = Vec::new();
    let mut names = HashSet::new();
    for (index, result) in reader.records().enumerate() {
        let record = result?;
        let row_number = index + 2;
        if record.len() != headers.len() {
            return Err(format!("row {row_number}: wrong number of format fields").into());
        }
        let name = record[0].to_owned();
        if name.trim().is_empty() || name.len() > 20 || name.trim() != name {
            return Err(format!("row {row_number}: invalid control name").into());
        }
        if !names.insert(name.clone()) {
            return Err(format!("row {row_number}: duplicate control {name}").into());
        }
        let width = if record[5].is_empty() {
            0
        } else {
            record[5]
                .parse::<usize>()
                .map_err(|_| format!("row {row_number}: invalid width"))?
        };
        if width > 999 {
            return Err(format!("row {row_number}: width must not exceed 999").into());
        }
        let control = Control {
            name,
            row: parse_position(&record[1], "row")?,
            column: parse_position(&record[2], "column")?,
            value_type: record[3].to_owned(),
            display_format: record[4].to_owned(),
            width,
            state: record[6].to_owned(),
            kind: record[7].to_owned(),
            label: record[8].to_owned(),
        };
        if control.display_format.chars().count() > 20 || control.label.chars().count() > 140 {
            return Err(format!("row {row_number}: format mask or label is too long").into());
        }
        if control.state.len() > 1 || control.kind.len() > 1 {
            return Err(format!("row {row_number}: state and kind must be one character").into());
        }
        if !matches!(control.state.as_str(), "A" | "V") {
            return Err(format!(
                "row {row_number}: unsupported field state {}",
                control.state
            )
            .into());
        }
        controls.push(control);
    }
    Ok(controls)
}

fn record_map(headers: &StringRecord, record: &StringRecord) -> HashMap<String, String> {
    headers
        .iter()
        .zip(record.iter())
        .map(|(header, value)| (header.to_owned(), value.to_owned()))
        .collect()
}

fn read_vouchers(
    cheques_path: &Path,
    bank_accounts_path: &Path,
    journal_path: &Path,
    annexes_path: &Path,
    account: &str,
    start: &str,
    end: &str,
) -> Result<Vec<Voucher>, Box<dyn Error>> {
    let mut data = Vec::new();
    ctcheq06::emit(
        cheques_path,
        bank_accounts_path,
        journal_path,
        annexes_path,
        account,
        start,
        end,
        &mut data,
    )?;
    let mut reader = csv::Reader::from_reader(data.as_slice());
    let headers = reader.headers()?.clone();
    validate_headers(&headers)?;
    let kind_column = column(&headers, "record_type")?;
    let mut vouchers: Vec<Voucher> = Vec::new();
    for result in reader.records() {
        let record = result?;
        let row = record_map(&headers, &record);
        match record.get(kind_column).unwrap_or("") {
            "cheque" => vouchers.push(Voucher {
                cheque: row,
                details: Vec::new(),
                totals: Vec::new(),
            }),
            "detail" => vouchers
                .last_mut()
                .ok_or("cheque detail appeared before a cheque")?
                .details
                .push(row),
            "total" => vouchers
                .last_mut()
                .ok_or("cheque total appeared before a cheque")?
                .totals
                .push(row),
            "criteria" => {}
            value => return Err(format!("unexpected cheque record type {value}").into()),
        }
    }
    Ok(vouchers)
}

fn normalize_date(value: &str) -> String {
    let value = value.trim();
    if value.len() == 8 && value.bytes().all(|byte| byte.is_ascii_digit()) {
        format!("{}-{}-{}", &value[..4], &value[4..6], &value[6..8])
    } else {
        value.to_owned()
    }
}

fn read_extras(
    path: &Path,
) -> Result<HashMap<(String, String, String), ChequeExtra>, Box<dyn Error>> {
    let mut reader = ReaderBuilder::new().flexible(true).from_path(path)?;
    let headers = reader.headers()?.clone();
    validate_headers(&headers)?;
    let deleted_column = column(&headers, "_deleted")?;
    let account_column = column(&headers, "CH_CNUMCTA")?;
    let date_column = column(&headers, "CH_DFECCHE")?;
    let number_column = column(&headers, "CH_CNUMCHE")?;
    let concept_column = headers.iter().position(|header| header == "CH_CCONCEP");
    let user_column = headers.iter().position(|header| header == "CH_CUSUARI");
    let different_date_column = headers.iter().position(|header| header == "CH_DFECDIF");
    let mut extras = HashMap::new();
    for result in reader.records() {
        let record = result?;
        if deleted(&record[deleted_column])? {
            continue;
        }
        let key = (
            record[account_column].trim().to_owned(),
            normalize_date(&record[date_column]),
            record[number_column].trim().to_owned(),
        );
        let extra = ChequeExtra {
            concept: concept_column
                .map(|index| record[index].trim_end().to_owned())
                .unwrap_or_default(),
            user: user_column
                .map(|index| record[index].trim().to_owned())
                .unwrap_or_default(),
            different_date: different_date_column
                .map(|index| normalize_date(&record[index]))
                .unwrap_or_default(),
        };
        if extras.insert(key.clone(), extra).is_some() {
            return Err(format!("duplicate cheque {}/{}/{}", key.0, key.1, key.2).into());
        }
    }
    Ok(extras)
}

fn get<'a>(record: &'a HashMap<String, String>, name: &str) -> &'a str {
    record.get(name).map(String::as_str).unwrap_or("")
}

fn date_value(value: &str, mask: &str) -> String {
    if value.is_empty() || mask.is_empty() {
        return value.to_owned();
    }
    let normalized = normalize_date(value);
    let Some((year, month, day)) = normalized
        .split_once('-')
        .and_then(|(year, rest)| rest.split_once('-').map(|(month, day)| (year, month, day)))
    else {
        return value.to_owned();
    };
    mask.replace("CCYY", year)
        .replace("YYYY", year)
        .replace("MM", month)
        .replace("DD", day)
}

fn format_number(value: &str, mask: &str) -> Result<String, Box<dyn Error>> {
    if value.is_empty() || mask.is_empty() {
        return Ok(value.to_owned());
    }
    let decimals = mask
        .split_once('.')
        .map(|(_, suffix)| {
            suffix
                .chars()
                .take_while(|character| *character == '#')
                .count()
        })
        .unwrap_or(2);
    if decimals > 4 {
        return Err("numeric format may display at most four decimal places".into());
    }
    let amount = cents(value)?;
    let negative = amount < 0;
    let absolute = amount.unsigned_abs();
    let whole = absolute / 100;
    let fraction = absolute % 100;
    let mut integer = whole.to_string();
    if mask.contains(',') {
        let mut grouped = String::new();
        for (index, character) in integer.chars().rev().enumerate() {
            if index > 0 && index % 3 == 0 {
                grouped.push(',');
            }
            grouped.push(character);
        }
        integer = grouped.chars().rev().collect();
    }
    let decimal = match decimals {
        0 => String::new(),
        1 => format!(".{}", fraction / 10),
        2 => format!(".{fraction:02}"),
        n => format!(".{fraction:02}{}", "0".repeat(n - 2)),
    };
    Ok(format!(
        "{}{}{}",
        if negative { "-" } else { "" },
        integer,
        decimal
    ))
}

fn formatted(control: &Control, value: &str) -> Result<String, Box<dyn Error>> {
    match control.value_type.as_str() {
        "D" => Ok(date_value(value, &control.display_format)),
        "N" => format_number(value, &control.display_format),
        _ => Ok(value.to_owned()),
    }
}

fn detail_value(
    control: &Control,
    detail: &HashMap<String, String>,
    accounts: &HashMap<String, crate::contabilidad::plan_de_cuentas::ChartAccountLabel>,
    account_settings: &HashMap<String, crate::contabilidad::plan_de_cuentas::AccountSettings>,
    annexes: &std::collections::BTreeMap<(String, String), anexos::ReportIdentity>,
) -> Option<String> {
    let account = get(detail, "line_account");
    let annex_code = get(detail, "line_annex");
    let value = match control.name.as_str() {
        "txtCUENTA" => get(detail, "line_account").to_owned(),
        "txtNOMCTA" => accounts.get(account)?.name.clone(),
        "txtANEXO" => annex_code.to_owned(),
        "txtNOMANE" => {
            if annex_code.is_empty() {
                return Some(String::new());
            }
            let kind = &account_settings.get(account)?.annex_type;
            annexes
                .get(&(kind.clone(), annex_code.to_owned()))?
                .name
                .clone()
        }
        "txtCENCOS" => get(detail, "line_cost_center").to_owned(),
        "txtAREA" => get(detail, "line_area").to_owned(),
        "txtTIPDOC" => get(detail, "document_type").to_owned(),
        "txtNUMDOC" => get(detail, "document_number").to_owned(),
        "txtDXGLOSA" => get(detail, "line_memo").to_owned(),
        "txtCARGO" => {
            if get(detail, "side") == "D" {
                get(detail, "amount").to_owned()
            } else {
                String::new()
            }
        }
        "txtABONO" => {
            if get(detail, "side") == "H" {
                get(detail, "amount").to_owned()
            } else {
                String::new()
            }
        }
        _ => return None,
    };
    Some(value)
}

fn control_value(
    control: &Control,
    voucher: &Voucher,
    detail: Option<&HashMap<String, String>>,
    extras: &ChequeExtra,
    accounts: &HashMap<String, crate::contabilidad::plan_de_cuentas::ChartAccountLabel>,
    account_settings: &HashMap<String, crate::contabilidad::plan_de_cuentas::AccountSettings>,
    annexes: &std::collections::BTreeMap<(String, String), anexos::ReportIdentity>,
) -> Result<Option<String>, Box<dyn Error>> {
    let check = &voucher.cheque;
    let value = match control.kind.as_str() {
        "X" => {
            if control.label.chars().any(char::is_control) {
                return Ok(None);
            }
            Some(control.label.clone())
        }
        "A" => None,
        "D" => {
            detail.and_then(|line| detail_value(control, line, accounts, account_settings, annexes))
        }
        "H" => match control.name.as_str() {
            "txtFECCHE" => Some(get(check, "cheque_date").to_owned()),
            "txtFECDIF" => Some(extras.different_date.clone()),
            "txtIMPOCH" => Some(get(check, "cheque_amount").to_owned()),
            "txtNOMCHE" => Some(get(check, "payee_name").to_owned()),
            "txtCUSUARI" => Some(extras.user.clone()),
            _ => None,
        },
        "C" => match control.name.as_str() {
            "txtNUMCHE" => Some(get(check, "cheque_number").to_owned()),
            "txtCOMPRO" => Some(format!(
                "{}/{}",
                get(check, "subjournal"),
                get(check, "voucher")
            )),
            "txtDESANE" => Some(get(check, "annex_name").to_owned()),
            "txtFECCOM" => Some(get(check, "voucher_date").to_owned()),
            "txtCODMON" => Some(get(check, "cheque_currency").to_owned()),
            "txtNOMBAN" => Some(get(check, "bank_name").to_owned()),
            "txtNUMCTA" => Some(get(check, "bank_account_number").to_owned()),
            "txtGIRADOA" => Some(get(check, "payee_name").to_owned()),
            "txtIMPORT" => Some(get(check, "cheque_amount").to_owned()),
            "txtCONCEP" => Some(extras.concept.clone()),
            _ => None,
        },
        "T" => match control.name.as_str() {
            "txtTOTITE" => Some(voucher.details.len().to_string()),
            "txtTOTCAR" => Some(
                voucher
                    .totals
                    .first()
                    .map(|row| get(row, "total_debit"))
                    .unwrap_or("")
                    .to_owned(),
            ),
            "txtTOTABO" => Some(
                voucher
                    .totals
                    .first()
                    .map(|row| get(row, "total_credit"))
                    .unwrap_or("")
                    .to_owned(),
            ),
            "txtTOTCAR2" => Some(
                voucher
                    .totals
                    .get(1)
                    .map(|row| get(row, "total_debit"))
                    .unwrap_or("")
                    .to_owned(),
            ),
            "txtTOTABO2" => Some(
                voucher
                    .totals
                    .get(1)
                    .map(|row| get(row, "total_credit"))
                    .unwrap_or("")
                    .to_owned(),
            ),
            _ => None,
        },
        kind => {
            return Err(format!(
                "unsupported visible cheque-format kind {kind:?} on {}",
                control.name
            )
            .into());
        }
    };
    value.map(|value| formatted(control, &value)).transpose()
}

fn put(
    lines: &mut BTreeMap<usize, Vec<char>>,
    row: usize,
    column: usize,
    width: usize,
    right: bool,
    value: &str,
) {
    let mut chars: Vec<char> = value
        .chars()
        .map(|character| {
            if character.is_control() {
                ' '
            } else {
                character
            }
        })
        .collect();
    if width > 1 && chars.len() > width {
        chars.truncate(width);
    }
    if right && width > chars.len() {
        let mut padded = vec![' '; width - chars.len()];
        padded.extend(chars);
        chars = padded;
    }
    let line = lines.entry(row).or_default();
    let end = column.saturating_add(chars.len());
    if line.len() < end {
        line.resize(end, ' ');
    }
    for (offset, character) in chars.into_iter().enumerate() {
        line[column + offset] = character;
    }
}

fn render_voucher(
    controls: &[Control],
    voucher: &Voucher,
    extras: &ChequeExtra,
    accounts: &HashMap<String, crate::contabilidad::plan_de_cuentas::ChartAccountLabel>,
    account_settings: &HashMap<String, crate::contabilidad::plan_de_cuentas::AccountSettings>,
    annexes: &std::collections::BTreeMap<(String, String), anexos::ReportIdentity>,
) -> Result<(Vec<String>, usize, usize, Vec<String>), Box<dyn Error>> {
    let mut lines = BTreeMap::new();
    let mut unmapped = HashSet::new();
    let declared_line_width = controls
        .iter()
        .filter(|control| control.state == "V")
        .map(|control| control.column + control.width.max(control.label.chars().count()))
        .max()
        .unwrap_or(0);
    if declared_line_width == 0 {
        return Err("format has no visible controls with a usable width".into());
    }
    if declared_line_width > 999 {
        return Err("visible cheque-format line width must not exceed 999".into());
    }
    for control in controls.iter().filter(|control| control.state == "V") {
        match control.kind.as_str() {
            "C" | "H" | "X" | "A" | "T" => {
                let value = control_value(
                    control,
                    voucher,
                    None,
                    extras,
                    accounts,
                    account_settings,
                    annexes,
                )?;
                if let Some(value) = value {
                    put(
                        &mut lines,
                        control.row,
                        control.column,
                        control.width,
                        control.value_type == "N",
                        &value,
                    );
                } else {
                    unmapped.insert(control.name.clone());
                }
            }
            "D" => {
                for (index, detail) in voucher.details.iter().enumerate() {
                    if let Some(value) = control_value(
                        control,
                        voucher,
                        Some(detail),
                        extras,
                        accounts,
                        account_settings,
                        annexes,
                    )? {
                        put(
                            &mut lines,
                            control.row + index,
                            control.column,
                            control.width,
                            control.value_type == "N",
                            &value,
                        );
                    } else {
                        unmapped.insert(control.name.clone());
                    }
                }
            }
            kind => {
                return Err(format!(
                    "unsupported visible cheque-format kind {kind:?} on {}",
                    control.name
                )
                .into());
            }
        }
    }
    let max_row = lines.keys().next_back().copied().unwrap_or(0);
    let line_width = lines
        .values()
        .map(Vec::len)
        .max()
        .unwrap_or(0)
        .max(declared_line_width)
        .max(113);
    if line_width > 999 {
        return Err("rendered cheque-format line width must not exceed 999".into());
    }
    let rendered = (0..=max_row)
        .map(|row| {
            let mut line = lines.get(&row).cloned().unwrap_or_default();
            line.resize(line_width, ' ');
            line.into_iter().collect()
        })
        .collect();
    let mut unmapped: Vec<_> = unmapped.into_iter().collect();
    unmapped.sort();
    Ok((rendered, max_row + 1, line_width, unmapped))
}

pub fn emit_text(path: &Path, mut out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    validate_headers(&headers)?;
    if headers.iter().ne(HEADERS) {
        return Err(format!("text source columns must be {}", HEADERS.join(",")).into());
    }
    let kind_column = column(&headers, "record_type")?;
    let parity_column = column(&headers, "parity")?;
    let line_column = column(&headers, "line_text")?;
    let mut criteria_count = 0;
    let mut lines = Vec::new();
    for (index, result) in reader.records().enumerate() {
        let row = result?;
        let row_number = index + 2;
        if row.len() != headers.len() {
            return Err(format!("row {row_number}: wrong number of cheque fields").into());
        }
        match row.get(kind_column).unwrap_or("") {
            "criteria" => {
                criteria_count += 1;
                if criteria_count > 1 || row.get(parity_column) != Some(PARITY) {
                    return Err("text source must have one partial-parity criteria row".into());
                }
            }
            "line" => {
                if criteria_count != 1 || row.get(parity_column) != Some(PARITY) {
                    return Err(format!("row {row_number}: expected partial parity").into());
                }
                lines.push(row.get(line_column).unwrap_or("").to_owned());
            }
            value => return Err(format!("row {row_number}: unexpected record type {value}").into()),
        }
    }
    if criteria_count != 1 || lines.is_empty() {
        return Err("text source must contain one criteria row and at least one line".into());
    }
    for line in lines {
        writeln!(out, "{line}")?;
    }
    Ok(())
}

pub fn emit(
    cheques_path: &Path,
    bank_accounts_path: &Path,
    journal_path: &Path,
    annexes_path: &Path,
    accounts_path: &Path,
    format_path: &Path,
    account: &str,
    start: &str,
    end: &str,
    characters_per_inch: usize,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    if ![10, 12, 15, 20].contains(&characters_per_inch) {
        return Err("characters per inch must be 10, 12, 15, or 20".into());
    }
    let controls = read_format(format_path)?;
    let accounts_data = fs::read(accounts_path)?;
    let accounts = load_catalog(accounts_path)?;
    let account_settings = load_account_settings(&accounts_data)?;
    let annexes = anexos::load_report_identities(&fs::read(annexes_path)?)?;
    let extras = read_extras(cheques_path)?;
    let vouchers = read_vouchers(
        cheques_path,
        bank_accounts_path,
        journal_path,
        annexes_path,
        account,
        start,
        end,
    )?;

    let mut warning_controls = HashSet::new();
    let mut rendered_vouchers = Vec::new();
    let mut page_height = 0;
    let mut line_width = 0;
    for voucher in vouchers {
        let key = (
            get(&voucher.cheque, "bank_account").to_owned(),
            normalize_date(get(&voucher.cheque, "cheque_date")),
            get(&voucher.cheque, "cheque_number").to_owned(),
        );
        let extra = extras
            .get(&key)
            .ok_or_else(|| format!("missing source cheque {}/{}/{}", key.0, key.1, key.2))?;
        let (lines, height, width, unmapped) = render_voucher(
            &controls,
            &voucher,
            extra,
            &accounts,
            &account_settings,
            &annexes,
        )?;
        page_height = page_height.max(height);
        line_width = line_width.max(width);
        warning_controls.extend(unmapped);
        rendered_vouchers.push((voucher, lines));
    }
    let mut warnings: Vec<_> = warning_controls.into_iter().collect();
    warnings.sort();
    let warnings = warnings.join("; ");
    let mut writer = Writer::from_writer(&mut out);
    writer.write_record(HEADERS)?;
    writer.write_record([
        "criteria",
        PARITY,
        account,
        "",
        "",
        "",
        "",
        &warnings,
        &characters_per_inch.to_string(),
        &line_width.to_string(),
        &page_height.to_string(),
    ])?;
    for (voucher, lines) in rendered_vouchers {
        for (line_number, line) in lines.iter().enumerate() {
            writer.write_record([
                "line",
                PARITY,
                get(&voucher.cheque, "bank_account"),
                get(&voucher.cheque, "cheque_number"),
                get(&voucher.cheque, "cheque_date"),
                &line_number.to_string(),
                line,
                "",
                "",
                "",
                "",
            ])?;
        }
    }
    writer.flush()?;
    Ok(())
}
