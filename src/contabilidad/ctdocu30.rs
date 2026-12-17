use crate::{
    contabilidad::importes::{cents, money},
    contabilidad::{anexos, comprobantes},
    vouchers::{self, column},
};
use std::{
    collections::{BTreeMap, HashMap},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

const HEADERS: [&str; 39] = [
    "record_type",
    "parity",
    "mode",
    "group_by",
    "glosa",
    "date_start",
    "date_end",
    "date",
    "criteria",
    "group_code",
    "group_name",
    "account",
    "account_name",
    "cost_center",
    "cost_center_name",
    "area",
    "area_name",
    "income_expense_type",
    "income_format",
    "income_format_name",
    "annex_type",
    "annex",
    "annex_name",
    "reference_annex_type",
    "reference_annex",
    "reference_annex_name",
    "subjournal",
    "voucher",
    "voucher_status",
    "principal_glosa",
    "movement_glosa",
    "document_type",
    "document_number",
    "document_date",
    "due_date",
    "signed_mn",
    "signed_us",
    "exchange_rate",
    "source_row",
];

#[derive(Clone)]
struct CodeRange {
    start: Option<String>,
    end: Option<String>,
}

#[derive(Default)]
struct Filters {
    accounts: Option<CodeRange>,
    annex_type: Option<String>,
    annexes: Option<CodeRange>,
    include_without_annex: bool,
    reference_annex_type: Option<String>,
    reference_annexes: Option<CodeRange>,
    centers: Option<CodeRange>,
    areas: Option<CodeRange>,
    income_type: Option<String>,
    income_type_selected: bool,
    income_formats: Option<CodeRange>,
}

struct Account {
    name: String,
    income_type: String,
    income_format: String,
}

struct State {
    status: String,
    description: String,
}

struct Catalogs {
    table_names: HashMap<(String, String), String>,
    annex_names: BTreeMap<(String, String), anexos::ReportIdentity>,
}

struct Movement {
    source_row: usize,
    group_code: String,
    group_name: String,
    date: String,
    account: String,
    account_name: String,
    cost_center: String,
    cost_center_name: String,
    area: String,
    area_name: String,
    income_type: String,
    income_format: String,
    income_format_name: String,
    annex_type: String,
    annex: String,
    annex_name: String,
    reference_annex_type: String,
    reference_annex: String,
    reference_annex_name: String,
    subjournal: String,
    voucher: String,
    voucher_status: String,
    principal_glosa: String,
    movement_glosa: String,
    document_type: String,
    document_number: String,
    document_date: String,
    due_date: String,
    signed_mn: i128,
    signed_us: i128,
    exchange_rate: String,
}

#[derive(Clone, Copy, Default)]
struct Totals {
    mn: i128,
    us: i128,
}

impl Totals {
    fn add(&mut self, mn: i128, us: i128) -> Result<(), Box<dyn Error>> {
        self.mn = self
            .mn
            .checked_add(mn)
            .ok_or("CTDOCU30 MN amount total overflow")?;
        self.us = self
            .us
            .checked_add(us)
            .ok_or("CTDOCU30 US amount total overflow")?;
        Ok(())
    }
}

pub fn emitir(
    journal: &Path,
    states: &Path,
    accounts: &Path,
    general_tables: Option<&Path>,
    annexes: Option<&Path>,
    date_start: &str,
    date_end: &str,
    group_by: &str,
    mode: &str,
    glosa: &str,
    options: &[String],
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate_selection(date_start, date_end, group_by, mode, glosa)?;
    let filters = parse_filters(options)?;
    validate_filters(&filters, group_by)?;
    let account_data = fs::read(accounts)?;
    let state_data = fs::read(states)?;
    let journal_data = fs::read(journal)?;
    if (group_by == "tipo-ingreso" || filters.income_type.is_some())
        && !has_income_expense_type(&account_data)?
    {
        return Err("accounts CSV needs income_expense_type or PINGEGR for this selection".into());
    }
    if (group_by == "tipo-ingreso" || filters.income_formats.is_some())
        && !has_column(&account_data, "alternate_income_expenses_format")?
    {
        return Err(
            "accounts CSV needs alternate_income_expenses_format for this selection".into(),
        );
    }
    let accounts = load_accounts(&account_data)?;
    let states = load_states(&state_data)?;
    let table_names = general_tables
        .map(|path| load_table_names(&fs::read(path)?))
        .transpose()?
        .unwrap_or_default();
    let annex_names = annexes
        .map(|path| anexos::load_report_identities(&fs::read(path)?))
        .transpose()?
        .unwrap_or_default();
    let catalogs = Catalogs {
        table_names,
        annex_names,
    };
    let movements = select_movements(
        &journal_data,
        &accounts,
        &states,
        &catalogs,
        &filters,
        date_start,
        date_end,
        group_by,
    )?;
    write_workpaper(
        &mut out, &movements, date_start, date_end, group_by, mode, glosa, &filters,
    )?;
    Ok(())
}

fn validate_selection(
    date_start: &str,
    date_end: &str,
    group_by: &str,
    mode: &str,
    glosa: &str,
) -> Result<(), Box<dyn Error>> {
    if !comprobantes::valid_date(date_start)
        || !comprobantes::valid_date(date_end)
        || date_start > date_end
    {
        return Err("date range must be ordered YYYY-MM-DD dates".into());
    }
    if !matches!(group_by, "anexo" | "centro-costo" | "tipo-ingreso") {
        return Err("group must be anexo, centro-costo, or tipo-ingreso".into());
    }
    if !matches!(mode, "datos" | "resumen") {
        return Err("mode must be datos or resumen".into());
    }
    if !matches!(glosa, "principal" | "movimientos" | "ambas") {
        return Err("glosa must be principal, movimientos, or ambas".into());
    }
    Ok(())
}

fn parse_filters(options: &[String]) -> Result<Filters, Box<dyn Error>> {
    let mut filters = Filters::default();
    let mut index = 0;
    while index < options.len() {
        let option = options[index].as_str();
        match option {
            "--cuentas" => {
                ensure_unused(filters.accounts.is_some(), option)?;
                filters.accounts = Some(parse_range(options, &mut index, option)?);
            }
            "--anexo" => {
                ensure_unused(filters.annex_type.is_some(), option)?;
                filters.annex_type = Some(parse_annex_type(options, &mut index, option)?);
                filters.annexes = Some(parse_range(options, &mut index, option)?);
            }
            "--incluir-sin-anexo" => {
                ensure_unused(filters.include_without_annex, option)?;
                filters.include_without_annex = true;
                index += 1;
            }
            "--anexo-referencia" => {
                ensure_unused(filters.reference_annex_type.is_some(), option)?;
                filters.reference_annex_type = Some(parse_annex_type(options, &mut index, option)?);
                filters.reference_annexes = Some(parse_range(options, &mut index, option)?);
            }
            "--centros" => {
                ensure_unused(filters.centers.is_some(), option)?;
                filters.centers = Some(parse_range(options, &mut index, option)?);
            }
            "--areas" => {
                ensure_unused(filters.areas.is_some(), option)?;
                filters.areas = Some(parse_range(options, &mut index, option)?);
            }
            "--tipo-ingreso" => {
                ensure_unused(filters.income_type_selected, option)?;
                let value = options
                    .get(index + 1)
                    .ok_or("--tipo-ingreso needs one value")?;
                if value != "-"
                    && (value.len() != 1 || !value.bytes().all(|b| b.is_ascii_alphanumeric()))
                {
                    return Err("income type must be one alphanumeric character or -".into());
                }
                filters.income_type = (value != "-").then(|| value.clone());
                filters.income_type_selected = true;
                index += 2;
            }
            "--formato-ingreso" => {
                ensure_unused(filters.income_formats.is_some(), option)?;
                filters.income_formats = Some(parse_range(options, &mut index, option)?);
            }
            _ => return Err(format!("unknown CTDOCU30 option {option}").into()),
        }
    }
    Ok(filters)
}

fn ensure_unused(used: bool, option: &str) -> Result<(), Box<dyn Error>> {
    if used {
        return Err(format!("{option} may be supplied only once").into());
    }
    Ok(())
}

fn parse_annex_type(
    options: &[String],
    index: &mut usize,
    option: &str,
) -> Result<String, Box<dyn Error>> {
    let value = options
        .get(*index + 1)
        .ok_or_else(|| format!("{option} needs a type and code range"))?;
    if value.len() != 1 || !value.bytes().all(|byte| byte.is_ascii_alphanumeric()) {
        return Err(format!("{option} type must be one alphanumeric character").into());
    }
    *index += 1;
    Ok(value.clone())
}

fn parse_range(
    options: &[String],
    index: &mut usize,
    option: &str,
) -> Result<CodeRange, Box<dyn Error>> {
    let start = options
        .get(*index + 1)
        .ok_or_else(|| format!("{option} needs a start and end code"))?;
    let end = options
        .get(*index + 2)
        .ok_or_else(|| format!("{option} needs a start and end code"))?;
    let start = (start != "-").then(|| start.clone());
    let end = (end != "-").then(|| end.clone());
    if start.as_ref().is_some_and(String::is_empty)
        || end.as_ref().is_some_and(String::is_empty)
        || (start.is_none() && end.is_none())
        || start
            .as_ref()
            .zip(end.as_ref())
            .is_some_and(|(start, end)| start > end)
    {
        return Err(format!("{option} range must have ordered non-empty bounds").into());
    }
    *index += 3;
    Ok(CodeRange { start, end })
}

fn validate_filters(filters: &Filters, group_by: &str) -> Result<(), Box<dyn Error>> {
    if filters.annex_type.is_some() && group_by != "anexo" {
        return Err("--anexo is available only when grouping by anexo".into());
    }
    if filters.include_without_annex && (filters.annex_type.is_none() || group_by != "anexo") {
        return Err("--incluir-sin-anexo requires --anexo and group anexo".into());
    }
    Ok(())
}

fn load_accounts(data: &[u8]) -> Result<BTreeMap<String, Account>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let code = column(&headers, "code")?;
    let name = column(&headers, "name")?;
    let income_type = optional_column(&headers, "income_expense_type")?
        .or(optional_column(&headers, "legacy_PINGEGR")?)
        .or(optional_column(&headers, "PINGEGR")?);
    let income_format = optional_column(&headers, "alternate_income_expenses_format")?;
    let deleted = headers.iter().position(|header| header == "_deleted");
    let mut accounts = BTreeMap::new();
    for (index, record) in reader.records().enumerate() {
        let row = record?;
        let row_number = index + 2;
        if row.len() != headers.len() {
            return Err(
                format!("accounts row {row_number} has the wrong number of columns").into(),
            );
        }
        if let Some(column) = deleted
            && vouchers::deleted(&row[column])
                .map_err(|error| format!("accounts row {row_number}: {error}"))?
        {
            continue;
        }
        if row[code].trim().is_empty() || row[name].trim().is_empty() {
            return Err(format!("accounts row {row_number} needs code and name").into());
        }
        let account = Account {
            name: row[name].trim().to_owned(),
            income_type: value_at(&row, income_type).trim().to_owned(),
            income_format: value_at(&row, income_format).trim().to_owned(),
        };
        if accounts
            .insert(row[code].trim().to_owned(), account)
            .is_some()
        {
            return Err(format!(
                "accounts row {row_number} duplicates account {}",
                &row[code]
            )
            .into());
        }
    }
    Ok(accounts)
}

fn load_states(data: &[u8]) -> Result<BTreeMap<(String, String), State>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let subjournal = column(&headers, "subjournal")?;
    let voucher = column(&headers, "voucher")?;
    let date = column(&headers, "date")?;
    let status = column(&headers, "status")?;
    let description = optional_column(&headers, "description")?;
    let mut states = BTreeMap::new();
    for (index, record) in reader.records().enumerate() {
        let row = record?;
        let row_number = index + 2;
        if row.len() != headers.len()
            || row[subjournal].trim().is_empty()
            || row[voucher].trim().is_empty()
            || !comprobantes::valid_date(&row[date])
            || !matches!(&row[status], "P" | "F")
        {
            return Err(format!("states row {row_number} is invalid").into());
        }
        let key = (
            row[subjournal].trim().to_owned(),
            row[voucher].trim().to_owned(),
        );
        let state = State {
            status: row[status].to_owned(),
            description: value_at(&row, description).to_owned(),
        };
        if states.insert(key.clone(), state).is_some() {
            return Err(format!("duplicate voucher state {}/{}", key.0, key.1).into());
        }
    }
    Ok(states)
}

fn load_table_names(data: &[u8]) -> Result<HashMap<(String, String), String>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    if reader.headers()?.iter().ne(["table", "code", "name"]) {
        return Err("general-table catalog columns must be table,code,name".into());
    }
    let mut names = HashMap::new();
    for (index, record) in reader.records().enumerate() {
        let row = record?;
        if row.len() != 3 {
            return Err(format!("general-table row {} is invalid", index + 2).into());
        }
        let table = row[0].trim();
        if !matches!(table, "05" | "06" | "26" | "71") {
            continue;
        }
        let code = row[1].trim_end();
        if code.is_empty() {
            continue;
        }
        if names
            .insert(
                (table.to_owned(), code.to_owned()),
                row[2].trim_end().to_owned(),
            )
            .is_some()
        {
            return Err(format!("duplicate Table {table} code {code}").into());
        }
    }
    Ok(names)
}

fn select_movements(
    data: &[u8],
    accounts: &BTreeMap<String, Account>,
    states: &BTreeMap<(String, String), State>,
    catalogs: &Catalogs,
    filters: &Filters,
    date_start: &str,
    date_end: &str,
    group_by: &str,
) -> Result<Vec<Movement>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let date = column(&headers, "date")?;
    let subjournal = column(&headers, "subjournal")?;
    let voucher = column(&headers, "voucher")?;
    let account_code = column(&headers, "account")?;
    let currency = optional_column(&headers, "currency")?;
    let side = column(&headers, "side")?;
    let amount = optional_column(&headers, "amount")?;
    let mn_amount = optional_column(&headers, "mn_amount")?;
    let us_amount = optional_column(&headers, "us_amount")?;
    if mn_amount.is_some() != us_amount.is_some() {
        return Err("journal must include both mn_amount and us_amount columns".into());
    }
    if mn_amount.is_none() && (currency.is_none() || amount.is_none()) {
        return Err("journal needs currency and amount or both mn_amount and us_amount".into());
    }
    let cost_center = optional_column(&headers, "cost_center")?;
    let area = optional_column(&headers, "area")?;
    let annex_type = optional_column(&headers, "annex_type")?;
    let annex = optional_column(&headers, "annex")?;
    let reference_annex_type = optional_column(&headers, "reference_annex_type")?;
    let reference_annex = optional_column(&headers, "reference_annex")?;
    let memo = optional_column(&headers, "memo")?;
    let document_type = optional_column(&headers, "document_type")?;
    let document_number = optional_column(&headers, "document_number")?;
    let document_date = optional_column(&headers, "document_date")?;
    let due_date = optional_column(&headers, "due_date")?;
    let exchange_rate = optional_column(&headers, "exchange_rate")?;
    let deleted = headers.iter().position(|header| header == "_deleted");
    let mut movements = Vec::new();

    for (index, record) in reader.records().enumerate() {
        let row = record?;
        let row_number = index + 2;
        if let Some(column) = deleted
            && vouchers::deleted(&row[column])
                .map_err(|error| format!("journal row {row_number}: {error}"))?
        {
            continue;
        }
        if row.len() != headers.len() || !comprobantes::valid_date(&row[date]) {
            return Err(format!("journal row {row_number} has invalid fields or date").into());
        }
        let line_date = row.get(date).unwrap_or_default();
        if line_date < date_start || line_date > date_end {
            continue;
        }
        let subjournal_code = row[subjournal].trim();
        let voucher_code = row[voucher].trim();
        let Some(state) = states.get(&(subjournal_code.to_owned(), voucher_code.to_owned())) else {
            continue;
        };
        let account = row[account_code].trim();
        let Some(account_info) = accounts.get(account) else {
            continue;
        };
        let center = value_at(&row, cost_center).trim();
        let area_code = value_at(&row, area).trim();
        let main_annex_type = value_at(&row, annex_type).trim();
        let main_annex = value_at(&row, annex).trim();
        let ref_annex_type = value_at(&row, reference_annex_type).trim();
        let ref_annex = value_at(&row, reference_annex).trim();
        let income_type = account_info.income_type.as_str();
        let income_format = account_info.income_format.as_str();

        if !matches_range(account, filters.accounts.as_ref())
            || !matches_range(center, filters.centers.as_ref())
            || !matches_range(area_code, filters.areas.as_ref())
            || !matches_range(income_format, filters.income_formats.as_ref())
            || filters
                .income_type
                .as_deref()
                .is_some_and(|filter| income_type != filter)
            || filters
                .reference_annex_type
                .as_deref()
                .is_some_and(|filter| ref_annex_type != filter)
            || !matches_range(ref_annex, filters.reference_annexes.as_ref())
        {
            continue;
        }
        if group_by == "anexo" {
            if filters.annex_type.as_deref().is_some_and(|filter| {
                main_annex_type != filter
                    && !(filters.include_without_annex && main_annex_type.is_empty())
            }) || !matches_range(main_annex, filters.annexes.as_ref())
                || (!filters.include_without_annex && main_annex.is_empty())
            {
                continue;
            }
        }
        if group_by == "centro-costo" && center.is_empty() {
            continue;
        }
        if group_by == "tipo-ingreso" && income_type.is_empty() {
            continue;
        }

        let account_name = &account_info.name;
        let annex_name = catalogs
            .annex_names
            .get(&(main_annex_type.to_owned(), main_annex.to_owned()))
            .map(|identity| identity.name.clone())
            .unwrap_or_default();
        let reference_annex_name = catalogs
            .annex_names
            .get(&(ref_annex_type.to_owned(), ref_annex.to_owned()))
            .map(|identity| identity.name.clone())
            .unwrap_or_default();
        let center_name = catalogs
            .table_names
            .get(&("05".to_owned(), center.to_owned()))
            .cloned()
            .unwrap_or_default();
        let area_name = catalogs
            .table_names
            .get(&("26".to_owned(), area_code.to_owned()))
            .cloned()
            .unwrap_or_default();
        let income_format_name = catalogs
            .table_names
            .get(&("71".to_owned(), income_format.to_owned()))
            .cloned()
            .unwrap_or_default();
        let annex_group_name = if group_by == "anexo" && main_annex.is_empty() {
            "SIN ANEXO".to_owned()
        } else {
            annex_name.clone()
        };
        let (group_code, group_name) = match group_by {
            "anexo" => (format!("{main_annex_type}-{main_annex}"), annex_group_name),
            "centro-costo" => (center.to_owned(), center_name.clone()),
            "tipo-ingreso" => (
                format!("{income_type}-{income_format}"),
                income_format_name.clone(),
            ),
            _ => unreachable!(),
        };
        let (amount_mn, amount_us) = match (mn_amount, us_amount) {
            (Some(mn_column), Some(us_column))
                if !row[mn_column].is_empty() || !row[us_column].is_empty() =>
            {
                (
                    parse_optional_amount(&row[mn_column], row_number, "mn_amount")?,
                    parse_optional_amount(&row[us_column], row_number, "us_amount")?,
                )
            }
            _ if let (Some(currency_column), Some(amount_column)) = (currency, amount) => {
                let source_amount = cents(&row[amount_column])
                    .map_err(|error| format!("journal row {row_number}: {error}"))?;
                match row[currency_column].trim() {
                    "MN" => (source_amount, 0),
                    "US" => (0, source_amount),
                    _ => {
                        return Err(format!(
                            "journal row {row_number}: currency must be MN or US when dual-currency amounts are empty"
                        )
                        .into());
                    }
                }
            }
            _ => (0, 0),
        };
        let (signed_mn, signed_us) = match &row[side] {
            "D" | "+" => (
                amount_mn.checked_neg().ok_or("MN amount overflow")?,
                amount_us.checked_neg().ok_or("US amount overflow")?,
            ),
            "H" | "-" => (amount_mn, amount_us),
            _ => return Err(format!("journal row {row_number}: invalid side").into()),
        };
        movements.push(Movement {
            source_row: row_number,
            group_code,
            group_name,
            date: row[date].to_owned(),
            account: account.to_owned(),
            account_name: account_name.clone(),
            cost_center: center.to_owned(),
            cost_center_name: center_name,
            area: area_code.to_owned(),
            area_name,
            income_type: income_type.to_owned(),
            income_format: income_format.to_owned(),
            income_format_name,
            annex_type: main_annex_type.to_owned(),
            annex: main_annex.to_owned(),
            annex_name,
            reference_annex_type: ref_annex_type.to_owned(),
            reference_annex: ref_annex.to_owned(),
            reference_annex_name,
            subjournal: subjournal_code.to_owned(),
            voucher: voucher_code.to_owned(),
            voucher_status: state.status.clone(),
            principal_glosa: state.description.clone(),
            movement_glosa: value_at(&row, memo).to_owned(),
            document_type: value_at(&row, document_type).to_owned(),
            document_number: value_at(&row, document_number).to_owned(),
            document_date: value_at(&row, document_date).to_owned(),
            due_date: value_at(&row, due_date).to_owned(),
            signed_mn,
            signed_us,
            exchange_rate: value_at(&row, exchange_rate).to_owned(),
        });
    }
    movements.sort_by(|left, right| match group_by {
        "anexo" => (
            &left.annex_type,
            &left.annex,
            &left.account,
            &left.subjournal,
            &left.voucher,
            &left.cost_center,
            &left.income_type,
            &left.area,
            &left.reference_annex,
            &left.document_type,
            &left.document_number,
            left.source_row,
        )
            .cmp(&(
                &right.annex_type,
                &right.annex,
                &right.account,
                &right.subjournal,
                &right.voucher,
                &right.cost_center,
                &right.income_type,
                &right.area,
                &right.reference_annex,
                &right.document_type,
                &right.document_number,
                right.source_row,
            )),
        "centro-costo" => (
            &left.cost_center,
            &left.account,
            &left.subjournal,
            &left.voucher,
            &left.annex,
            &left.income_type,
            &left.area,
            &left.reference_annex,
            &left.document_type,
            &left.document_number,
            left.source_row,
        )
            .cmp(&(
                &right.cost_center,
                &right.account,
                &right.subjournal,
                &right.voucher,
                &right.annex,
                &right.income_type,
                &right.area,
                &right.reference_annex,
                &right.document_type,
                &right.document_number,
                right.source_row,
            )),
        "tipo-ingreso" => (
            &left.income_format,
            &left.income_type,
            &left.account,
            &left.subjournal,
            &left.voucher,
            &left.annex,
            &left.cost_center,
            &left.area,
            &left.reference_annex,
            &left.document_type,
            &left.document_number,
            left.source_row,
        )
            .cmp(&(
                &right.income_format,
                &right.income_type,
                &right.account,
                &right.subjournal,
                &right.voucher,
                &right.annex,
                &right.cost_center,
                &right.area,
                &right.reference_annex,
                &right.document_type,
                &right.document_number,
                right.source_row,
            )),
        _ => unreachable!(),
    });
    Ok(movements)
}

fn write_workpaper(
    out: &mut impl Write,
    movements: &[Movement],
    date_start: &str,
    date_end: &str,
    group_by: &str,
    mode: &str,
    glosa: &str,
    filters: &Filters,
) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(Vec::new());
    writer.write_record(HEADERS)?;
    let mut criteria = blank_record();
    set(&mut criteria, "record_type", "criteria");
    set(&mut criteria, "parity", "partial");
    set(&mut criteria, "mode", mode);
    set(&mut criteria, "group_by", group_by);
    set(&mut criteria, "glosa", glosa);
    set(&mut criteria, "date_start", date_start);
    set(&mut criteria, "date_end", date_end);
    set(&mut criteria, "criteria", &criteria_text(filters));
    writer.write_record(criteria)?;

    if mode == "datos" {
        write_detail_rows(
            &mut writer,
            movements,
            date_start,
            date_end,
            group_by,
            glosa,
            filters,
        )?;
    } else {
        let mut groups = BTreeMap::<(String, String, String), Totals>::new();
        let mut grand_total = Totals::default();
        for movement in movements {
            let order_key = match group_by {
                "anexo" => &movement.group_code,
                "centro-costo" => &movement.cost_center,
                "tipo-ingreso" => &movement.income_format,
                _ => unreachable!(),
            };
            let key = (
                order_key.clone(),
                movement.group_code.clone(),
                movement.group_name.clone(),
            );
            groups
                .entry(key)
                .or_default()
                .add(movement.signed_mn, movement.signed_us)?;
            grand_total.add(movement.signed_mn, movement.signed_us)?;
        }
        let has_groups = !groups.is_empty();
        for ((_, group_code, group_name), totals) in groups {
            let mut row = selected_record(date_start, date_end, group_by, mode, glosa, filters);
            set(&mut row, "record_type", "summary");
            set(&mut row, "group_code", &group_code);
            set(&mut row, "group_name", &group_name);
            set(&mut row, "signed_mn", &money(totals.mn));
            set(&mut row, "signed_us", &money(totals.us));
            writer.write_record(row)?;
        }
        if has_groups {
            writer.write_record(total_record(
                "grand_total",
                date_start,
                date_end,
                group_by,
                mode,
                glosa,
                filters,
                None,
                None,
                grand_total,
            ))?;
        }
    }
    writer.flush()?;
    out.write_all(&writer.into_inner()?)?;
    Ok(())
}

fn write_detail_rows(
    writer: &mut csv::Writer<Vec<u8>>,
    movements: &[Movement],
    date_start: &str,
    date_end: &str,
    group_by: &str,
    glosa: &str,
    filters: &Filters,
) -> Result<(), Box<dyn Error>> {
    let mut grand_total = Totals::default();
    let mut group_start = 0;
    while group_start < movements.len() {
        let group = &movements[group_start];
        let mut group_end = group_start + 1;
        while group_end < movements.len() && movements[group_end].group_code == group.group_code {
            group_end += 1;
        }
        writer.write_record(hierarchy_record(
            "group", date_start, date_end, group_by, "datos", glosa, filters, group,
        ))?;

        let mut group_total = Totals::default();
        let mut account_start = group_start;
        while account_start < group_end {
            let account = &movements[account_start];
            let mut account_end = account_start + 1;
            while account_end < group_end && movements[account_end].account == account.account {
                account_end += 1;
            }
            writer.write_record(hierarchy_record(
                "account", date_start, date_end, group_by, "datos", glosa, filters, account,
            ))?;

            let mut account_total = Totals::default();
            for movement in &movements[account_start..account_end] {
                writer.write_record(movement_record(
                    movement, date_start, date_end, group_by, "datos", glosa, filters,
                ))?;
                account_total.add(movement.signed_mn, movement.signed_us)?;
                group_total.add(movement.signed_mn, movement.signed_us)?;
                grand_total.add(movement.signed_mn, movement.signed_us)?;
            }
            writer.write_record(total_record(
                "account_total",
                date_start,
                date_end,
                group_by,
                "datos",
                glosa,
                filters,
                Some(group),
                Some(account),
                account_total,
            ))?;
            account_start = account_end;
        }
        writer.write_record(total_record(
            "group_total",
            date_start,
            date_end,
            group_by,
            "datos",
            glosa,
            filters,
            Some(group),
            None,
            group_total,
        ))?;
        group_start = group_end;
    }
    if !movements.is_empty() {
        writer.write_record(total_record(
            "grand_total",
            date_start,
            date_end,
            group_by,
            "datos",
            glosa,
            filters,
            None,
            None,
            grand_total,
        ))?;
    }
    Ok(())
}

fn hierarchy_record(
    record_type: &str,
    date_start: &str,
    date_end: &str,
    group_by: &str,
    mode: &str,
    glosa: &str,
    filters: &Filters,
    movement: &Movement,
) -> Vec<String> {
    let mut row = selected_record(date_start, date_end, group_by, mode, glosa, filters);
    set(&mut row, "record_type", record_type);
    set(&mut row, "group_code", &movement.group_code);
    set(&mut row, "group_name", &movement.group_name);
    if record_type == "account" {
        set(&mut row, "account", &movement.account);
        set(&mut row, "account_name", &movement.account_name);
    }
    row
}

fn total_record(
    record_type: &str,
    date_start: &str,
    date_end: &str,
    group_by: &str,
    mode: &str,
    glosa: &str,
    filters: &Filters,
    group: Option<&Movement>,
    account: Option<&Movement>,
    totals: Totals,
) -> Vec<String> {
    let mut row = selected_record(date_start, date_end, group_by, mode, glosa, filters);
    set(&mut row, "record_type", record_type);
    if let Some(group) = group {
        set(&mut row, "group_code", &group.group_code);
        set(&mut row, "group_name", &group.group_name);
    }
    if let Some(account) = account {
        set(&mut row, "account", &account.account);
        set(&mut row, "account_name", &account.account_name);
    }
    set(&mut row, "signed_mn", &money(totals.mn));
    set(&mut row, "signed_us", &money(totals.us));
    row
}

fn selected_record(
    date_start: &str,
    date_end: &str,
    group_by: &str,
    mode: &str,
    glosa: &str,
    filters: &Filters,
) -> Vec<String> {
    let mut row = blank_record();
    set(&mut row, "parity", "partial");
    set(&mut row, "mode", mode);
    set(&mut row, "group_by", group_by);
    set(&mut row, "glosa", glosa);
    set(&mut row, "date_start", date_start);
    set(&mut row, "date_end", date_end);
    set(&mut row, "criteria", &criteria_text(filters));
    row
}

fn movement_record(
    movement: &Movement,
    date_start: &str,
    date_end: &str,
    group_by: &str,
    mode: &str,
    glosa: &str,
    filters: &Filters,
) -> Vec<String> {
    let mut row = selected_record(date_start, date_end, group_by, mode, glosa, filters);
    set(&mut row, "record_type", "movement");
    set(&mut row, "group_code", &movement.group_code);
    set(&mut row, "group_name", &movement.group_name);
    set(&mut row, "date", &movement.date);
    set(&mut row, "account", &movement.account);
    set(&mut row, "account_name", &movement.account_name);
    set(&mut row, "cost_center", &movement.cost_center);
    set(&mut row, "cost_center_name", &movement.cost_center_name);
    set(&mut row, "area", &movement.area);
    set(&mut row, "area_name", &movement.area_name);
    set(&mut row, "income_expense_type", &movement.income_type);
    set(&mut row, "income_format", &movement.income_format);
    set(&mut row, "income_format_name", &movement.income_format_name);
    set(&mut row, "annex_type", &movement.annex_type);
    set(&mut row, "annex", &movement.annex);
    set(&mut row, "annex_name", &movement.annex_name);
    set(
        &mut row,
        "reference_annex_type",
        &movement.reference_annex_type,
    );
    set(&mut row, "reference_annex", &movement.reference_annex);
    set(
        &mut row,
        "reference_annex_name",
        &movement.reference_annex_name,
    );
    set(&mut row, "subjournal", &movement.subjournal);
    set(&mut row, "voucher", &movement.voucher);
    set(&mut row, "voucher_status", &movement.voucher_status);
    set(&mut row, "principal_glosa", &movement.principal_glosa);
    set(&mut row, "movement_glosa", &movement.movement_glosa);
    set(&mut row, "document_type", &movement.document_type);
    set(&mut row, "document_number", &movement.document_number);
    set(&mut row, "document_date", &movement.document_date);
    set(&mut row, "due_date", &movement.due_date);
    set(&mut row, "signed_mn", &money(movement.signed_mn));
    set(&mut row, "signed_us", &money(movement.signed_us));
    set(&mut row, "exchange_rate", &movement.exchange_rate);
    set(&mut row, "source_row", &movement.source_row.to_string());
    row
}

fn blank_record() -> Vec<String> {
    vec![String::new(); HEADERS.len()]
}

fn set(row: &mut [String], field: &str, value: &str) {
    let index = HEADERS
        .iter()
        .position(|header| *header == field)
        .expect("known CTDOCU30 CSV field");
    row[index] = value.to_owned();
}

fn criteria_text(filters: &Filters) -> String {
    let mut values = Vec::new();
    append_range(&mut values, "cuentas", filters.accounts.as_ref());
    if let Some(kind) = &filters.annex_type {
        values.push(format!("anexo={kind}"));
        append_range(&mut values, "anexo_codigo", filters.annexes.as_ref());
    }
    if filters.include_without_annex {
        values.push("incluir_sin_anexo=true".to_owned());
    }
    if let Some(kind) = &filters.reference_annex_type {
        values.push(format!("anexo_referencia={kind}"));
        append_range(
            &mut values,
            "anexo_referencia_codigo",
            filters.reference_annexes.as_ref(),
        );
    }
    append_range(&mut values, "centros", filters.centers.as_ref());
    append_range(&mut values, "areas", filters.areas.as_ref());
    if filters.income_type_selected {
        values.push(format!(
            "tipo_ingreso={}",
            filters.income_type.as_deref().unwrap_or("todos")
        ));
    }
    append_range(
        &mut values,
        "formato_ingreso",
        filters.income_formats.as_ref(),
    );
    if values.is_empty() {
        "sin_filtros_adicionales".to_owned()
    } else {
        values.join(";")
    }
}

fn append_range(values: &mut Vec<String>, label: &str, range: Option<&CodeRange>) {
    if let Some(range) = range {
        values.push(format!(
            "{label}={}-{}",
            range.start.as_deref().unwrap_or(""),
            range.end.as_deref().unwrap_or("")
        ));
    }
}

fn matches_range(value: &str, range: Option<&CodeRange>) -> bool {
    range.is_none_or(|range| {
        range
            .start
            .as_ref()
            .is_none_or(|start| value >= start.as_str())
            && range.end.as_ref().is_none_or(|end| value <= end.as_str())
    })
}

fn optional_column(
    headers: &csv::StringRecord,
    name: &str,
) -> Result<Option<usize>, Box<dyn Error>> {
    let mut matches = headers
        .iter()
        .enumerate()
        .filter(|(_, header)| *header == name)
        .map(|(index, _)| index);
    let result = matches.next();
    if matches.next().is_some() {
        return Err(format!("CSV has more than one {name} column").into());
    }
    Ok(result)
}

fn value_at(row: &csv::StringRecord, index: Option<usize>) -> &str {
    index.map(|index| &row[index]).unwrap_or("")
}

fn has_income_expense_type(data: &[u8]) -> Result<bool, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?;
    Ok(["income_expense_type", "legacy_PINGEGR", "PINGEGR"]
        .iter()
        .any(|name| headers.iter().any(|header| header == *name)))
}

fn has_column(data: &[u8], name: &str) -> Result<bool, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    Ok(reader.headers()?.iter().any(|header| header == name))
}

fn parse_optional_amount(value: &str, row: usize, field: &str) -> Result<i128, Box<dyn Error>> {
    if value.is_empty() {
        Ok(0)
    } else {
        cents(value).map_err(|error| format!("journal row {row}: invalid {field}: {error}").into())
    }
}
