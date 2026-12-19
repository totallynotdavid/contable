use super::{centros_costo, comprobantes, consolidacion, importes, periodos, plan_de_cuentas};
use crate::vouchers::{self, column};
use std::{
    collections::{BTreeMap, HashMap},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

const HEADERS: [&str; 30] = [
    "record_type",
    "parity",
    "month",
    "currency",
    "date_basis",
    "cost_center",
    "cost_center_name",
    "annex_type",
    "annex",
    "annex_name",
    "rubric",
    "rubric_name",
    "account",
    "account_name",
    "voucher_date",
    "document_date",
    "subjournal",
    "voucher",
    "document_type",
    "document_number",
    "memo",
    "debit",
    "credit",
    "filter_center_start",
    "filter_center_end",
    "filter_detail_mode",
    "filter_annex_type_start",
    "filter_annex_code_start",
    "filter_annex_type_end",
    "filter_annex_code_end",
];

pub struct Selection<'a> {
    pub month: &'a str,
    pub currency: &'a str,
    pub center_start: &'a str,
    pub center_end: &'a str,
    pub detail_mode: &'a str,
    pub date_basis: &'a str,
    pub annex_range: Option<AnnexRange<'a>>,
}

#[derive(Clone, Copy)]
pub struct AnnexRange<'a> {
    pub type_start: &'a str,
    pub code_start: &'a str,
    pub type_end: &'a str,
    pub code_end: &'a str,
}

struct Account {
    name: String,
    rubric: String,
    annex_type: String,
    requires_cost_center: bool,
}

#[derive(Clone, Copy, Default)]
struct Amounts {
    debit: i128,
    credit: i128,
}

impl Amounts {
    fn add(&mut self, other: Self) -> Result<(), Box<dyn Error>> {
        self.debit = self
            .debit
            .checked_add(other.debit)
            .ok_or("CTCOST28 debit total overflow")?;
        self.credit = self
            .credit
            .checked_add(other.credit)
            .ok_or("CTCOST28 credit total overflow")?;
        Ok(())
    }
}

#[derive(Clone)]
struct Row {
    record_type: String,
    cost_center: String,
    cost_center_name: String,
    annex_type: String,
    annex: String,
    annex_name: String,
    rubric: String,
    rubric_name: String,
    account: String,
    account_name: String,
    voucher_date: String,
    document_date: String,
    subjournal: String,
    voucher: String,
    document_type: String,
    document_number: String,
    memo: String,
    amounts: Amounts,
}

pub fn emitir(
    periods: &Path,
    states: &Path,
    journal: &Path,
    accounts: &Path,
    rates: &Path,
    formats: &Path,
    centers_path: &Path,
    annexes: &Path,
    document_types: &Path,
    selection: Selection<'_>,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate_selection(&selection)?;
    let month = periodos::MesContable::parse(selection.month)?;
    periodos::validar_consolidado_mes(periods, month)?;
    consolidacion::verificar_con_referencias(
        states,
        journal,
        accounts,
        rates,
        selection.month,
        Some(centers_path),
        Some(annexes),
        Some(document_types),
        std::io::sink(),
    )?;

    let centers = centros_costo::load_centers(&fs::read(centers_path)?)?;
    validate_center_range(&centers, selection.center_start, selection.center_end)?;
    let account_map = load_accounts(&fs::read(accounts)?)?;
    let rubric_names = load_rubric_names(formats)?;
    let annex_names = load_annexes(annexes)?;
    let mut rows = select_rows(
        journal,
        &account_map,
        &rubric_names,
        &centers,
        &annex_names,
        &selection,
    )?;

    if selection.detail_mode == "resumen" {
        rows = summarize(rows)?;
    }
    write_report(&mut out, &rows, &selection)
}

fn validate_selection(selection: &Selection<'_>) -> Result<(), Box<dyn Error>> {
    periodos::MesContable::parse(selection.month)?;
    if !matches!(selection.currency, "MN" | "US") {
        return Err("currency must be MN or US".into());
    }
    if !matches!(selection.detail_mode, "detallado" | "resumen") {
        return Err("detail mode must be detallado or resumen".into());
    }
    if !matches!(selection.date_basis, "voucher" | "document") {
        return Err("date basis must be voucher or document".into());
    }
    if selection.center_start > selection.center_end {
        return Err("cost-center start must not be greater than end".into());
    }
    if let Some(range) = selection.annex_range {
        validate_annex_key(range.type_start, range.code_start)?;
        validate_annex_key(range.type_end, range.code_end)?;
        if (range.type_start, range.code_start) > (range.type_end, range.code_end) {
            return Err("annex start must not be greater than annex end".into());
        }
    }
    Ok(())
}

fn validate_annex_key(annex_type: &str, annex_code: &str) -> Result<(), Box<dyn Error>> {
    if annex_type.len() != 1 || !annex_type.bytes().all(|byte| byte.is_ascii_alphanumeric()) {
        return Err("annex type must be one ASCII letter or digit".into());
    }
    if annex_code.is_empty()
        || annex_code.len() > 18
        || !annex_code.bytes().all(|byte| byte.is_ascii_alphanumeric())
    {
        return Err("annex code must contain 1 to 18 ASCII letters or digits".into());
    }
    Ok(())
}

fn validate_center_range(
    centers: &BTreeMap<String, String>,
    start: &str,
    end: &str,
) -> Result<(), Box<dyn Error>> {
    if !centers.contains_key(start) {
        return Err(format!("unknown initial cost center {start}").into());
    }
    if !centers.contains_key(end) {
        return Err(format!("unknown final cost center {end}").into());
    }
    Ok(())
}

fn load_accounts(data: &[u8]) -> Result<HashMap<String, Account>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let code = column(&headers, "code")?;
    let name = column(&headers, "name")?;
    let cost_format = column(&headers, "cost_format")?;
    let annex_type = column(&headers, "annex_type")?;
    let requires_center = column(&headers, "requires_cost_center")?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let mut accounts = HashMap::new();

    for (index, row) in reader.records().enumerate() {
        let row = row?;
        if let Some(deleted_column) = deleted_column
            && vouchers::deleted(&row[deleted_column])
                .map_err(|error| format!("account row {}: {error}", index + 2))?
        {
            continue;
        }
        let account_code = row[code].trim().to_owned();
        let account = Account {
            name: row[name].trim().to_owned(),
            rubric: row[cost_format].trim().to_owned(),
            annex_type: row[annex_type].trim().to_owned(),
            requires_cost_center: plan_de_cuentas::cost_center_enabled(
                &row[requires_center],
                &account_code,
            )?,
        };
        if accounts.insert(account_code.clone(), account).is_some() {
            return Err(format!("duplicate account {account_code}").into());
        }
    }
    Ok(accounts)
}

fn load_rubric_names(path: &Path) -> Result<HashMap<String, String>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let table = column(&headers, "table")?;
    let code = column(&headers, "code")?;
    let name = column(&headers, "name")?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let mut rubrics = HashMap::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        if row[table].trim() != "12" {
            continue;
        }
        if let Some(deleted_column) = deleted_column
            && vouchers::deleted(&row[deleted_column])
                .map_err(|error| format!("general table row {}: {error}", index + 2))?
        {
            continue;
        }
        let rubric = row[code].trim().to_owned();
        if !rubric.is_empty()
            && rubrics
                .insert(rubric.clone(), row[name].trim().to_owned())
                .is_some()
        {
            return Err(format!("duplicate Table 12 rubric {rubric}").into());
        }
    }
    Ok(rubrics)
}

fn load_annexes(path: &Path) -> Result<HashMap<(String, String), String>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let annex_type = column(&headers, "type")?;
    let code = column(&headers, "code")?;
    let name = column(&headers, "name")?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let mut annexes = HashMap::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        if let Some(deleted_column) = deleted_column
            && vouchers::deleted(&row[deleted_column])
                .map_err(|error| format!("annex row {}: {error}", index + 2))?
        {
            continue;
        }
        let key = (
            row[annex_type].trim().to_owned(),
            row[code].trim().to_owned(),
        );
        if key.0.is_empty() || key.1.is_empty() {
            continue;
        }
        if annexes
            .insert(key.clone(), row[name].trim().to_owned())
            .is_some()
        {
            return Err(format!("duplicate annex {}/{}", key.0, key.1).into());
        }
    }
    Ok(annexes)
}

fn select_rows(
    journal_path: &Path,
    accounts: &HashMap<String, Account>,
    rubric_names: &HashMap<String, String>,
    centers: &BTreeMap<String, String>,
    annex_names: &HashMap<(String, String), String>,
    selection: &Selection<'_>,
) -> Result<Vec<Row>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(journal_path)?;
    let headers = reader.headers()?.clone();
    let voucher_date = column(&headers, "date")?;
    let document_date = column(&headers, "document_date")?;
    let account_column = column(&headers, "account")?;
    let annex_column = column(&headers, "annex")?;
    let center_column = column(&headers, "cost_center")?;
    let currency_column = column(&headers, "currency")?;
    let side_column = column(&headers, "side")?;
    let amount_column = column(&headers, "amount")?;
    let subjournal = column(&headers, "subjournal")?;
    let voucher = column(&headers, "voucher")?;
    let document_type = optional_column(&headers, "document_type")?;
    let document_number = optional_column(&headers, "document_number")?;
    let memo = optional_column(&headers, "memo")?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let mut result = Vec::new();

    for (index, record) in reader.records().enumerate() {
        let row = record?;
        let row_number = index + 2;
        if vouchers::journal_row_is_deleted(&row, deleted_column, row_number)? {
            continue;
        }
        if row.get(currency_column) != Some(selection.currency) {
            continue;
        }
        let selected_date = match selection.date_basis {
            "voucher" => row.get(voucher_date).unwrap_or_default(),
            "document" => row.get(document_date).unwrap_or_default(),
            _ => unreachable!("date basis validated"),
        };
        if selected_date.is_empty() {
            continue;
        }
        if !comprobantes::valid_date(selected_date) {
            return Err(format!("journal row {row_number}: invalid selected date").into());
        }
        if selected_date.get(..7) != Some(selection.month) {
            continue;
        }
        let center_code = &row[center_column];
        if center_code < selection.center_start || center_code > selection.center_end {
            continue;
        }
        let Some(center_name) = centers.get(center_code) else {
            return Err(
                format!("journal row {row_number}: unknown cost center {center_code}").into(),
            );
        };
        let account_code = &row[account_column];
        let account = accounts
            .get(account_code)
            .ok_or_else(|| format!("journal row {row_number}: unknown account {account_code}"))?;
        if !account.requires_cost_center || account.annex_type.is_empty() {
            continue;
        }
        let annex_code = &row[annex_column];
        if selection.annex_range.is_some_and(|range| {
            (account.annex_type.as_str(), annex_code) < (range.type_start, range.code_start)
                || (account.annex_type.as_str(), annex_code) > (range.type_end, range.code_end)
        }) {
            continue;
        }

        let annex_name = if annex_code.is_empty() {
            String::new()
        } else {
            annex_names
                .get(&(account.annex_type.clone(), annex_code.to_owned()))
                .cloned()
                .ok_or_else(|| {
                    format!(
                        "journal row {row_number}: unknown annex {}/{}",
                        account.annex_type, annex_code
                    )
                })?
        };
        let value = importes::cents(&row[amount_column])
            .map_err(|error| format!("journal row {row_number}: {error}"))?;
        let mut amounts = Amounts::default();
        match row[side_column].as_ref() {
            "D" | "+" => amounts.debit = value,
            "H" | "-" => amounts.credit = value,
            side => {
                return Err(format!("journal row {row_number}: invalid side {side}").into());
            }
        }
        let rubric = account.rubric.clone();
        result.push(Row {
            record_type: "detail".to_owned(),
            cost_center: center_code.to_owned(),
            cost_center_name: center_name.clone(),
            annex_type: account.annex_type.clone(),
            annex: annex_code.to_owned(),
            annex_name,
            rubric_name: rubric_names.get(&rubric).cloned().unwrap_or_default(),
            rubric,
            account: account_code.to_owned(),
            account_name: account.name.clone(),
            voucher_date: row[voucher_date].to_owned(),
            document_date: row[document_date].to_owned(),
            subjournal: row[subjournal].to_owned(),
            voucher: row[voucher].to_owned(),
            document_type: value_at(&row, document_type).to_owned(),
            document_number: value_at(&row, document_number).to_owned(),
            memo: value_at(&row, memo).to_owned(),
            amounts,
        });
    }
    Ok(result)
}

fn optional_column(
    headers: &csv::StringRecord,
    name: &str,
) -> Result<Option<usize>, Box<dyn Error>> {
    let mut columns = headers
        .iter()
        .enumerate()
        .filter(|(_, header)| *header == name)
        .map(|(index, _)| index);
    let found = columns.next();
    if columns.next().is_some() {
        return Err(format!("duplicate column {name}").into());
    }
    Ok(found)
}

fn value_at(row: &csv::StringRecord, column: Option<usize>) -> &str {
    column.map_or("", |index| &row[index])
}

fn summarize(rows: Vec<Row>) -> Result<Vec<Row>, Box<dyn Error>> {
    let mut summary = BTreeMap::<(String, String, String, String), Row>::new();
    for row in rows {
        let key = (
            row.cost_center.clone(),
            row.annex_type.clone(),
            row.annex.clone(),
            row.rubric.clone(),
        );
        if let Some(existing) = summary.get_mut(&key) {
            existing.amounts.add(row.amounts)?;
        } else {
            let mut row = row;
            row.record_type = "rubric_summary".to_owned();
            row.account.clear();
            row.account_name.clear();
            row.voucher_date.clear();
            row.document_date.clear();
            row.subjournal.clear();
            row.voucher.clear();
            row.document_type.clear();
            row.document_number.clear();
            row.memo.clear();
            summary.insert(key, row);
        }
    }
    Ok(summary.into_values().collect())
}

fn write_report(
    out: &mut impl Write,
    rows: &[Row],
    selection: &Selection<'_>,
) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(HEADERS)?;
    let (type_start, code_start, type_end, code_end) = selection
        .annex_range
        .map(|range| {
            (
                range.type_start,
                range.code_start,
                range.type_end,
                range.code_end,
            )
        })
        .unwrap_or(("", "", "", ""));
    let mut criteria = vec![String::new(); HEADERS.len()];
    criteria[0] = "criteria".to_owned();
    criteria[1] = "partial".to_owned();
    criteria[2] = selection.month.to_owned();
    criteria[3] = selection.currency.to_owned();
    criteria[4] = selection.date_basis.to_owned();
    criteria[23] = selection.center_start.to_owned();
    criteria[24] = selection.center_end.to_owned();
    criteria[25] = selection.detail_mode.to_owned();
    criteria[26] = type_start.to_owned();
    criteria[27] = code_start.to_owned();
    criteria[28] = type_end.to_owned();
    criteria[29] = code_end.to_owned();
    writer.write_record(criteria)?;

    let mut total = Amounts::default();
    for row in rows {
        total.add(row.amounts)?;
        write_row(&mut writer, row, selection)?;
    }
    if !rows.is_empty() {
        let total_row = Row {
            record_type: "grand_total".to_owned(),
            cost_center: String::new(),
            cost_center_name: String::new(),
            annex_type: String::new(),
            annex: String::new(),
            annex_name: String::new(),
            rubric: String::new(),
            rubric_name: String::new(),
            account: String::new(),
            account_name: String::new(),
            voucher_date: String::new(),
            document_date: String::new(),
            subjournal: String::new(),
            voucher: String::new(),
            document_type: String::new(),
            document_number: String::new(),
            memo: String::new(),
            amounts: total,
        };
        write_row(&mut writer, &total_row, selection)?;
    }
    writer.flush()?;
    Ok(())
}

fn write_row<W: Write>(
    writer: &mut csv::Writer<W>,
    row: &Row,
    selection: &Selection<'_>,
) -> Result<(), Box<dyn Error>> {
    let range = selection.annex_range;
    writer.write_record([
        row.record_type.as_str(),
        "partial",
        selection.month,
        selection.currency,
        selection.date_basis,
        row.cost_center.as_str(),
        row.cost_center_name.as_str(),
        row.annex_type.as_str(),
        row.annex.as_str(),
        row.annex_name.as_str(),
        row.rubric.as_str(),
        row.rubric_name.as_str(),
        row.account.as_str(),
        row.account_name.as_str(),
        row.voucher_date.as_str(),
        row.document_date.as_str(),
        row.subjournal.as_str(),
        row.voucher.as_str(),
        row.document_type.as_str(),
        row.document_number.as_str(),
        row.memo.as_str(),
        &importes::money(row.amounts.debit),
        &importes::money(row.amounts.credit),
        selection.center_start,
        selection.center_end,
        selection.detail_mode,
        range.map_or("", |value| value.type_start),
        range.map_or("", |value| value.code_start),
        range.map_or("", |value| value.type_end),
        range.map_or("", |value| value.code_end),
    ])?;
    Ok(())
}
