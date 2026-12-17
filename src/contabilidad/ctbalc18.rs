use crate::{
    contabilidad::importes::{cents, money},
    contabilidad::{anexos, comprobantes, plan_de_cuentas},
    vouchers::{column, deleted},
};
use std::{collections::BTreeMap, error::Error, fs, io::Write, path::Path};

const HEADERS: [&str; 18] = [
    "record_type",
    "parity",
    "month",
    "currency",
    "account",
    "account_name",
    "annex_type",
    "annex",
    "annex_name",
    "document_type",
    "document_number",
    "document",
    "document_date",
    "due_date",
    "opening_balance",
    "debit",
    "credit",
    "closing_balance",
];
const RESULTS_HEADERS: [&str; 22] = [
    "record_type",
    "parity",
    "route",
    "scope",
    "year",
    "selected_month",
    "currency",
    "account",
    "account_name",
    "annex_type",
    "annex",
    "annex_name",
    "cost_center",
    "document_type",
    "document_number",
    "document",
    "document_date",
    "due_date",
    "opening_balance",
    "debit",
    "credit",
    "closing_balance",
];

#[derive(Clone, Copy)]
enum ResultsScope {
    Accumulated,
    OpeningBalance,
}

impl ResultsScope {
    fn parse(value: &str) -> Result<Self, Box<dyn Error>> {
        match value {
            "acumulado" => Ok(Self::Accumulated),
            "con-saldo-inicial" => Ok(Self::OpeningBalance),
            _ => Err("scope must be acumulado or con-saldo-inicial".into()),
        }
    }

    fn key(self) -> &'static str {
        match self {
            Self::Accumulated => "acumulado",
            Self::OpeningBalance => "con-saldo-inicial",
        }
    }
}

#[derive(Default)]
struct DocumentBalance {
    document_date: String,
    due_date: String,
    opening: i128,
    debit: i128,
    credit: i128,
}

impl DocumentBalance {
    fn ctbalc18_closing(&self) -> Result<i128, Box<dyn Error>> {
        self.opening
            .checked_add(self.debit)
            .and_then(|amount| amount.checked_sub(self.credit))
            .ok_or_else(|| "CTBALC18 closing balance overflow".into())
    }

    fn visible(&self) -> Result<bool, Box<dyn Error>> {
        Ok(self.opening != 0
            || self.debit != 0
            || self.credit != 0
            || self.ctbalc18_closing()? != 0)
    }
}

pub fn emitir_ctbalc18_saldos_documento(
    journal: &Path,
    accounts: &Path,
    month: &str,
    currency: &str,
    account: &str,
    annex_type: &str,
    annex: &str,
    annexes: Option<&Path>,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate_ctbalc18_selection(month, currency)?;
    let account = account.trim();
    let annex_type = annex_type.trim();
    let annex = annex.trim();
    if account.is_empty() || annex_type.is_empty() || annex.is_empty() {
        return Err("account, annex type, and annex must not be empty".into());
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
    ) || !account_settings.balance_level.includes_document()
    {
        return Err(format!("account {account} must be a level-3 posting account").into());
    }
    if account_settings.annex_type != annex_type {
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
    let annex_name = annex_names
        .get(&(annex_type.to_owned(), annex.to_owned()))
        .map(|identity| identity.name.as_str())
        .unwrap_or_default();
    let (balances, totals) = accumulate_ctbalc18_documents(
        &fs::read(journal)?,
        month,
        currency,
        account,
        annex_type,
        annex,
    )?;
    write_ctbalc18_workpaper(
        &mut out,
        month,
        currency,
        account,
        account_name,
        annex_type,
        annex,
        annex_name,
        &balances,
        totals,
    )
}

pub fn emitir_ctbalc18_resultados(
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
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate_ctbalc18_selection(month, currency)?;
    let scope = ResultsScope::parse(scope)?;
    if !matches!(route, "02" | "03") {
        return Err("route must be 02 or 03".into());
    }
    let account = account.trim();
    let annex_type = annex_type.trim();
    let annex = annex.trim();
    if account.is_empty() || annex_type.is_empty() || annex.is_empty() {
        return Err("account, annex type, and annex must not be empty".into());
    }
    let selected_center = match (route, cost_center) {
        ("02", None) => None,
        ("02", Some(_)) => return Err("route 02 does not accept a cost center".into()),
        ("03", Some(center)) if !center.trim().is_empty() => Some(center.trim()),
        ("03", _) => return Err("route 03 requires a nonempty cost center".into()),
        _ => unreachable!("route was validated above"),
    };

    let account_data = fs::read(accounts)?;
    let account_settings = plan_de_cuentas::load_account_settings(&account_data)?;
    if !account_settings.contains_key(account) {
        return Err(format!("unknown account {account}").into());
    }
    let account_names = plan_de_cuentas::load_active_account_names(&account_data)?;
    let account_name = account_names
        .get(account)
        .ok_or_else(|| format!("missing account name for {account}"))?;
    let annex_names = annexes
        .map(|path| anexos::load_report_identities(&fs::read(path)?))
        .transpose()?
        .unwrap_or_default();
    let annex_name = annex_names
        .get(&(annex_type.to_owned(), annex.to_owned()))
        .map(|identity| identity.name.as_str())
        .unwrap_or_default();
    let (balances, totals) = accumulate_ctbalc18_results(
        &fs::read(journal)?,
        month,
        currency,
        route,
        account,
        annex_type,
        annex,
        selected_center,
        scope,
    )?;
    write_ctbalc18_results_workpaper(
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
        &balances,
        totals,
    )
}

fn accumulate_ctbalc18_results(
    data: &[u8],
    month: &str,
    currency: &str,
    route: &str,
    selected_account: &str,
    selected_annex_type: &str,
    selected_annex: &str,
    selected_center: Option<&str>,
    scope: ResultsScope,
) -> Result<
    (
        BTreeMap<(String, String), DocumentBalance>,
        (i128, i128, i128),
    ),
    Box<dyn Error>,
> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let dfeccom = optional_ctbalc18_column(&headers, "dfeccom")?;
    let date = optional_ctbalc18_column(&headers, "date")?;
    if dfeccom.is_none() && date.is_none() {
        return Err("journal needs a dfeccom or date column".into());
    }
    let account = column(&headers, "account")?;
    let side = column(&headers, "side")?;
    let annex_type = column(&headers, "annex_type")?;
    let annex = column(&headers, "annex")?;
    let source_currency = optional_ctbalc18_column(&headers, "currency")?;
    let amount = optional_ctbalc18_column(&headers, "amount")?;
    let mn_amount = optional_ctbalc18_column(&headers, "mn_amount")?;
    let us_amount = optional_ctbalc18_column(&headers, "us_amount")?;
    if mn_amount.is_some() != us_amount.is_some() {
        return Err("journal must include both mn_amount and us_amount columns".into());
    }
    if mn_amount.is_none() && (source_currency.is_none() || amount.is_none()) {
        return Err("journal needs currency and amount or both mn_amount and us_amount".into());
    }
    let cost_center = optional_ctbalc18_column(&headers, "cost_center")?;
    if selected_center.is_some() && cost_center.is_none() {
        return Err(
            format!("journal needs a cost_center column for CTBALC18 route {route}").into(),
        );
    }
    let document_type = column(&headers, "document_type")?;
    let document_number = column(&headers, "document_number")?;
    let document_date = optional_ctbalc18_column(&headers, "document_date")?;
    let due_date = optional_ctbalc18_column(&headers, "due_date")?;
    let deleted_column = optional_ctbalc18_column(&headers, "_deleted")?;
    let records = reader.records().collect::<Result<Vec<_>, _>>()?;
    for (index, row) in records.iter().enumerate() {
        if row.len() != headers.len() {
            return Err(
                format!("journal row {} has the wrong number of columns", index + 2).into(),
            );
        }
    }

    // The legacy TOP 1 lookup omits annex code and has no ordering.
    let mut document_dates = BTreeMap::<(String, String), (String, String)>::new();
    for (index, row) in records.iter().enumerate() {
        let row_number = index + 2;
        if let Some(deleted_index) = deleted_column
            && deleted(&row[deleted_index])
                .map_err(|error| format!("journal row {row_number}: {error}"))?
        {
            continue;
        }
        if row[account].trim() != selected_account || row[annex_type].trim() != selected_annex_type
        {
            continue;
        }
        document_dates
            .entry((
                row[document_type].trim().to_owned(),
                row[document_number].trim().to_owned(),
            ))
            .or_insert_with(|| {
                (
                    ctbalc18_value_at(row, document_date).trim().to_owned(),
                    ctbalc18_value_at(row, due_date).trim().to_owned(),
                )
            });
    }

    // The recovered SQL compares LEFT(DFECCOM,4) with Mid(sPer,3,4), a YYMM key.
    let selected_period = format!("{}{}", &month[2..4], &month[5..7]);
    let mut balances = BTreeMap::<(String, String), DocumentBalance>::new();
    let mut opening_total = 0_i128;
    let mut debit_total = 0_i128;
    let mut credit_total = 0_i128;
    for (index, row) in records.iter().enumerate() {
        let row_number = index + 2;
        if let Some(index) = deleted_column
            && deleted(&row[index]).map_err(|error| format!("journal row {row_number}: {error}"))?
        {
            continue;
        }
        if row[account].trim() != selected_account
            || row[annex_type].trim() != selected_annex_type
            || row[annex].trim() != selected_annex
            || selected_center
                .is_some_and(|center| ctbalc18_value_at(&row, cost_center).trim() != center)
        {
            continue;
        }
        let period = ctbalc18_period_key(&row, dfeccom, date, row_number)?;
        if period > selected_period {
            continue;
        }
        let value = ctbalc18_amount_for_currency(
            row,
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
        let key = (
            row[document_type].trim().to_owned(),
            row[document_number].trim().to_owned(),
        );
        let dates = document_dates.get(&key).cloned().unwrap_or_default();
        let balance = balances.entry(key).or_insert(DocumentBalance {
            document_date: dates.0,
            due_date: dates.1,
            ..DocumentBalance::default()
        });
        if matches!(scope, ResultsScope::OpeningBalance) && period < selected_period {
            let signed = match row[side].trim() {
                "D" => value,
                "H" => value
                    .checked_neg()
                    .ok_or("CTBALC18 opening balance overflow")?,
                value => {
                    return Err(format!("journal row {row_number} has invalid side {value}").into());
                }
            };
            balance.opening = balance
                .opening
                .checked_add(signed)
                .ok_or("CTBALC18 opening balance overflow")?;
            opening_total = opening_total
                .checked_add(signed)
                .ok_or("CTBALC18 total opening balance overflow")?;
        } else {
            match row[side].trim() {
                "D" => {
                    balance.debit = balance
                        .debit
                        .checked_add(value)
                        .ok_or("CTBALC18 debit total overflow")?;
                    debit_total = debit_total
                        .checked_add(value)
                        .ok_or("CTBALC18 total debit overflow")?;
                }
                "H" => {
                    balance.credit = balance
                        .credit
                        .checked_add(value)
                        .ok_or("CTBALC18 credit total overflow")?;
                    credit_total = credit_total
                        .checked_add(value)
                        .ok_or("CTBALC18 total credit overflow")?;
                }
                value => {
                    return Err(format!("journal row {row_number} has invalid side {value}").into());
                }
            }
        }
    }
    Ok((balances, (opening_total, debit_total, credit_total)))
}

fn write_ctbalc18_results_workpaper(
    out: &mut impl Write,
    route: &str,
    scope: ResultsScope,
    month: &str,
    currency: &str,
    account: &str,
    account_name: &str,
    annex_type: &str,
    annex: &str,
    annex_name: &str,
    cost_center: &str,
    balances: &BTreeMap<(String, String), DocumentBalance>,
    totals: (i128, i128, i128),
) -> Result<(), Box<dyn Error>> {
    let year = &month[..4];
    let scope = scope.key();
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(RESULTS_HEADERS)?;
    writer.write_record([
        "criteria",
        "partial",
        route,
        scope,
        year,
        month,
        currency,
        account,
        account_name,
        annex_type,
        annex,
        annex_name,
        cost_center,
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
    for ((document_type, document_number), balance) in balances {
        if !balance.visible()? {
            continue;
        }
        writer.write_record([
            "document".to_owned(),
            "partial".to_owned(),
            route.to_owned(),
            scope.to_owned(),
            year.to_owned(),
            month.to_owned(),
            currency.to_owned(),
            account.to_owned(),
            account_name.to_owned(),
            annex_type.to_owned(),
            annex.to_owned(),
            annex_name.to_owned(),
            cost_center.to_owned(),
            document_type.clone(),
            document_number.clone(),
            format!("{document_type}-{document_number}"),
            balance.document_date.clone(),
            balance.due_date.clone(),
            money(balance.opening),
            money(balance.debit),
            money(balance.credit),
            money(balance.ctbalc18_closing()?),
        ])?;
    }
    let closing = totals
        .0
        .checked_add(totals.1)
        .and_then(|value| value.checked_sub(totals.2))
        .ok_or("CTBALC18 total closing balance overflow")?;
    writer.write_record([
        "total".to_owned(),
        "partial".to_owned(),
        route.to_owned(),
        scope.to_owned(),
        year.to_owned(),
        month.to_owned(),
        currency.to_owned(),
        account.to_owned(),
        account_name.to_owned(),
        annex_type.to_owned(),
        annex.to_owned(),
        annex_name.to_owned(),
        cost_center.to_owned(),
        String::new(),
        String::new(),
        "TOTAL".to_owned(),
        String::new(),
        String::new(),
        money(totals.0),
        money(totals.1),
        money(totals.2),
        money(closing),
    ])?;
    writer.flush()?;
    Ok(())
}

fn accumulate_ctbalc18_documents(
    data: &[u8],
    month: &str,
    currency: &str,
    selected_account: &str,
    selected_annex_type: &str,
    selected_annex: &str,
) -> Result<
    (
        BTreeMap<(String, String), DocumentBalance>,
        (i128, i128, i128),
    ),
    Box<dyn Error>,
> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let dfeccom = optional_ctbalc18_column(&headers, "dfeccom")?;
    let date = optional_ctbalc18_column(&headers, "date")?;
    if dfeccom.is_none() && date.is_none() {
        return Err("journal needs a dfeccom or date column".into());
    }
    let account = column(&headers, "account")?;
    let side = column(&headers, "side")?;
    let annex_type = column(&headers, "annex_type")?;
    let annex = column(&headers, "annex")?;
    let document_type = column(&headers, "document_type")?;
    let document_number = column(&headers, "document_number")?;
    let source_currency = optional_ctbalc18_column(&headers, "currency")?;
    let amount = optional_ctbalc18_column(&headers, "amount")?;
    let mn_amount = optional_ctbalc18_column(&headers, "mn_amount")?;
    let us_amount = optional_ctbalc18_column(&headers, "us_amount")?;
    if mn_amount.is_some() != us_amount.is_some() {
        return Err("journal must include both mn_amount and us_amount columns".into());
    }
    if mn_amount.is_none() && (source_currency.is_none() || amount.is_none()) {
        return Err("journal needs currency and amount or both mn_amount and us_amount".into());
    }
    let document_date = optional_ctbalc18_column(&headers, "document_date")?;
    let due_date = optional_ctbalc18_column(&headers, "due_date")?;
    let deleted_column = optional_ctbalc18_column(&headers, "_deleted")?;
    let records = reader.records().collect::<Result<Vec<_>, _>>()?;
    for (index, row) in records.iter().enumerate() {
        if row.len() != headers.len() {
            return Err(
                format!("journal row {} has the wrong number of columns", index + 2).into(),
            );
        }
    }

    let mut document_dates = BTreeMap::<(String, String), (String, String)>::new();
    for (index, row) in records.iter().enumerate() {
        let row_number = index + 2;
        if let Some(index) = deleted_column
            && deleted(&row[index]).map_err(|error| format!("journal row {row_number}: {error}"))?
        {
            continue;
        }
        if row[account].trim() != selected_account || row[annex_type].trim() != selected_annex_type
        {
            continue;
        }
        document_dates
            .entry((
                row[document_type].trim().to_owned(),
                row[document_number].trim().to_owned(),
            ))
            .or_insert_with(|| {
                (
                    ctbalc18_value_at(row, document_date).trim().to_owned(),
                    ctbalc18_value_at(row, due_date).trim().to_owned(),
                )
            });
    }

    let mut balances = BTreeMap::<(String, String), DocumentBalance>::new();
    let mut opening_total = 0_i128;
    let mut debit_total = 0_i128;
    let mut credit_total = 0_i128;
    // Match the legacy LEFT(DFECCOM,4) period key (YYMM), not a full date.
    let selected_period = format!("{}{}", &month[2..4], &month[5..7]);
    for (index, row) in records.iter().enumerate() {
        let row_number = index + 2;
        if let Some(index) = deleted_column
            && deleted(&row[index]).map_err(|error| format!("journal row {row_number}: {error}"))?
        {
            continue;
        }
        if row[account].trim() != selected_account
            || row[annex_type].trim() != selected_annex_type
            || row[annex].trim() != selected_annex
        {
            continue;
        }
        let period = ctbalc18_period_key(&row, dfeccom, date, row_number)?;
        if period > selected_period {
            continue;
        }
        let value = ctbalc18_amount_for_currency(
            row,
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
        let key = (
            row[document_type].trim().to_owned(),
            row[document_number].trim().to_owned(),
        );
        let dates = document_dates.get(&key).cloned().unwrap_or_default();
        let balance = balances.entry(key.clone()).or_insert(DocumentBalance {
            document_date: dates.0,
            due_date: dates.1,
            ..DocumentBalance::default()
        });
        if period < selected_period {
            let signed = match row[side].trim() {
                "D" => value,
                "H" => value
                    .checked_neg()
                    .ok_or("CTBALC18 opening balance overflow")?,
                side => {
                    return Err(format!("journal row {row_number} has invalid side {side}").into());
                }
            };
            balance.opening = balance
                .opening
                .checked_add(signed)
                .ok_or("CTBALC18 opening balance overflow")?;
            opening_total = opening_total
                .checked_add(signed)
                .ok_or("CTBALC18 total opening balance overflow")?;
        } else {
            match row[side].trim() {
                "D" => {
                    balance.debit = balance
                        .debit
                        .checked_add(value)
                        .ok_or("CTBALC18 debit total overflow")?;
                    debit_total = debit_total
                        .checked_add(value)
                        .ok_or("CTBALC18 total debit overflow")?;
                }
                "H" => {
                    balance.credit = balance
                        .credit
                        .checked_add(value)
                        .ok_or("CTBALC18 credit total overflow")?;
                    credit_total = credit_total
                        .checked_add(value)
                        .ok_or("CTBALC18 total credit overflow")?;
                }
                side => {
                    return Err(format!("journal row {row_number} has invalid side {side}").into());
                }
            }
        }
    }
    Ok((balances, (opening_total, debit_total, credit_total)))
}

fn write_ctbalc18_workpaper(
    out: &mut impl Write,
    month: &str,
    currency: &str,
    account: &str,
    account_name: &str,
    annex_type: &str,
    annex: &str,
    annex_name: &str,
    balances: &BTreeMap<(String, String), DocumentBalance>,
    totals: (i128, i128, i128),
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
    for ((document_type, document_number), balance) in balances {
        if !balance.visible()? {
            continue;
        }
        writer.write_record([
            "document".to_owned(),
            "partial".to_owned(),
            month.to_owned(),
            currency.to_owned(),
            account.to_owned(),
            account_name.to_owned(),
            annex_type.to_owned(),
            annex.to_owned(),
            annex_name.to_owned(),
            document_type.clone(),
            document_number.clone(),
            format!("{document_type}-{document_number}"),
            balance.document_date.clone(),
            balance.due_date.clone(),
            money(balance.opening),
            money(balance.debit),
            money(balance.credit),
            money(balance.ctbalc18_closing()?),
        ])?;
    }
    let total_closing = totals
        .0
        .checked_add(totals.1)
        .and_then(|value| value.checked_sub(totals.2))
        .ok_or("CTBALC18 total closing balance overflow")?;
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
        "TOTAL",
        "",
        "",
        &money(totals.0),
        &money(totals.1),
        &money(totals.2),
        &money(total_closing),
    ])?;
    writer.flush()?;
    Ok(())
}

fn ctbalc18_amount_for_currency(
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
        return ctbalc18_parse_amount(value);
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

fn ctbalc18_parse_amount(value: &str) -> Result<i128, Box<dyn Error>> {
    if value.trim().is_empty() {
        Ok(0)
    } else {
        cents(value).map_err(|error| error.into())
    }
}

fn validate_ctbalc18_selection(month: &str, currency: &str) -> Result<(), Box<dyn Error>> {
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

fn optional_ctbalc18_column(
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

fn ctbalc18_period_key(
    row: &csv::StringRecord,
    dfeccom: Option<usize>,
    date: Option<usize>,
    row_number: usize,
) -> Result<String, Box<dyn Error>> {
    if let Some(index) = dfeccom {
        let value = &row[index];
        if !value.is_ascii() {
            return Err(format!("journal row {row_number} has a non-ASCII dfeccom value").into());
        }
        let prefix = &value[..value.len().min(4)];
        return Ok(format!("{prefix:<4}"));
    }

    let index = date.ok_or("journal needs a dfeccom or date column")?;
    let value = row[index].trim();
    if !comprobantes::valid_date(value) {
        return Err(format!("journal row {row_number} has an invalid date").into());
    }
    Ok(format!("{}{}", &value[2..4], &value[5..7]))
}

fn ctbalc18_value_at(row: &csv::StringRecord, index: Option<usize>) -> &str {
    index.map(|index| &row[index]).unwrap_or("")
}
