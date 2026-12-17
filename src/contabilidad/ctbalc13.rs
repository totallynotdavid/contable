use crate::{
    contabilidad::importes::{cents, money},
    contabilidad::{anexos, comprobantes, plan_de_cuentas},
    vouchers::{column, deleted},
};
use std::{collections::HashMap, error::Error, fs, io::Write, path::Path};

const HEADERS: [&str; 25] = [
    "record_type",
    "parity",
    "month",
    "currency",
    "account",
    "account_name",
    "annex_type",
    "annex",
    "annex_name",
    "subjournal",
    "voucher",
    "date",
    "cost_center",
    "cost_center_name",
    "debit",
    "credit",
    "document_type",
    "document_number",
    "document_date",
    "due_date",
    "area",
    "area_name",
    "glosa",
    "reference_annex_type",
    "reference_annex",
];
const RESULTS_HEADERS: [&str; 28] = [
    "record_type",
    "parity",
    "route",
    "scope",
    "month",
    "currency",
    "account",
    "account_name",
    "annex_type",
    "annex",
    "annex_name",
    "cost_center_filter",
    "subjournal",
    "voucher",
    "date",
    "cost_center",
    "cost_center_name",
    "debit",
    "credit",
    "document_type",
    "document_number",
    "document_date",
    "due_date",
    "area",
    "area_name",
    "glosa",
    "reference_annex_type",
    "reference_annex",
];

#[derive(Clone, Copy)]
enum ResultScope {
    YearToCutoff,
    SelectedMonth,
}

impl ResultScope {
    fn parse(value: &str) -> Result<Self, Box<dyn Error>> {
        match value {
            "acumulado" => Ok(Self::YearToCutoff),
            "mensual" => Ok(Self::SelectedMonth),
            _ => Err("scope must be acumulado or mensual".into()),
        }
    }

    fn key(self) -> &'static str {
        match self {
            Self::YearToCutoff => "acumulado",
            Self::SelectedMonth => "mensual",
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
    reference_annex_type: String,
    reference_annex: String,
}

pub fn emitir_ctbalc13_detalle(
    journal: &Path,
    accounts: &Path,
    month: &str,
    currency: &str,
    account: &str,
    annex_type: &str,
    annex: &str,
    annexes: Option<&Path>,
    tables: Option<&Path>,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate_ctbalc13_selection(month, currency)?;
    let account = account.trim();
    let annex_type = annex_type.trim();
    let annex = annex.trim();
    if account.is_empty() {
        return Err("account must not be empty".into());
    }
    if annex_type.is_empty() && !annex.is_empty() {
        return Err("annex type is required when an annex code is supplied".into());
    }

    let account_data = fs::read(accounts)?;
    let settings = plan_de_cuentas::load_account_settings(&account_data)?;
    let account_settings = settings
        .get(account)
        .ok_or_else(|| format!("unknown account {account}"))?;
    if !matches!(
        account_settings.kind,
        crate::contabilidad::plan_de_cuentas::TipoCuenta::A
            | crate::contabilidad::plan_de_cuentas::TipoCuenta::P
    ) || account_settings.balance_level.code() != "2"
    {
        return Err(format!("account {account} must be a level-2 posting account").into());
    }
    if !annex_type.is_empty() && annex_type != account_settings.annex_type {
        return Err(format!(
            "account {account} uses annex type {}, not {annex_type}",
            account_settings.annex_type
        )
        .into());
    }
    let account_names = plan_de_cuentas::load_active_account_names(&account_data)?;
    let account_name = account_names
        .get(account)
        .ok_or_else(|| format!("missing account name for {account}"))?;
    let annex_names = annexes
        .map(|path| anexos::load_report_identities(&fs::read(path)?))
        .transpose()?
        .unwrap_or_default();
    let table_names = tables
        .map(|path| load_ctbalc13_general_table_names(&fs::read(path)?))
        .transpose()?
        .unwrap_or_default();
    let annex_name = if account_settings.balance_level.code() == "2"
        && annex_type.is_empty()
        && annex.is_empty()
    {
        "Genérico"
    } else {
        annex_names
            .get(&(annex_type.to_owned(), annex.to_owned()))
            .map(|identity| identity.name.as_str())
            .unwrap_or_default()
    };

    let (movements, totals) = collect_ctbalc13_movements(
        &fs::read(journal)?,
        month,
        currency,
        account,
        annex_type,
        annex,
        &table_names,
    )?;
    write_ctbalc13_workpaper(
        &mut out,
        month,
        currency,
        account,
        account_name,
        annex_type,
        annex,
        annex_name,
        &movements,
        totals,
    )
}

pub fn emitir_ctbalc13_resultados(
    journal: &Path,
    accounts: &Path,
    month: &str,
    currency: &str,
    route: &str,
    scope: &str,
    account: &str,
    annex_type: &str,
    annex: &str,
    cost_center: Option<&str>,
    annexes: Option<&Path>,
    tables: Option<&Path>,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate_ctbalc13_selection(month, currency)?;
    let scope = ResultScope::parse(scope)?;
    if !matches!(route, "02" | "03") {
        return Err("route must be 02 or 03".into());
    }
    let account = account.trim();
    let annex_type = annex_type.trim();
    let annex = annex.trim();
    if account.is_empty() {
        return Err("account must not be empty".into());
    }
    if annex_type.is_empty() && !annex.is_empty() {
        return Err("annex type is required when an annex code is supplied".into());
    }
    let selected_center = match (route, cost_center) {
        ("02", None) => None,
        ("02", Some(_)) => return Err("route 02 does not accept a cost center".into()),
        ("03", Some(center)) if !center.trim().is_empty() => Some(center.trim()),
        ("03", _) => return Err("route 03 requires a nonempty cost center".into()),
        _ => unreachable!("route was validated above"),
    };

    let account_data = fs::read(accounts)?;
    let settings = plan_de_cuentas::load_account_settings(&account_data)?;
    let account_settings = settings
        .get(account)
        .ok_or_else(|| format!("unknown account {account}"))?;
    if !matches!(
        account_settings.kind,
        crate::contabilidad::plan_de_cuentas::TipoCuenta::A
            | crate::contabilidad::plan_de_cuentas::TipoCuenta::P
    ) || account_settings.balance_level.code() != "2"
    {
        return Err(format!("account {account} must be a level-2 posting account").into());
    }
    if !annex_type.is_empty() && annex_type != account_settings.annex_type {
        return Err(format!(
            "account {account} uses annex type {}, not {annex_type}",
            account_settings.annex_type
        )
        .into());
    }
    let account_names = plan_de_cuentas::load_active_account_names(&account_data)?;
    let account_name = account_names
        .get(account)
        .ok_or_else(|| format!("missing account name for {account}"))?;
    let annex_names = annexes
        .map(|path| anexos::load_report_identities(&fs::read(path)?))
        .transpose()?
        .unwrap_or_default();
    let table_names = tables
        .map(|path| load_ctbalc13_general_table_names(&fs::read(path)?))
        .transpose()?
        .unwrap_or_default();
    let annex_name = if account_settings.balance_level.code() == "2" && annex_type.is_empty() {
        "Genérico"
    } else {
        annex_names
            .get(&(annex_type.to_owned(), annex.to_owned()))
            .map(|identity| identity.name.as_str())
            .unwrap_or_default()
    };

    let (movements, totals) = collect_ctbalc13_movements_for_period(
        &fs::read(journal)?,
        month,
        currency,
        account,
        annex_type,
        annex,
        selected_center,
        scope,
        &table_names,
    )?;
    write_ctbalc13_results_workpaper(
        &mut out,
        route,
        scope,
        month,
        currency,
        account,
        account_name,
        annex_type,
        annex,
        annex_name,
        selected_center.unwrap_or_default(),
        &movements,
        totals,
    )
}

fn collect_ctbalc13_movements(
    data: &[u8],
    month: &str,
    currency: &str,
    selected_account: &str,
    selected_annex_type: &str,
    selected_annex: &str,
    table_names: &HashMap<(String, String), String>,
) -> Result<(Vec<Movement>, (i128, i128)), Box<dyn Error>> {
    collect_ctbalc13_movements_for_period(
        data,
        month,
        currency,
        selected_account,
        selected_annex_type,
        selected_annex,
        None,
        ResultScope::SelectedMonth,
        table_names,
    )
}

fn collect_ctbalc13_movements_for_period(
    data: &[u8],
    month: &str,
    currency: &str,
    selected_account: &str,
    selected_annex_type: &str,
    selected_annex: &str,
    selected_center: Option<&str>,
    scope: ResultScope,
    table_names: &HashMap<(String, String), String>,
) -> Result<(Vec<Movement>, (i128, i128)), Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let date = optional_ctbalc13_column(&headers, "date")?;
    let dfeccom2 = optional_ctbalc13_column(&headers, "dfeccom2")?;
    let period_date = dfeccom2.or(date).ok_or("journal needs dfeccom2 or date")?;
    let subjournal = column(&headers, "subjournal")?;
    let voucher = column(&headers, "voucher")?;
    let account = column(&headers, "account")?;
    let side = column(&headers, "side")?;
    let annex_type = column(&headers, "annex_type")?;
    let annex = column(&headers, "annex")?;
    let source_currency = optional_ctbalc13_column(&headers, "currency")?;
    let amount = optional_ctbalc13_column(&headers, "amount")?;
    let mn_amount = optional_ctbalc13_column(&headers, "mn_amount")?;
    let us_amount = optional_ctbalc13_column(&headers, "us_amount")?;
    if mn_amount.is_some() != us_amount.is_some() {
        return Err("journal must include both mn_amount and us_amount columns".into());
    }
    if mn_amount.is_none() && (source_currency.is_none() || amount.is_none()) {
        return Err("journal needs currency and amount or both mn_amount and us_amount".into());
    }
    let cost_center = optional_ctbalc13_column(&headers, "cost_center")?;
    let document_type = optional_ctbalc13_column(&headers, "document_type")?;
    let document_number = optional_ctbalc13_column(&headers, "document_number")?;
    let document_date = optional_ctbalc13_column(&headers, "document_date")?;
    let due_date = optional_ctbalc13_column(&headers, "due_date")?;
    let area = optional_ctbalc13_column(&headers, "area")?;
    let glosa = optional_ctbalc13_column(&headers, "glosa")?;
    let reference_annex_type = optional_ctbalc13_column(&headers, "reference_annex_type")?;
    let reference_annex = optional_ctbalc13_column(&headers, "reference_annex")?;
    let deleted_column = optional_ctbalc13_column(&headers, "_deleted")?;
    if selected_center.is_some() && cost_center.is_none() {
        return Err("journal needs a cost_center column for CTBALC13 route 03".into());
    }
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
        if !comprobantes::valid_date(line_date) {
            return Err(format!("journal row {row_number} has an invalid date").into());
        }
        let selected_period = match scope {
            ResultScope::SelectedMonth => line_date.get(..7) == Some(month),
            ResultScope::YearToCutoff => {
                line_date.get(..4) == month.get(..4)
                    && line_date
                        .get(5..7)
                        .zip(month.get(5..7))
                        .is_some_and(|(line_month, cutoff_month)| line_month <= cutoff_month)
            }
        };
        if row[account].trim() != selected_account
            || row[annex_type].trim() != selected_annex_type
            || row[annex].trim() != selected_annex
            || !selected_period
            || selected_center
                .is_some_and(|center| ctbalc13_value_at(&row, cost_center).trim() != center)
        {
            continue;
        }
        let value = ctbalc13_amount_for_currency(
            &row,
            currency,
            source_currency,
            amount,
            mn_amount,
            us_amount,
        )
        .map_err(|error| format!("journal row {row_number}: {error}"))?;
        if value == 0 {
            continue;
        }
        let (debit, credit) = match row[side].trim() {
            "D" => {
                debit_total = debit_total
                    .checked_add(value)
                    .ok_or("CTBALC13 debit total overflow")?;
                (value, 0)
            }
            "H" => {
                credit_total = credit_total
                    .checked_add(value)
                    .ok_or("CTBALC13 credit total overflow")?;
                (0, value)
            }
            _ => (0, 0),
        };
        let center_code = ctbalc13_value_at(&row, cost_center).trim();
        let area_code = ctbalc13_value_at(&row, area).trim();
        movements.push(Movement {
            subjournal: row[subjournal].trim().to_owned(),
            voucher: row[voucher].trim().to_owned(),
            date: line_date.to_owned(),
            cost_center: center_code.to_owned(),
            cost_center_name: table_names
                .get(&("05".to_owned(), center_code.to_owned()))
                .cloned()
                .unwrap_or_else(|| "\\N".to_owned()),
            debit,
            credit,
            document_type: ctbalc13_value_at(&row, document_type).trim().to_owned(),
            document_number: ctbalc13_value_at(&row, document_number).trim().to_owned(),
            document_date: ctbalc13_value_at(&row, document_date).trim().to_owned(),
            due_date: ctbalc13_value_at(&row, due_date).trim().to_owned(),
            area: area_code.to_owned(),
            area_name: table_names
                .get(&("26".to_owned(), area_code.to_owned()))
                .cloned()
                .unwrap_or_else(|| "\\N".to_owned()),
            glosa: ctbalc13_value_at(&row, glosa).trim().to_owned(),
            reference_annex_type: ctbalc13_value_at(&row, reference_annex_type)
                .trim()
                .to_owned(),
            reference_annex: ctbalc13_value_at(&row, reference_annex).trim().to_owned(),
        });
    }
    movements.sort_by(|left, right| {
        (&left.subjournal, &left.voucher).cmp(&(&right.subjournal, &right.voucher))
    });
    Ok((movements, (debit_total, credit_total)))
}

fn write_ctbalc13_workpaper(
    out: &mut impl Write,
    month: &str,
    currency: &str,
    account: &str,
    account_name: &str,
    annex_type: &str,
    annex: &str,
    annex_name: &str,
    movements: &[Movement],
    totals: (i128, i128),
) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(HEADERS)?;
    let mut criteria = vec![String::new(); HEADERS.len()];
    criteria[0] = "criteria".to_owned();
    criteria[1] = "partial".to_owned();
    criteria[2] = month.to_owned();
    criteria[3] = currency.to_owned();
    criteria[4] = account.to_owned();
    criteria[5] = account_name.to_owned();
    criteria[6] = annex_type.to_owned();
    criteria[7] = annex.to_owned();
    criteria[8] = annex_name.to_owned();
    writer.write_record(criteria)?;
    for movement in movements {
        writer.write_record([
            "movement".to_owned(),
            "partial".to_owned(),
            month.to_owned(),
            currency.to_owned(),
            account.to_owned(),
            account_name.to_owned(),
            annex_type.to_owned(),
            annex.to_owned(),
            annex_name.to_owned(),
            movement.subjournal.clone(),
            movement.voucher.clone(),
            movement.date.clone(),
            movement.cost_center.clone(),
            movement.cost_center_name.clone(),
            money(movement.debit),
            money(movement.credit),
            movement.document_type.clone(),
            movement.document_number.clone(),
            movement.document_date.clone(),
            movement.due_date.clone(),
            movement.area.clone(),
            movement.area_name.clone(),
            movement.glosa.clone(),
            movement.reference_annex_type.clone(),
            movement.reference_annex.clone(),
        ])?;
    }
    writer.write_record([
        "total",
        "partial",
        month,
        currency,
        account,
        account_name,
        annex_type,
        annex,
        annex_name,
        "",
        "",
        "",
        "TOTAL",
        "",
        &money(totals.0),
        &money(totals.1),
        "",
        "",
        "",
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

#[allow(clippy::too_many_arguments)]
fn write_ctbalc13_results_workpaper(
    out: &mut impl Write,
    route: &str,
    scope: ResultScope,
    month: &str,
    currency: &str,
    account: &str,
    account_name: &str,
    annex_type: &str,
    annex: &str,
    annex_name: &str,
    cost_center_filter: &str,
    movements: &[Movement],
    totals: (i128, i128),
) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(RESULTS_HEADERS)?;
    let mut criteria = vec![String::new(); RESULTS_HEADERS.len()];
    criteria[0] = "criteria".to_owned();
    criteria[1] = "partial".to_owned();
    criteria[2] = route.to_owned();
    criteria[3] = scope.key().to_owned();
    criteria[4] = month.to_owned();
    criteria[5] = currency.to_owned();
    criteria[6] = account.to_owned();
    criteria[7] = account_name.to_owned();
    criteria[8] = annex_type.to_owned();
    criteria[9] = annex.to_owned();
    criteria[10] = annex_name.to_owned();
    criteria[11] = cost_center_filter.to_owned();
    writer.write_record(criteria)?;

    for movement in movements {
        writer.write_record([
            "movement".to_owned(),
            "partial".to_owned(),
            route.to_owned(),
            scope.key().to_owned(),
            month.to_owned(),
            currency.to_owned(),
            account.to_owned(),
            account_name.to_owned(),
            annex_type.to_owned(),
            annex.to_owned(),
            annex_name.to_owned(),
            cost_center_filter.to_owned(),
            movement.subjournal.clone(),
            movement.voucher.clone(),
            movement.date.clone(),
            movement.cost_center.clone(),
            movement.cost_center_name.clone(),
            money(movement.debit),
            money(movement.credit),
            movement.document_type.clone(),
            movement.document_number.clone(),
            movement.document_date.clone(),
            movement.due_date.clone(),
            movement.area.clone(),
            movement.area_name.clone(),
            movement.glosa.clone(),
            movement.reference_annex_type.clone(),
            movement.reference_annex.clone(),
        ])?;
    }

    writer.write_record([
        "total".to_owned(),
        "partial".to_owned(),
        route.to_owned(),
        scope.key().to_owned(),
        month.to_owned(),
        currency.to_owned(),
        account.to_owned(),
        account_name.to_owned(),
        annex_type.to_owned(),
        annex.to_owned(),
        annex_name.to_owned(),
        cost_center_filter.to_owned(),
        String::new(),
        String::new(),
        String::new(),
        "TOTAL".to_owned(),
        String::new(),
        money(totals.0),
        money(totals.1),
        String::new(),
        String::new(),
        String::new(),
        String::new(),
        String::new(),
        String::new(),
        String::new(),
        String::new(),
        String::new(),
    ])?;
    writer.flush()?;
    Ok(())
}

fn load_ctbalc13_general_table_names(
    data: &[u8],
) -> Result<HashMap<(String, String), String>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    if reader.headers()?.iter().ne(["table", "code", "name"]) {
        return Err("general-table catalog columns must be table,code,name".into());
    }
    let mut names = HashMap::new();
    for (index, record) in reader.records().enumerate() {
        let row = record?;
        let row_number = index + 2;
        if row.len() != 3 {
            return Err(format!("general-table row {row_number} is invalid").into());
        }
        let table = row[0].trim();
        if !matches!(table, "05" | "26") {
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

fn ctbalc13_amount_for_currency(
    row: &csv::StringRecord,
    currency: &str,
    source_currency: Option<usize>,
    amount: Option<usize>,
    mn_amount: Option<usize>,
    us_amount: Option<usize>,
) -> Result<i128, Box<dyn Error>> {
    if let (Some(mn), Some(us)) = (mn_amount, us_amount)
        && (!row[mn].is_empty() || !row[us].is_empty())
    {
        let value = match currency {
            "MN" => &row[mn],
            "US" => &row[us],
            _ => unreachable!(),
        };
        return parse_ctbalc13_amount(value);
    }
    let (Some(source_currency), Some(amount)) = (source_currency, amount) else {
        return Ok(0);
    };
    match row[source_currency].trim() {
        "MN" | "US" if row[source_currency].trim() == currency => {
            cents(&row[amount]).map_err(|error| error.into())
        }
        "MN" | "US" => Ok(0),
        value => Err(format!("unsupported source currency {value}").into()),
    }
}

fn parse_ctbalc13_amount(value: &str) -> Result<i128, Box<dyn Error>> {
    if value.trim().is_empty() {
        Ok(0)
    } else {
        cents(value).map_err(|error| error.into())
    }
}

fn validate_ctbalc13_selection(month: &str, currency: &str) -> Result<(), Box<dyn Error>> {
    if month.len() != 7
        || month.as_bytes().get(4) != Some(&b'-')
        || !comprobantes::valid_date(&format!("{month}-01"))
    {
        return Err("month must be a valid YYYY-MM value".into());
    }
    if !matches!(currency, "MN" | "US") {
        return Err("currency must be MN or US".into());
    }
    Ok(())
}

fn optional_ctbalc13_column(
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

fn ctbalc13_value_at(row: &csv::StringRecord, index: Option<usize>) -> &str {
    index.map(|index| &row[index]).unwrap_or("")
}
