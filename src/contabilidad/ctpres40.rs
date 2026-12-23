use crate::{
    contabilidad::{
        centros_costo,
        comprobantes::{
            self, EstadoComprobanteTipo, JournalAmounts, conversion, valid_date,
            validar_comprobante_finalizado,
        },
        ctpres30,
        importes::money,
        plan_de_cuentas, tipo_cambio,
    },
    vouchers::{column, deleted, journal_row_is_deleted},
};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

const HEADERS: [&str; 24] = [
    "record_type",
    "parity",
    "currency",
    "budget_currency",
    "month_limit",
    "rate_date",
    "cost_center_start",
    "cost_center_end",
    "period",
    "account",
    "account_name",
    "execution",
    "budget",
    "variance_percent",
    "ytd_execution",
    "ytd_budget",
    "ytd_variance",
    "ytd_percent_variance",
    "center_selection",
    "selected_centers",
    "account_mode",
    "rubric_table",
    "rubric_code",
    "rubric_name",
];

#[derive(Clone, Copy)]
pub struct Selection<'a> {
    pub currency: &'a str,
    pub month_limit: &'a str,
    pub rate_date: &'a str,
    pub cost_center_start: &'a str,
    pub cost_center_end: &'a str,
    pub selected_centers_path: Option<&'a Path>,
    pub include_unclassified: bool,
    pub rubric_table: Option<&'a str>,
    pub general_tables_path: Option<&'a Path>,
}

#[derive(Clone)]
struct Account {
    name: String,
    income_expense: String,
    requires_cost_center: bool,
    rubric_code: String,
    rubric_name: String,
}

#[derive(Clone)]
enum CenterFilter {
    Range {
        start: String,
        end: String,
    },
    List {
        codes: Vec<String>,
        membership: HashSet<String>,
    },
}

impl CenterFilter {
    fn includes(&self, center: &str) -> bool {
        match self {
            Self::Range { start, end } => center >= start.as_str() && center <= end.as_str(),
            Self::List { membership, .. } => membership.contains(center),
        }
    }

    fn selection_name(&self) -> &'static str {
        match self {
            Self::Range { .. } => "range",
            Self::List { .. } => "selected",
        }
    }

    fn selected_codes(&self) -> String {
        match self {
            Self::Range { .. } => String::new(),
            Self::List { codes, .. } => codes.join("|"),
        }
    }
}

#[derive(Clone, Default)]
struct AccountMonths {
    execution: [i128; 12],
    budget: [i128; 12],
}

#[derive(Clone)]
struct VoucherState {
    status: EstadoComprobanteTipo,
    hash: String,
}

type VoucherKey = (String, String, String);

pub fn emitir(
    budget_path: &Path,
    journal_path: &Path,
    states_path: &Path,
    accounts_path: &Path,
    centers_path: &Path,
    rates_path: Option<&Path>,
    selection: Selection<'_>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate_selection(selection)?;
    let budget_rows = ctpres30::read_report_rows(&fs::read(budget_path)?)?;
    let budget_currency = budget_rows
        .first()
        .map(|row| row.currency.clone())
        .ok_or("budget file contains no entries")?;
    let centers = centros_costo::load_centers(&fs::read(centers_path)?)?;
    let center_filter = match selection.selected_centers_path {
        Some(path) => {
            let codes = load_selected_centers(path, &centers)?;
            let membership = codes.iter().cloned().collect();
            CenterFilter::List { codes, membership }
        }
        None => {
            for endpoint in [selection.cost_center_start, selection.cost_center_end] {
                if !centers.contains_key(endpoint) {
                    return Err(format!("unknown cost-center range endpoint {endpoint}").into());
                }
            }
            CenterFilter::Range {
                start: selection.cost_center_start.to_owned(),
                end: selection.cost_center_end.to_owned(),
            }
        }
    };
    let rubric_names = match (selection.rubric_table, selection.general_tables_path) {
        (Some(table), Some(path)) => Some(load_rubric_names(path, table)?),
        (None, None) => None,
        _ => return Err("rubric table and general-table CSV must be supplied together".into()),
    };
    let accounts = load_accounts(
        &fs::read(accounts_path)?,
        selection.include_unclassified,
        selection.rubric_table,
        rubric_names.as_ref(),
    )?;

    let rate = if budget_currency == selection.currency {
        None
    } else {
        if selection.rate_date == "-" {
            return Err("currency conversion requires a rate date".into());
        }
        let path = rates_path.ok_or("currency conversion requires an exchange-rate CSV")?;
        let value = tipo_cambio::resolver_tasa(path, selection.rate_date, "US", "sell")?;
        Some(tipo_cambio::rate_units(&value)?)
    };

    let mut grouped = BTreeMap::<String, AccountMonths>::new();
    let selected_year = &selection.month_limit[..4];
    let limit_month = selection.month_limit[5..7].parse::<usize>()?;
    for row in budget_rows {
        if row.basis != "cost-center"
            || row.period.get(..4) != Some(selected_year)
            || !center_filter.includes(&row.cost_center)
        {
            continue;
        }
        let month = row.period[5..7].parse::<usize>()?;
        if month == 0 || month > limit_month {
            continue;
        }
        if !centers.contains_key(&row.cost_center) {
            return Err(format!("unknown budget cost center {}", row.cost_center).into());
        }
        let account = accounts
            .get(&row.account)
            .ok_or_else(|| format!("unknown budget account {}", row.account))?;
        if !account.requires_cost_center || !matches!(account.income_expense.as_str(), "I" | "G") {
            continue;
        }
        let amount = match rate {
            Some(rate) => conversion::convert_amount(row.amount, rate, &budget_currency)
                .map_err(|error| error.to_owned())?,
            None => row.amount,
        };
        let entry = grouped.entry(row.account).or_default();
        entry.budget[month - 1] = entry.budget[month - 1]
            .checked_add(amount)
            .ok_or("monthly budget overflow")?;
    }

    accumulate_execution(
        journal_path,
        states_path,
        &accounts,
        selection,
        &center_filter,
        limit_month,
        &mut grouped,
    )?;

    write_report(
        grouped,
        &accounts,
        &budget_currency,
        selection,
        &center_filter,
        limit_month,
        out,
    )
}

fn validate_selection(selection: Selection<'_>) -> Result<(), Box<dyn Error>> {
    ctpres30::validate_period(selection.month_limit)?;
    if !matches!(selection.currency, "MN" | "US") {
        return Err("currency must be MN or US".into());
    }
    if selection.selected_centers_path.is_some() {
        if selection.cost_center_start != "-" || selection.cost_center_end != "-" {
            return Err("selected centers require - for both range endpoints".into());
        }
    } else if selection.cost_center_start.is_empty()
        || selection.cost_center_end.is_empty()
        || selection.cost_center_start == "-"
        || selection.cost_center_end == "-"
        || selection.cost_center_start > selection.cost_center_end
    {
        return Err("CTPRES40 requires an ordered cost-center range".into());
    }
    if selection.rate_date != "-"
        && (!valid_date(selection.rate_date)
            || selection.rate_date.get(..7) != Some(selection.month_limit))
    {
        return Err("rate date must be - or a valid date in the limit month".into());
    }
    if !matches!(selection.rubric_table, None | Some("12") | Some("72")) {
        return Err("rubric table must be 12 or 72".into());
    }
    Ok(())
}

fn load_accounts(
    data: &[u8],
    include_unclassified: bool,
    rubric_table: Option<&str>,
    rubric_names: Option<&HashMap<String, String>>,
) -> Result<BTreeMap<String, Account>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let code = column(&headers, "code")?;
    let name = column(&headers, "name")?;
    let cost_center = column(&headers, "requires_cost_center")?;
    let income_expense = headers
        .iter()
        .position(|header| header == "legacy_PINGEGR")
        .or_else(|| headers.iter().position(|header| header == "PINGEGR"));
    if income_expense.is_none() && !include_unclassified {
        return Err("accounts CSV needs the imported legacy_PINGEGR field".into());
    }
    let rubric_column = match rubric_table {
        Some("12") => Some(
            headers
                .iter()
                .position(|header| header == "cost_format")
                .or_else(|| headers.iter().position(|header| header == "legacy_PFORRE1"))
                .or_else(|| headers.iter().position(|header| header == "PFORRE1"))
                .ok_or("Table 12 grouping needs the imported legacy_PFORRE1 field")?,
        ),
        Some("72") => Some(
            headers
                .iter()
                .position(|header| header == "alternate_costs_format")
                .or_else(|| headers.iter().position(|header| header == "legacy_PFOR02"))
                .or_else(|| headers.iter().position(|header| header == "PFOR02"))
                .ok_or("Table 72 grouping needs the imported legacy_PFOR02 field")?,
        ),
        _ => None,
    };
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let mut accounts = BTreeMap::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        if row.len() != headers.len() {
            return Err(
                format!("account row {} has the wrong number of columns", index + 2).into(),
            );
        }
        if let Some(column) = deleted_column
            && deleted(&row[column])?
        {
            continue;
        }
        let account_code = row[code].trim().to_owned();
        let account_name = row[name].trim().to_owned();
        if account_code.is_empty()
            || account_code.len() > 8
            || !account_code.bytes().all(|byte| byte.is_ascii_digit())
            || account_name.is_empty()
        {
            return Err(format!("account row {} has an invalid code or no name", index + 2).into());
        }
        let income_expense = if include_unclassified {
            if account_code.starts_with('7') {
                "I"
            } else {
                "G"
            }
        } else {
            row[income_expense.expect("configured accounts require PINGEGR")].trim()
        };
        let rubric_code = rubric_column
            .map(|column| row[column].trim().to_owned())
            .unwrap_or_default();
        let rubric_name = rubric_names
            .and_then(|names| names.get(&rubric_code))
            .cloned()
            .unwrap_or_default();
        let account = Account {
            name: account_name,
            income_expense: income_expense.to_owned(),
            requires_cost_center: plan_de_cuentas::cost_center_enabled(
                &row[cost_center],
                &account_code,
            )?,
            rubric_code,
            rubric_name,
        };
        if accounts.insert(account_code.clone(), account).is_some() {
            return Err(format!("duplicate account {account_code}").into());
        }
    }
    Ok(accounts)
}

fn load_selected_centers(
    path: &Path,
    centers: &BTreeMap<String, String>,
) -> Result<Vec<String>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let code = column(&headers, "code")?;
    let mut selected = Vec::new();
    let mut seen = HashSet::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        if row.len() != headers.len() {
            return Err(format!(
                "selected-center row {} has the wrong number of columns",
                index + 2
            )
            .into());
        }
        let center = row[code].trim();
        if center.is_empty() || !centers.contains_key(center) {
            return Err(format!("unknown selected cost center {center}").into());
        }
        if !seen.insert(center.to_owned()) {
            return Err(format!("duplicate selected cost center {center}").into());
        }
        selected.push(center.to_owned());
    }
    if selected.is_empty() {
        return Err("selected-center CSV contains no centers".into());
    }
    Ok(selected)
}

fn load_rubric_names(
    path: &Path,
    selected_table: &str,
) -> Result<HashMap<String, String>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    if reader.headers()?.iter().ne(["table", "code", "name"]) {
        return Err("general-table catalog columns must be table,code,name".into());
    }
    let mut names = HashMap::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        if row.len() != 3 {
            return Err(format!(
                "general-table row {} has the wrong number of columns",
                index + 2
            )
            .into());
        }
        if row[0].trim() != selected_table {
            continue;
        }
        let code = row[1].trim();
        if code.is_empty() {
            continue;
        }
        if names
            .insert(code.to_owned(), row[2].trim().to_uppercase())
            .is_some()
        {
            return Err(format!("duplicate Table {selected_table} rubric {code}").into());
        }
    }
    Ok(names)
}

fn load_states(path: &Path) -> Result<HashMap<VoucherKey, VoucherState>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let date = column(&headers, "date")?;
    let subjournal = column(&headers, "subjournal")?;
    let voucher = column(&headers, "voucher")?;
    let status = column(&headers, "status")?;
    let hash = column(&headers, "finalized_hash")?;
    let mut states = HashMap::new();
    let mut voucher_dates = comprobantes::VoucherDateIndex::default();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        if row.len() != headers.len() {
            return Err(format!(
                "voucher state row {} has the wrong number of columns",
                index + 2
            )
            .into());
        }
        if !valid_date(&row[date]) || row[subjournal].is_empty() || row[voucher].is_empty() {
            return Err(format!("invalid voucher state row {}", index + 2).into());
        }
        let status = EstadoComprobanteTipo::parse(&row[status], &row[hash])?;
        let key = (
            row[date].to_owned(),
            row[subjournal].to_owned(),
            row[voucher].to_owned(),
        );
        voucher_dates.record(&key.0, &key.1, &key.2)?;
        let state = VoucherState {
            status,
            hash: row[hash].to_owned(),
        };
        if states.insert(key, state).is_some() {
            return Err("duplicate voucher status".into());
        }
    }
    Ok(states)
}

fn accumulate_execution(
    journal_path: &Path,
    states_path: &Path,
    accounts: &BTreeMap<String, Account>,
    selection: Selection<'_>,
    center_filter: &CenterFilter,
    limit_month: usize,
    grouped: &mut BTreeMap<String, AccountMonths>,
) -> Result<(), Box<dyn Error>> {
    let states = load_states(states_path)?;
    let mut reader = csv::Reader::from_path(journal_path)?;
    let headers = reader.headers()?.clone();
    let date = column(&headers, "date")?;
    let subjournal = column(&headers, "subjournal")?;
    let voucher = column(&headers, "voucher")?;
    let account = column(&headers, "account")?;
    let amounts = JournalAmounts::from_headers(&headers)?;
    let side = column(&headers, "side")?;
    let center = column(&headers, "cost_center")?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let mut rows_by_voucher = HashMap::<VoucherKey, Vec<csv::StringRecord>>::new();
    let mut voucher_dates = comprobantes::VoucherDateIndex::default();

    for (index, row) in reader.records().enumerate() {
        let row = row?;
        if row.len() != headers.len() {
            return Err(
                format!("journal row {} has the wrong number of columns", index + 2).into(),
            );
        }
        if !valid_date(&row[date]) || row[subjournal].is_empty() || row[voucher].is_empty() {
            return Err(format!("invalid journal row {}", index + 2).into());
        }
        let key = (
            row[date].to_owned(),
            row[subjournal].to_owned(),
            row[voucher].to_owned(),
        );
        voucher_dates.record(&key.0, &key.1, &key.2)?;
        let is_deleted = journal_row_is_deleted(&row, deleted_column, index + 2)?;
        if !states.contains_key(&key) {
            if !is_deleted && in_period(&row[date], selection.month_limit) {
                return Err(format!("missing status for voucher {}/{}", key.1, key.2).into());
            }
            continue;
        }
        rows_by_voucher.entry(key).or_default().push(row);
    }

    for (key, state) in states.iter().filter(|(key, state)| {
        state.status == EstadoComprobanteTipo::Finalizado
            && in_period(&key.0, selection.month_limit)
    }) {
        let rows = rows_by_voucher
            .get(key)
            .ok_or_else(|| format!("finalized voucher {}/{} has no details", key.1, key.2))?;
        validar_comprobante_finalizado(&headers, rows, &state.hash)?;
    }

    let mut reader = csv::Reader::from_path(journal_path)?;
    reader.headers()?;
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let key = (
            row[date].to_owned(),
            row[subjournal].to_owned(),
            row[voucher].to_owned(),
        );
        let Some(state) = states.get(&key) else {
            continue;
        };
        if state.status != EstadoComprobanteTipo::Finalizado
            || !in_period(&row[date], selection.month_limit)
            || row[date]
                .get(5..7)
                .and_then(|month| month.parse::<usize>().ok())
                .is_none_or(|month| month > limit_month)
            || !amounts.has_amount_for_currency_trimmed(&row, selection.currency)
            || journal_row_is_deleted(&row, deleted_column, index + 2)?
        {
            continue;
        }
        let account_code = row[account].trim();
        let Some(account_info) = accounts.get(account_code) else {
            return Err(format!(
                "journal row {} uses unknown account {account_code}",
                index + 2
            )
            .into());
        };
        if !account_info.requires_cost_center
            || !matches!(account_info.income_expense.as_str(), "I" | "G")
        {
            continue;
        }
        let cost_center = row[center].trim();
        if !center_filter.includes(cost_center) {
            continue;
        }
        let Some(amount) =
            amounts.amount_for_currency_if_present_trimmed(&row, selection.currency, index + 2)?
        else {
            continue;
        };
        let execution = match (account_info.income_expense.as_str(), row[side].trim()) {
            ("I", "D" | "+") | ("G", "H" | "-") => {
                amount.checked_neg().ok_or("execution overflow")?
            }
            ("I", "H" | "-") | ("G", "D" | "+") => amount,
            _ => {
                return Err(
                    format!("journal row {} has an invalid debit/credit side", index + 2).into(),
                );
            }
        };
        let month = row[date][5..7].parse::<usize>()?;
        let entry = grouped.entry(account_code.to_owned()).or_default();
        entry.execution[month - 1] = entry.execution[month - 1]
            .checked_add(execution)
            .ok_or("monthly execution overflow")?;
    }
    Ok(())
}

fn in_period(date: &str, month_limit: &str) -> bool {
    date.get(..4) == month_limit.get(..4)
        && date
            .get(5..7)
            .is_some_and(|month| month <= &month_limit[5..7])
}

fn write_report(
    grouped: BTreeMap<String, AccountMonths>,
    accounts: &BTreeMap<String, Account>,
    budget_currency: &str,
    selection: Selection<'_>,
    center_filter: &CenterFilter,
    limit_month: usize,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(HEADERS)?;
    let mut criteria = vec![String::new(); HEADERS.len()];
    criteria[0] = "criteria".to_owned();
    criteria[1] = "partial".to_owned();
    criteria[2] = selection.currency.to_owned();
    criteria[3] = budget_currency.to_owned();
    criteria[4] = selection.month_limit.to_owned();
    criteria[5] = selection.rate_date.to_owned();
    criteria[6] = selection.cost_center_start.to_owned();
    criteria[7] = selection.cost_center_end.to_owned();
    criteria[18] = center_filter.selection_name().to_owned();
    criteria[19] = center_filter.selected_codes();
    criteria[20] = if selection.include_unclassified {
        "all-cost-center-accounts".to_owned()
    } else {
        "ping-egr".to_owned()
    };
    criteria[21] = selection.rubric_table.unwrap_or("").to_owned();
    writer.write_record(criteria)?;

    let mut report_accounts = Vec::new();
    let mut income_total = AccountMonths::default();
    let mut expense_total = AccountMonths::default();
    let mut rows = grouped.into_iter().collect::<Vec<_>>();
    rows.sort_by(|left, right| {
        let left_kind = accounts
            .get(&left.0)
            .map(|account| account.income_expense.as_str())
            .unwrap_or("");
        let right_kind = accounts
            .get(&right.0)
            .map(|account| account.income_expense.as_str())
            .unwrap_or("");
        (left_kind, numeric_account(&left.0), &left.0).cmp(&(
            right_kind,
            numeric_account(&right.0),
            &right.0,
        ))
    });
    for (code, values) in rows {
        let account = accounts
            .get(&code)
            .ok_or("report account missing from chart")?;
        match account.income_expense.as_str() {
            "I" => {
                add_months(&mut income_total, &values)?;
            }
            "G" => {
                add_months(&mut expense_total, &values)?;
            }
            _ => {}
        }
        report_accounts.push((code, values, account.clone()));
    }

    let margin = subtract_months(&income_total, &expense_total)?;
    report_accounts.sort_by(|left, right| {
        (
            &left.2.income_expense,
            &left.2.rubric_code,
            numeric_account(&left.0),
            &left.0,
        )
            .cmp(&(
                &right.2.income_expense,
                &right.2.rubric_code,
                numeric_account(&right.0),
                &right.0,
            ))
    });
    for month in 0..limit_month {
        let period = format!("{}-{:02}", &selection.month_limit[..4], month + 1);
        write_section(
            &mut writer,
            "section",
            "INGRESOS",
            &period,
            selection,
            budget_currency,
        )?;
        let income = report_accounts
            .iter()
            .filter(|(_, _, account)| account.income_expense == "I")
            .cloned()
            .collect::<Vec<_>>();
        write_category_month(
            &mut writer,
            &income,
            month,
            &period,
            selection,
            budget_currency,
            selection.rubric_table.is_some(),
        )?;
        write_month_row(
            &mut writer,
            "income_total_month",
            "",
            "TOTAL INGRESOS",
            &period,
            income_total.execution[month],
            income_total.budget[month],
            selection,
            budget_currency,
        )?;
        write_section(
            &mut writer,
            "section",
            "GASTOS",
            &period,
            selection,
            budget_currency,
        )?;
        let expenses = report_accounts
            .iter()
            .filter(|(_, _, account)| account.income_expense == "G")
            .cloned()
            .collect::<Vec<_>>();
        write_category_month(
            &mut writer,
            &expenses,
            month,
            &period,
            selection,
            budget_currency,
            selection.rubric_table.is_some(),
        )?;
        write_month_row(
            &mut writer,
            "expense_total_month",
            "",
            "TOTAL GASTOS",
            &period,
            expense_total.execution[month],
            expense_total.budget[month],
            selection,
            budget_currency,
        )?;
        write_month_row(
            &mut writer,
            "contribution_margin_month",
            "",
            "MARGEN DE CONTRIBUCION",
            &period,
            margin.execution[month],
            margin.budget[month],
            selection,
            budget_currency,
        )?;
    }

    let income = report_accounts
        .iter()
        .filter(|(_, _, account)| account.income_expense == "I")
        .cloned()
        .collect::<Vec<_>>();
    write_category_ytd(
        &mut writer,
        &income,
        limit_month,
        selection,
        budget_currency,
        selection.rubric_table.is_some(),
    )?;
    let expenses = report_accounts
        .iter()
        .filter(|(_, _, account)| account.income_expense == "G")
        .cloned()
        .collect::<Vec<_>>();
    write_category_ytd(
        &mut writer,
        &expenses,
        limit_month,
        selection,
        budget_currency,
        selection.rubric_table.is_some(),
    )?;
    let (income_execution, income_budget) = sums_to(&income_total, limit_month)?;
    write_ytd_row(
        &mut writer,
        "income_total_ytd",
        "",
        "TOTAL INGRESOS",
        income_execution,
        income_budget,
        selection,
        budget_currency,
    )?;
    let (expense_execution, expense_budget) = sums_to(&expense_total, limit_month)?;
    write_ytd_row(
        &mut writer,
        "expense_total_ytd",
        "",
        "TOTAL GASTOS",
        expense_execution,
        expense_budget,
        selection,
        budget_currency,
    )?;
    let (margin_execution, margin_budget) = sums_to(&margin, limit_month)?;
    write_ytd_row(
        &mut writer,
        "contribution_margin_ytd",
        "",
        "MARGEN DE CONTRIBUCION",
        margin_execution,
        margin_budget,
        selection,
        budget_currency,
    )?;
    writer.flush()?;
    Ok(())
}

fn write_category_month<W: Write>(
    writer: &mut csv::Writer<W>,
    accounts: &[(String, AccountMonths, Account)],
    month: usize,
    period: &str,
    selection: Selection<'_>,
    budget_currency: &str,
    with_rubrics: bool,
) -> Result<(), Box<dyn Error>> {
    if !with_rubrics {
        for (code, values, account) in accounts {
            write_month_row(
                writer,
                "detail_month",
                code,
                &account.name,
                period,
                values.execution[month],
                values.budget[month],
                selection,
                budget_currency,
            )?;
        }
        return Ok(());
    }

    let mut start = 0;
    while start < accounts.len() {
        let rubric_code = accounts[start].2.rubric_code.clone();
        let rubric_name = accounts[start].2.rubric_name.clone();
        let mut end = start + 1;
        while end < accounts.len() && accounts[end].2.rubric_code == rubric_code {
            end += 1;
        }
        let mut total = AccountMonths::default();
        for (code, values, account) in &accounts[start..end] {
            add_months(&mut total, values)?;
            write_rubric_month_row(
                writer,
                "detail_month",
                code,
                &account.name,
                &rubric_code,
                &rubric_name,
                period,
                values.execution[month],
                values.budget[month],
                selection,
                budget_currency,
            )?;
        }
        write_rubric_month_row(
            writer,
            "rubric_total_month",
            "",
            &rubric_total_label(&rubric_code, &rubric_name),
            &rubric_code,
            &rubric_name,
            period,
            total.execution[month],
            total.budget[month],
            selection,
            budget_currency,
        )?;
        start = end;
    }
    Ok(())
}

fn write_category_ytd<W: Write>(
    writer: &mut csv::Writer<W>,
    accounts: &[(String, AccountMonths, Account)],
    limit_month: usize,
    selection: Selection<'_>,
    budget_currency: &str,
    with_rubrics: bool,
) -> Result<(), Box<dyn Error>> {
    if !with_rubrics {
        for (code, values, account) in accounts {
            let (execution, budget) = sums_to(values, limit_month)?;
            write_ytd_row(
                writer,
                "detail_ytd",
                code,
                &account.name,
                execution,
                budget,
                selection,
                budget_currency,
            )?;
        }
        return Ok(());
    }

    let mut start = 0;
    while start < accounts.len() {
        let rubric_code = accounts[start].2.rubric_code.clone();
        let rubric_name = accounts[start].2.rubric_name.clone();
        let mut end = start + 1;
        while end < accounts.len() && accounts[end].2.rubric_code == rubric_code {
            end += 1;
        }
        let mut total = AccountMonths::default();
        for (code, values, account) in &accounts[start..end] {
            add_months(&mut total, values)?;
            let (execution, budget) = sums_to(values, limit_month)?;
            write_rubric_ytd_row(
                writer,
                "detail_ytd",
                code,
                &account.name,
                &rubric_code,
                &rubric_name,
                execution,
                budget,
                selection,
                budget_currency,
            )?;
        }
        let (execution, budget) = sums_to(&total, limit_month)?;
        write_rubric_ytd_row(
            writer,
            "rubric_total_ytd",
            "",
            &rubric_total_label(&rubric_code, &rubric_name),
            &rubric_code,
            &rubric_name,
            execution,
            budget,
            selection,
            budget_currency,
        )?;
        start = end;
    }
    Ok(())
}

fn write_rubric_month_row<W: Write>(
    writer: &mut csv::Writer<W>,
    record_type: &str,
    code: &str,
    name: &str,
    rubric_code: &str,
    rubric_name: &str,
    period: &str,
    execution: i128,
    budget: i128,
    selection: Selection<'_>,
    budget_currency: &str,
) -> Result<(), Box<dyn Error>> {
    let mut row = base_row(record_type, code, name, selection, budget_currency);
    row[8] = period.to_owned();
    row[11] = money(execution);
    row[12] = money(budget);
    row[13] = percent_string(monthly_variance_percent(execution, budget)?)?;
    row[22] = rubric_code.to_owned();
    row[23] = rubric_name.to_owned();
    writer.write_record(row)?;
    Ok(())
}

fn write_rubric_ytd_row<W: Write>(
    writer: &mut csv::Writer<W>,
    record_type: &str,
    code: &str,
    name: &str,
    rubric_code: &str,
    rubric_name: &str,
    execution: i128,
    budget: i128,
    selection: Selection<'_>,
    budget_currency: &str,
) -> Result<(), Box<dyn Error>> {
    let mut row = base_row(record_type, code, name, selection, budget_currency);
    row[11] = money(execution);
    row[12] = money(budget);
    row[14] = money(execution);
    row[15] = money(budget);
    row[16] = money(
        execution
            .checked_sub(budget)
            .ok_or("YTD variance overflow")?,
    );
    row[17] = percent_string(ytd_percent_variance(execution, budget)?)?;
    row[22] = rubric_code.to_owned();
    row[23] = rubric_name.to_owned();
    writer.write_record(row)?;
    Ok(())
}

fn rubric_total_label(code: &str, name: &str) -> String {
    match (code.is_empty(), name.is_empty()) {
        (true, _) => "TOTAL SIN RUBRO".to_owned(),
        (false, true) => format!("TOTAL RUBRO {code}"),
        (false, false) => format!("TOTAL RUBRO {code} · {name}"),
    }
}

fn numeric_account(code: &str) -> u64 {
    code.parse().unwrap_or(u64::MAX)
}

fn add_months(target: &mut AccountMonths, source: &AccountMonths) -> Result<(), Box<dyn Error>> {
    for month in 0..12 {
        target.execution[month] = target.execution[month]
            .checked_add(source.execution[month])
            .ok_or("total execution overflow")?;
        target.budget[month] = target.budget[month]
            .checked_add(source.budget[month])
            .ok_or("total budget overflow")?;
    }
    Ok(())
}

fn subtract_months(
    left: &AccountMonths,
    right: &AccountMonths,
) -> Result<AccountMonths, Box<dyn Error>> {
    let mut result = AccountMonths::default();
    for month in 0..12 {
        result.execution[month] = left.execution[month]
            .checked_sub(right.execution[month])
            .ok_or("contribution margin overflow")?;
        result.budget[month] = left.budget[month]
            .checked_sub(right.budget[month])
            .ok_or("contribution margin overflow")?;
    }
    Ok(result)
}

fn sums_to(values: &AccountMonths, limit_month: usize) -> Result<(i128, i128), Box<dyn Error>> {
    let mut execution = 0_i128;
    let mut budget = 0_i128;
    for month in 0..limit_month {
        execution = execution
            .checked_add(values.execution[month])
            .ok_or("YTD execution overflow")?;
        budget = budget
            .checked_add(values.budget[month])
            .ok_or("YTD budget overflow")?;
    }
    Ok((execution, budget))
}

fn write_section<W: Write>(
    writer: &mut csv::Writer<W>,
    record_type: &str,
    label: &str,
    period: &str,
    selection: Selection<'_>,
    budget_currency: &str,
) -> Result<(), Box<dyn Error>> {
    let mut row = vec![String::new(); HEADERS.len()];
    row[0] = record_type.to_owned();
    row[1] = "partial".to_owned();
    row[2] = selection.currency.to_owned();
    row[3] = budget_currency.to_owned();
    row[4] = selection.month_limit.to_owned();
    row[5] = selection.rate_date.to_owned();
    row[6] = selection.cost_center_start.to_owned();
    row[7] = selection.cost_center_end.to_owned();
    row[8] = period.to_owned();
    row[10] = label.to_owned();
    writer.write_record(row)?;
    Ok(())
}

fn write_month_row<W: Write>(
    writer: &mut csv::Writer<W>,
    record_type: &str,
    code: &str,
    name: &str,
    period: &str,
    execution: i128,
    budget: i128,
    selection: Selection<'_>,
    budget_currency: &str,
) -> Result<(), Box<dyn Error>> {
    let mut row = base_row(record_type, code, name, selection, budget_currency);
    row[8] = period.to_owned();
    row[11] = money(execution);
    row[12] = money(budget);
    row[13] = percent_string(monthly_variance_percent(execution, budget)?)?;
    writer.write_record(row)?;
    Ok(())
}

fn write_ytd_row<W: Write>(
    writer: &mut csv::Writer<W>,
    record_type: &str,
    code: &str,
    name: &str,
    execution: i128,
    budget: i128,
    selection: Selection<'_>,
    budget_currency: &str,
) -> Result<(), Box<dyn Error>> {
    let mut row = base_row(record_type, code, name, selection, budget_currency);
    row[11] = money(execution);
    row[12] = money(budget);
    row[14] = money(execution);
    row[15] = money(budget);
    row[16] = money(
        execution
            .checked_sub(budget)
            .ok_or("YTD variance overflow")?,
    );
    row[17] = percent_string(ytd_percent_variance(execution, budget)?)?;
    writer.write_record(row)?;
    Ok(())
}

fn base_row(
    record_type: &str,
    code: &str,
    name: &str,
    selection: Selection<'_>,
    budget_currency: &str,
) -> Vec<String> {
    let mut row = vec![String::new(); HEADERS.len()];
    row[0] = record_type.to_owned();
    row[1] = "partial".to_owned();
    row[2] = selection.currency.to_owned();
    row[3] = budget_currency.to_owned();
    row[4] = selection.month_limit.to_owned();
    row[5] = selection.rate_date.to_owned();
    row[6] = selection.cost_center_start.to_owned();
    row[7] = selection.cost_center_end.to_owned();
    row[9] = code.to_owned();
    row[10] = name.to_owned();
    row
}

fn monthly_variance_percent(execution: i128, budget: i128) -> Result<i128, Box<dyn Error>> {
    if budget == 0 {
        return Ok(0);
    }
    10_000_i128
        .checked_sub(ratio_100ths(execution, budget)?)
        .ok_or_else(|| "monthly percentage overflow".into())
}

fn ytd_percent_variance(execution: i128, budget: i128) -> Result<i128, Box<dyn Error>> {
    if budget == 0 {
        return Ok(0);
    }
    ratio_100ths(execution, budget)?
        .checked_sub(10_000)
        .ok_or_else(|| "YTD percentage overflow".into())
}

fn ratio_100ths(numerator: i128, denominator: i128) -> Result<i128, Box<dyn Error>> {
    let scaled = numerator.checked_mul(10_000).ok_or("percentage overflow")?;
    let quotient = scaled / denominator;
    let remainder = scaled % denominator;
    let round_up = remainder.unsigned_abs() * 2 >= denominator.unsigned_abs();
    if round_up {
        quotient
            .checked_add(if (scaled < 0) == (denominator < 0) {
                1
            } else {
                -1
            })
            .ok_or_else(|| "percentage overflow".into())
    } else {
        Ok(quotient)
    }
}

fn percent_string(value: i128) -> Result<String, Box<dyn Error>> {
    let magnitude = value.unsigned_abs();
    let whole = magnitude / 100;
    if whole > u128::from(u64::MAX) {
        return Err("percentage overflow".into());
    }
    Ok(format!(
        "{}{}.{:02}",
        if value < 0 { "-" } else { "" },
        whole,
        magnitude % 100
    ))
}
