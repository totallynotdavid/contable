use crate::{
    contabilidad::importes::{cents, money},
    contabilidad::{anexos, plan_de_cuentas},
    vouchers::{column, deleted},
};
use std::{collections::BTreeMap, error::Error, fs, io::Write, path::Path};

const HEADERS: [&str; 25] = [
    "record_type",
    "parity",
    "month",
    "currency",
    "mode",
    "account",
    "account_name",
    "annex_type",
    "annex",
    "annex_name",
    "document_type",
    "document_number",
    "subjournal",
    "voucher",
    "date",
    "cost_center",
    "cost_center_name",
    "debit",
    "credit",
    "document_date",
    "due_date",
    "area",
    "area_name",
    "glosa",
    "reference_annex",
];

#[derive(Clone, Copy)]
enum Mode {
    Balance,
    Results,
    ResultsByCenter,
}

impl Mode {
    fn parse(value: &str) -> Result<Self, Box<dyn Error>> {
        match value {
            "balance" => Ok(Self::Balance),
            "results" => Ok(Self::Results),
            "results-by-center" => Ok(Self::ResultsByCenter),
            _ => Err("mode must be balance, results, or results-by-center".into()),
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Balance => "Balance de Comprobación",
            Self::Results => "Estado de Ganancias y Pérdidas",
            Self::ResultsByCenter => "Estado de Ganancias y Pérdidas por Centro de Costo",
        }
    }
}

struct Movement {
    subjournal: String,
    voucher: String,
    date: String,
    cost_center: String,
    cost_center_name: String,
    debit: i128,
    credit: i128,
    document_type: String,
    document_number: String,
    document_date: String,
    due_date: String,
    area: String,
    area_name: String,
    glosa: String,
    reference_annex: String,
    source_order: usize,
}

pub fn emitir_detalle(
    journal: &Path,
    accounts: &Path,
    month: &str,
    currency: &str,
    mode: &str,
    account: &str,
    annex_type: &str,
    annex: &str,
    document_type: &str,
    document_number: &str,
    annexes: Option<&Path>,
    tables: Option<&Path>,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate_selection(month, currency)?;
    let mode = Mode::parse(mode)?;
    let account = account.trim();
    let annex_type = annex_type.trim();
    let annex = annex.trim();
    let document_type = document_type.trim();
    let document_number = document_number.trim();
    if account.is_empty() || document_type.is_empty() || document_number.is_empty() {
        return Err("account, document type, and document number are required".into());
    }

    let account_data = fs::read(accounts)?;
    let account_names = plan_de_cuentas::load_active_account_names(&account_data)?;
    let account_name = account_names
        .get(account)
        .ok_or_else(|| format!("unknown account {account}"))?;
    let annex_names = annexes
        .map(|path| anexos::load_report_identities(&fs::read(path)?))
        .transpose()?
        .unwrap_or_default();
    let annex_name = if annex_type.is_empty() && annex.is_empty() {
        ""
    } else {
        annex_names
            .get(&(annex_type.to_owned(), annex.to_owned()))
            .map(|identity| identity.name.as_str())
            .unwrap_or_default()
    };
    let table_names = tables
        .map(|path| load_table_names(&fs::read(path)?))
        .transpose()?
        .unwrap_or_default();

    let (movements, debit, credit) = collect_movements(
        &fs::read(journal)?,
        month,
        currency,
        mode,
        account,
        annex_type,
        annex,
        document_type,
        document_number,
        &table_names,
    )?;
    write_workpaper(
        &mut out,
        month,
        currency,
        mode,
        account,
        account_name,
        annex_type,
        annex,
        annex_name,
        document_type,
        document_number,
        &movements,
        debit,
        credit,
    )
}

fn validate_selection(month: &str, currency: &str) -> Result<(), Box<dyn Error>> {
    if month.len() != 7
        || month.as_bytes().get(4) != Some(&b'-')
        || !month[..4].bytes().all(|byte| byte.is_ascii_digit())
        || !month[5..].bytes().all(|byte| byte.is_ascii_digit())
        || !(1..=12).contains(&month[5..].parse::<u8>()?)
    {
        return Err("month must use YYYY-MM".into());
    }
    if !matches!(currency, "MN" | "US") {
        return Err("currency must be MN or US".into());
    }
    Ok(())
}

fn collect_movements(
    data: &[u8],
    month: &str,
    currency: &str,
    mode: Mode,
    selected_account: &str,
    selected_annex_type: &str,
    selected_annex: &str,
    selected_document_type: &str,
    selected_document_number: &str,
    table_names: &BTreeMap<(String, String), String>,
) -> Result<(Vec<Movement>, i128, i128), Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let date = optional_column(&headers, "date");
    let dfeccom2 = optional_column(&headers, "dfeccom2");
    let period_date = dfeccom2.or(date).ok_or("journal needs dfeccom2 or date")?;
    let subjournal = column(&headers, "subjournal")?;
    let voucher = column(&headers, "voucher")?;
    let account = column(&headers, "account")?;
    let side = column(&headers, "side")?;
    let annex_type = column(&headers, "annex_type")?;
    let annex = column(&headers, "annex")?;
    let document_type = column(&headers, "document_type")?;
    let document_number = column(&headers, "document_number")?;
    let source_currency = optional_column(&headers, "currency");
    let amount = optional_column(&headers, "amount");
    let mn_amount = optional_column(&headers, "mn_amount");
    let us_amount = optional_column(&headers, "us_amount");
    if mn_amount.is_some() != us_amount.is_some() {
        return Err("journal must include both mn_amount and us_amount columns".into());
    }
    if mn_amount.is_none() && (source_currency.is_none() || amount.is_none()) {
        return Err("journal needs currency and amount or both mn_amount and us_amount".into());
    }
    let cost_center = optional_column(&headers, "cost_center");
    let document_date = optional_column(&headers, "document_date");
    let due_date = optional_column(&headers, "due_date");
    let area = optional_column(&headers, "area");
    let glosa = optional_column(&headers, "glosa");
    let reference_annex_type = optional_column(&headers, "reference_annex_type");
    let reference_annex = optional_column(&headers, "reference_annex");
    let deleted_column = optional_column(&headers, "_deleted");
    let mut movements = Vec::new();
    let mut debit_total = 0_i128;
    let mut credit_total = 0_i128;

    for (index, record) in reader.records().enumerate() {
        let row = record?;
        let row_number = index + 2;
        if row.len() != headers.len() {
            return Err(format!("journal row {row_number} has the wrong number of columns").into());
        }
        if let Some(index) = deleted_column
            && deleted(&row[index]).map_err(|error| format!("journal row {row_number}: {error}"))?
        {
            continue;
        }

        let line_date = row[period_date].trim();
        if line_date.is_empty() && dfeccom2.is_some() {
            continue;
        }
        if !crate::contabilidad::comprobantes::valid_date(line_date) {
            return Err(format!("journal row {row_number} has an invalid date").into());
        }
        let period = line_date
            .get(..7)
            .ok_or_else(|| format!("journal row {row_number} has an invalid normalized date"))?;
        let in_period = match mode {
            Mode::Balance => period == month,
            Mode::Results | Mode::ResultsByCenter => {
                period.get(..4) == month.get(..4) && period <= month
            }
        };
        if row[account].trim() != selected_account
            || row[annex_type].trim() != selected_annex_type
            || row[annex].trim() != selected_annex
            || row[document_type].trim() != selected_document_type
            || row[document_number].trim() != selected_document_number
            || !in_period
        {
            continue;
        }

        let value = amount_for_currency(
            &row,
            currency,
            source_currency,
            amount,
            mn_amount,
            us_amount,
        )
        .map_err(|error| format!("journal row {row_number}: {error}"))?;
        let (debit, credit) = match row[side].trim() {
            "D" => (value, 0),
            "H" => (0, value),
            side => return Err(format!("journal row {row_number} has invalid side {side}").into()),
        };
        debit_total = debit_total
            .checked_add(debit)
            .ok_or("CTBALC14 debit total overflow")?;
        credit_total = credit_total
            .checked_add(credit)
            .ok_or("CTBALC14 credit total overflow")?;

        let center_code = value_at(&row, cost_center).trim();
        let area_code = value_at(&row, area).trim();
        movements.push(Movement {
            subjournal: row[subjournal].trim().to_owned(),
            voucher: row[voucher].trim().to_owned(),
            date: line_date.to_owned(),
            cost_center: center_code.to_owned(),
            cost_center_name: table_names
                .get(&("05".to_owned(), center_code.to_owned()))
                .cloned()
                .unwrap_or_default(),
            debit,
            credit,
            document_type: row[document_type].trim().to_owned(),
            document_number: row[document_number].trim().to_owned(),
            document_date: value_at(&row, document_date).trim().to_owned(),
            due_date: value_at(&row, due_date).trim().to_owned(),
            area: area_code.to_owned(),
            area_name: table_names
                .get(&("26".to_owned(), area_code.to_owned()))
                .cloned()
                .unwrap_or_default(),
            glosa: value_at(&row, glosa).trim().to_owned(),
            reference_annex: format!(
                "{}-{}",
                value_at(&row, reference_annex_type).trim(),
                value_at(&row, reference_annex).trim()
            ),
            source_order: index,
        });
    }
    movements.sort_by(|left, right| {
        left.subjournal
            .cmp(&right.subjournal)
            .then(left.voucher.cmp(&right.voucher))
            .then(left.source_order.cmp(&right.source_order))
    });
    Ok((movements, debit_total, credit_total))
}

fn amount_for_currency(
    row: &csv::StringRecord,
    currency: &str,
    source_currency: Option<usize>,
    amount: Option<usize>,
    mn_amount: Option<usize>,
    us_amount: Option<usize>,
) -> Result<i128, Box<dyn Error>> {
    let value = if let (Some(mn), Some(us)) = (mn_amount, us_amount) {
        if currency == "MN" { &row[mn] } else { &row[us] }
    } else {
        let row_currency = source_currency
            .map(|index| row[index].trim())
            .unwrap_or_default();
        if row_currency != currency {
            return Ok(0);
        }
        &row[amount.ok_or("journal amount column is missing")?]
    };
    let value = value.trim();
    if value.is_empty() {
        return Ok(0);
    }
    let value = cents(value)?;
    if value < 0 {
        return Err("selected currency amount cannot be negative".into());
    }
    Ok(value)
}

fn write_workpaper(
    out: &mut impl Write,
    month: &str,
    currency: &str,
    mode: Mode,
    account: &str,
    account_name: &str,
    annex_type: &str,
    annex: &str,
    annex_name: &str,
    document_type: &str,
    document_number: &str,
    movements: &[Movement],
    debit: i128,
    credit: i128,
) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(HEADERS)?;
    writer.write_record([
        "criteria",
        "partial",
        month,
        currency,
        mode.label(),
        account,
        account_name,
        annex_type,
        annex,
        annex_name,
        document_type,
        document_number,
        "",
        "",
        "",
        "",
        "",
        "0.00",
        "0.00",
        "",
        "",
        "",
        "",
        "",
        "",
    ])?;
    for movement in movements {
        writer.write_record([
            "movement",
            "partial",
            month,
            currency,
            mode.label(),
            account,
            account_name,
            annex_type,
            annex,
            annex_name,
            &movement.document_type,
            &movement.document_number,
            &movement.subjournal,
            &movement.voucher,
            &movement.date,
            &movement.cost_center,
            &movement.cost_center_name,
            &money(movement.debit),
            &money(movement.credit),
            &movement.document_date,
            &movement.due_date,
            &movement.area,
            &movement.area_name,
            &movement.glosa,
            &movement.reference_annex,
        ])?;
    }
    writer.write_record([
        "total",
        "partial",
        month,
        currency,
        mode.label(),
        account,
        account_name,
        annex_type,
        annex,
        annex_name,
        document_type,
        document_number,
        "X",
        "",
        "",
        "TOTAL",
        "",
        &money(debit),
        &money(credit),
        "",
        "",
        "",
        "",
        "",
        "",
    ])?;
    writer.flush()?;
    Ok(())
}

fn load_table_names(data: &[u8]) -> Result<BTreeMap<(String, String), String>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let table = column(&headers, "table")?;
    let code = column(&headers, "code")?;
    let name = column(&headers, "name")?;
    let mut names = BTreeMap::new();
    for (index, record) in reader.records().enumerate() {
        let row = record?;
        if row.len() != headers.len() {
            return Err(format!(
                "general table row {} has the wrong number of columns",
                index + 2
            )
            .into());
        }
        let key = (row[table].trim().to_owned(), row[code].trim().to_owned());
        if names
            .insert(key.clone(), row[name].trim().to_owned())
            .is_some()
        {
            return Err(format!("general table repeats key {} / {}", key.0, key.1).into());
        }
    }
    Ok(names)
}

fn optional_column(headers: &csv::StringRecord, name: &str) -> Option<usize> {
    headers.iter().position(|header| header.trim() == name)
}

fn value_at(row: &csv::StringRecord, column: Option<usize>) -> &str {
    column
        .map(|index| row.get(index).unwrap_or_default())
        .unwrap_or_default()
}
