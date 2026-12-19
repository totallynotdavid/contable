use crate::{
    contabilidad::importes::{cents, money},
    contabilidad::{comprobantes, periodos},
    vouchers::{column, journal_row_is_deleted},
};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

#[derive(Clone, Copy)]
pub(crate) enum FormatoDiario {
    Formato51,
    Formato52,
    Formato61 { include_order_accounts: bool },
}

impl FormatoDiario {
    fn codigo(self) -> &'static str {
        match self {
            Self::Formato51 => "050100",
            Self::Formato52 => "050200",
            Self::Formato61 { .. } => "060100",
        }
    }

    fn include_order_accounts(self) -> Option<bool> {
        match self {
            Self::Formato61 {
                include_order_accounts,
            } => Some(include_order_accounts),
            Self::Formato51 | Self::Formato52 => None,
        }
    }

    fn supports_structured_cuo(self) -> bool {
        matches!(self, Self::Formato51 | Self::Formato52)
    }
}

#[derive(Clone)]
pub(crate) struct VoucherReference {
    pub(crate) cuo: String,
    pub(crate) entry_number: String,
    sales_reference: String,
    purchase_reference: String,
    consignment_reference: String,
    structured_cuo: Option<String>,
}

pub(crate) fn validar_mapa_ple_40(path: &Path) -> Result<(), Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    if reader
        .headers()?
        .iter()
        .any(|header| header == "structured_cuo")
    {
        return Err("PLE 4.0 does not accept the structured_cuo field".into());
    }
    Ok(())
}

struct Movement {
    source_row: usize,
    date: String,
    subjournal: String,
    voucher: String,
    account: String,
    glosa: String,
    debit: i128,
    credit: i128,
}

pub(crate) fn emitir_formato(
    formato: FormatoDiario,
    journal: &Path,
    accounts: &Path,
    periods: &Path,
    states: &Path,
    voucher_map: &Path,
    month: &str,
    currency: &str,
    chart_code: &str,
    glosa: &str,
    ruc: &str,
    output_dir: &Path,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    emitir_formato_interno(
        formato,
        journal,
        accounts,
        periods,
        states,
        voucher_map,
        month,
        currency,
        chart_code,
        glosa,
        ruc,
        output_dir,
        None,
        out,
    )
}

pub(crate) fn emitir_formato_caja_bancos(
    formato: FormatoDiario,
    bank_accounts: &Path,
    journal: &Path,
    accounts: &Path,
    periods: &Path,
    states: &Path,
    voucher_map: &Path,
    month: &str,
    currency: &str,
    chart_code: &str,
    glosa: &str,
    ruc: &str,
    output_dir: &Path,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let eligible_accounts: HashSet<String> =
        crate::contabilidad::cuentas_bancos::load_by_ledger_account(bank_accounts)?
            .into_keys()
            .collect();
    if eligible_accounts.is_empty() {
        return Err("bank account CSV has no ledger account mappings".into());
    }
    emitir_formato_interno(
        formato,
        journal,
        accounts,
        periods,
        states,
        voucher_map,
        month,
        currency,
        chart_code,
        glosa,
        ruc,
        output_dir,
        Some(&eligible_accounts),
        out,
    )
}

fn emitir_formato_interno(
    formato: FormatoDiario,
    journal: &Path,
    accounts: &Path,
    periods: &Path,
    states: &Path,
    voucher_map: &Path,
    month: &str,
    currency: &str,
    chart_code: &str,
    glosa: &str,
    ruc: &str,
    output_dir: &Path,
    eligible_accounts: Option<&HashSet<String>>,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate_month(month)?;
    if !matches!(currency, "MN" | "US") {
        return Err("currency must be MN or US".into());
    }
    if chart_code.len() != 2 || !chart_code.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err("chart code must be the two-digit Table 17 code".into());
    }
    if ruc.len() != 11 || !ruc.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err("RUC must contain 11 digits".into());
    }
    if !matches!(glosa, "principal" | "movimientos") {
        return Err("glosa must be principal or movimientos".into());
    }
    let accounting_month = periodos::MesContable::parse(month)?;
    periodos::validar_definitivo_mes(periods, accounting_month)?;
    validate_finalized_month(states, journal, month)?;

    let account_codes = load_account_codes(&fs::read(accounts)?)?;
    let account_types = if formato.include_order_accounts().is_some() {
        Some(
            crate::contabilidad::plan_de_cuentas::load_account_settings(&fs::read(accounts)?)?
                .into_iter()
                .map(|(code, settings)| (code, settings.kind.code().to_owned()))
                .collect::<HashMap<_, _>>(),
        )
    } else {
        None
    };
    let voucher_references = load_voucher_references(&fs::read(voucher_map)?)?;
    let state_descriptions = load_state_descriptions(&fs::read(states)?)?;
    let mut movements = select_movements(
        &fs::read(journal)?,
        month,
        currency,
        glosa,
        &account_codes,
        account_types.as_ref(),
        formato.include_order_accounts(),
        &voucher_references,
        &state_descriptions,
    )?;
    if let Some(eligible_accounts) = eligible_accounts {
        movements.retain(|movement| eligible_accounts.contains(&movement.account));
    }
    movements.sort_by(|left, right| {
        (
            &left.date,
            &left.subjournal,
            &left.voucher,
            &left.account,
            left.source_row,
        )
            .cmp(&(
                &right.date,
                &right.subjournal,
                &right.voucher,
                &right.account,
                right.source_row,
            ))
    });
    let movements = if matches!(formato, FormatoDiario::Formato61 { .. }) {
        movements
    } else {
        aggregate_account_movements(movements)?
    };
    if movements.is_empty() {
        return Err(if eligible_accounts.is_some() {
            "no finalized cash or bank account journal lines match the selected month and currency"
        } else {
            "no finalized journal lines match the selected month and currency"
        }
        .into());
    }

    let mut output = Vec::new();
    for movement in movements {
        let reference = voucher_references
            .get(&(movement.subjournal.clone(), movement.voucher.clone()))
            .ok_or_else(|| {
                format!(
                    "missing PLE voucher mapping for {}/{}",
                    movement.subjournal, movement.voucher
                )
            })?;
        let fields = [
            format!("{}00", month.replace('-', "")),
            reference.cuo.clone(),
            reference.entry_number.clone(),
            chart_code.to_owned(),
            movement.account,
            ddmmyyyy(&movement.date),
            movement.glosa,
            money(movement.debit),
            money(movement.credit),
            reference.sales_reference.clone(),
            reference.purchase_reference.clone(),
            reference.consignment_reference.clone(),
            "1".to_owned(),
        ];
        let mut fields = fields.to_vec();
        if let Some(structured_cuo) = &reference.structured_cuo {
            if !formato.supports_structured_cuo() {
                if !structured_cuo.is_empty() {
                    return Err(
                        "structured_cuo is supported only for PLE formats 5.1 and 5.2".into(),
                    );
                }
            } else {
                fields.extend((0..6).map(|_| String::new()));
                fields.push(structured_cuo.clone());
            }
        }
        for (index, field) in fields.iter().enumerate() {
            validate_text(field, "PLE field")?;
            if matches!(index, 1 | 2 | 6 | 9 | 10 | 11) {
                validate_ple_text(field)?;
            }
        }
        output.extend_from_slice(fields.join("|").as_bytes());
        output.extend_from_slice(b"|\r\n");
    }
    if !output_dir.is_dir() {
        return Err("output directory does not exist".into());
    }
    let period = month.replace('-', "");
    let currency_flag = if currency == "MN" { "1" } else { "2" };
    let filename = format!(
        "LE{ruc}{period}00{}0011{currency_flag}1.TXT",
        formato.codigo()
    );
    let output_path = output_dir.join(filename);
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&output_path)?;
    if let Err(error) = file.write_all(&output) {
        let _ = fs::remove_file(&output_path);
        return Err(error.into());
    }
    writeln!(out, "{}", output_path.display())?;
    Ok(())
}

fn validate_month(month: &str) -> Result<(), Box<dyn Error>> {
    if month.len() != 7
        || month.as_bytes()[4] != b'-'
        || !month
            .bytes()
            .enumerate()
            .all(|(index, byte)| index == 4 || byte.is_ascii_digit())
        || !comprobantes::valid_date(&format!("{month}-01"))
    {
        return Err("month must be YYYY-MM".into());
    }
    Ok(())
}

fn validate_finalized_month(
    states: &Path,
    journal: &Path,
    month: &str,
) -> Result<(), Box<dyn Error>> {
    let mut report = Vec::new();
    comprobantes::situacion(states, journal, &month[..4], &month[5..], None, &mut report)?;
    let mut reader = csv::Reader::from_reader(report.as_slice());
    let headers = reader.headers()?.clone();
    let status = column(&headers, "status")?;
    let date = column(&headers, "date")?;
    let mut vouchers = HashSet::new();
    for row in reader.records() {
        let row = row?;
        if !row[date].starts_with(&format!("{month}-")) {
            continue;
        }
        if row.get(status) != Some("F") {
            return Err(format!("voucher in {month} is not finalized").into());
        }
        vouchers.insert((row[0].to_owned(), row[1].to_owned()));
    }
    if vouchers.is_empty() {
        return Err(format!("no vouchers exist in {month}").into());
    }
    Ok(())
}

fn load_account_codes(data: &[u8]) -> Result<HashSet<String>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let code = column(&headers, "code")?;
    let mut accounts = HashSet::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let account = row[code].trim();
        if account.is_empty()
            || account.len() > 24
            || !account.bytes().all(|byte| byte.is_ascii_digit())
        {
            return Err(
                format!("account row {} has an invalid PLE account code", index + 2).into(),
            );
        }
        if !accounts.insert(account.to_owned()) {
            return Err(format!("duplicate account {account}").into());
        }
    }
    Ok(accounts)
}

pub(crate) fn load_voucher_references(
    data: &[u8],
) -> Result<BTreeMap<(String, String), VoucherReference>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let subjournal = column(&headers, "subjournal")?;
    let voucher = column(&headers, "voucher")?;
    let cuo = column(&headers, "cuo")?;
    let entry_number = column(&headers, "entry_number")?;
    let sales_reference = column(&headers, "sales_reference")?;
    let purchase_reference = column(&headers, "purchase_reference")?;
    let consignment_reference = column(&headers, "consignment_reference")?;
    let structured_cuo_count = headers
        .iter()
        .filter(|header| *header == "structured_cuo")
        .count();
    if structured_cuo_count > 1 {
        return Err("voucher mapping has duplicate structured_cuo columns".into());
    }
    let structured_cuo = headers.iter().position(|header| header == "structured_cuo");
    let mut references = BTreeMap::new();
    let mut cuos = HashSet::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let row_number = index + 2;
        let key = (row[subjournal].to_owned(), row[voucher].to_owned());
        if key.0.is_empty() || key.1.is_empty() {
            return Err(format!("voucher mapping row {row_number} has no key").into());
        }
        let cuo_value = row[cuo].to_owned();
        if cuo_value.is_empty()
            || cuo_value.chars().count() > 40
            || cuo_value.contains('&')
            || !cuos.insert(cuo_value.clone())
        {
            return Err(format!(
                "voucher mapping row {row_number} has an invalid or duplicate CUO"
            )
            .into());
        }
        let entry_value = row[entry_number].to_owned();
        let entry_bytes = entry_value.as_bytes();
        if !(2..=10).contains(&entry_bytes.len())
            || !matches!(entry_bytes[0], b'A' | b'M' | b'C')
            || !entry_bytes[1..].iter().all(u8::is_ascii_alphanumeric)
        {
            return Err(
                format!("voucher mapping row {row_number} has an invalid entry_number").into(),
            );
        }
        let reference = VoucherReference {
            cuo: cuo_value,
            entry_number: entry_value,
            sales_reference: row[sales_reference].to_owned(),
            purchase_reference: row[purchase_reference].to_owned(),
            consignment_reference: row[consignment_reference].to_owned(),
            structured_cuo: structured_cuo
                .map(|column| row.get(column).unwrap_or_default().to_owned()),
        };
        for value in [
            &reference.sales_reference,
            &reference.purchase_reference,
            &reference.consignment_reference,
        ] {
            if value.chars().count() > 40 {
                return Err(format!(
                    "voucher mapping row {row_number} has an overlong book reference"
                )
                .into());
            }
        }
        if let Some(value) = &reference.structured_cuo {
            if value.len() > 27 || !value.is_ascii() {
                return Err(format!(
                    "voucher mapping row {row_number} has an invalid structured_cuo"
                )
                .into());
            }
            validate_text(value, "structured_cuo")?;
        }
        if references.insert(key, reference).is_some() {
            return Err(format!("duplicate voucher mapping row {row_number}").into());
        }
    }
    Ok(references)
}

fn load_state_descriptions(
    data: &[u8],
) -> Result<HashMap<(String, String, String), String>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let Some(description) = headers.iter().position(|header| header == "description") else {
        return Ok(HashMap::new());
    };
    let date = column(&headers, "date")?;
    let subjournal = column(&headers, "subjournal")?;
    let voucher = column(&headers, "voucher")?;
    let mut descriptions = HashMap::new();
    for row in reader.records() {
        let row = row?;
        descriptions.insert(
            (
                row[date].to_owned(),
                row[subjournal].to_owned(),
                row[voucher].to_owned(),
            ),
            row[description].to_owned(),
        );
    }
    Ok(descriptions)
}

fn select_movements(
    data: &[u8],
    month: &str,
    currency: &str,
    glosa: &str,
    accounts: &HashSet<String>,
    account_types: Option<&HashMap<String, String>>,
    include_order_accounts: Option<bool>,
    references: &BTreeMap<(String, String), VoucherReference>,
    descriptions: &HashMap<(String, String, String), String>,
) -> Result<Vec<Movement>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let date = column(&headers, "date")?;
    let subjournal = column(&headers, "subjournal")?;
    let voucher = column(&headers, "voucher")?;
    let currency_column = column(&headers, "currency")?;
    let account = column(&headers, "account")?;
    let side = column(&headers, "side")?;
    let amount = column(&headers, "amount")?;
    let memo = headers.iter().position(|header| header == "memo");
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let month_prefix = format!("{month}-");
    let mut movements = Vec::new();
    let mut voucher_dates = HashMap::<(String, String), String>::new();

    for (index, row) in reader.records().enumerate() {
        let row = row?;
        if journal_row_is_deleted(&row, deleted_column, index + 2)? {
            continue;
        }
        if !row[date].starts_with(&month_prefix) || row.get(currency_column) != Some(currency) {
            continue;
        }
        let row_number = index + 2;
        if !comprobantes::valid_date(&row[date]) {
            return Err(format!("row {row_number}: invalid voucher date").into());
        }
        let key = (row[subjournal].to_owned(), row[voucher].to_owned());
        if key.0.is_empty() || key.1.is_empty() {
            return Err(format!("row {row_number}: voucher key is empty").into());
        }
        if voucher_dates
            .insert(key.clone(), row[date].to_owned())
            .is_some_and(|previous| previous != row[date])
        {
            return Err(format!("row {row_number}: voucher has different dates").into());
        }
        let account_code = row[account].trim();
        if !accounts.contains(account_code) {
            return Err(format!("row {row_number}: unknown PLE account {account_code}").into());
        }
        if include_order_accounts == Some(false)
            && account_types
                .and_then(|types| types.get(account_code))
                .is_some_and(|kind| kind == "O")
        {
            continue;
        }
        if !references.contains_key(&key) {
            return Err(format!("row {row_number}: missing PLE voucher mapping").into());
        }
        let value = cents(&row[amount]).map_err(|error| format!("row {row_number}: {error}"))?;
        if value < 0 {
            return Err(
                format!("row {row_number}: PLE movement amount must be nonnegative").into(),
            );
        }
        let (debit, credit) = match &row[side] {
            "D" | "+" => (value, 0),
            "H" | "-" => (0, value),
            _ => return Err(format!("row {row_number}: invalid debit/credit side").into()),
        };
        let memo_value = memo.map(|index| &row[index]).unwrap_or("");
        let description = descriptions
            .get(&(row[date].to_owned(), key.0.clone(), key.1.clone()))
            .map(String::as_str)
            .unwrap_or("");
        let glosa_value = if glosa == "principal" {
            description
        } else {
            memo_value
        };
        if glosa_value.trim().is_empty() {
            return Err(format!("row {row_number}: PLE glosa is required").into());
        }
        if glosa_value.chars().count() > 100 {
            return Err(format!("row {row_number}: PLE glosa exceeds 100 characters").into());
        }
        validate_text(glosa_value, "PLE glosa")?;
        movements.push(Movement {
            source_row: row_number,
            date: row[date].to_owned(),
            subjournal: key.0,
            voucher: key.1,
            account: account_code.to_owned(),
            glosa: glosa_value.to_owned(),
            debit,
            credit,
        });
    }
    Ok(movements)
}

fn aggregate_account_movements(movements: Vec<Movement>) -> Result<Vec<Movement>, Box<dyn Error>> {
    let mut grouped = Vec::<Movement>::new();
    for movement in movements {
        if let Some(previous) = grouped.last_mut()
            && previous.date == movement.date
            && previous.subjournal == movement.subjournal
            && previous.voucher == movement.voucher
            && previous.account == movement.account
        {
            if previous.glosa != movement.glosa {
                return Err(format!(
                    "voucher {}/{} has different glosas for account {}",
                    movement.subjournal, movement.voucher, movement.account
                )
                .into());
            }
            previous.debit = previous
                .debit
                .checked_add(movement.debit)
                .ok_or("PLE debit aggregation overflow")?;
            previous.credit = previous
                .credit
                .checked_add(movement.credit)
                .ok_or("PLE credit aggregation overflow")?;
        } else {
            grouped.push(movement);
        }
    }

    for movement in &mut grouped {
        let net = movement
            .debit
            .checked_sub(movement.credit)
            .ok_or("PLE account net movement overflow")?;
        if net >= 0 {
            movement.debit = net;
            movement.credit = 0;
        } else {
            movement.debit = 0;
            movement.credit = net.checked_neg().ok_or("PLE amount overflow")?;
        }
    }
    Ok(grouped)
}

fn ddmmyyyy(date: &str) -> String {
    format!("{}/{}/{}", &date[8..10], &date[5..7], &date[0..4])
}

fn validate_text(value: &str, label: &str) -> Result<(), Box<dyn Error>> {
    if value
        .chars()
        .any(|character| matches!(character, '|' | '\r' | '\n') || character.is_control())
    {
        return Err(format!("{label} contains a PLE delimiter or control character").into());
    }
    Ok(())
}

fn validate_ple_text(value: &str) -> Result<(), Box<dyn Error>> {
    if value.chars().any(|character| {
        matches!(
            character,
            '%' | '.' | '$' | '¿' | '?' | '^' | 'Ç' | 'ª' | '°' | '€' | '¬' | 'ç' | '¡'
        )
    }) {
        return Err("PLE text field contains a character forbidden by the 2014 format".into());
    }
    Ok(())
}
