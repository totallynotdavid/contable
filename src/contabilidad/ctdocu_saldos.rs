use crate::{
    contabilidad::{anexos, plan_de_cuentas},
    vouchers::{cents, column, deleted},
};
use std::{collections::BTreeMap, error::Error, fs, path::Path};

#[derive(Clone)]
pub(crate) struct Balance {
    pub(crate) source_row: usize,
    pub(crate) account: String,
    pub(crate) account_name: String,
    pub(crate) account_kind: String,
    pub(crate) annex_type: String,
    pub(crate) annex: String,
    pub(crate) annex_name: String,
    pub(crate) usd_prior: i128,
    pub(crate) usd_current: i128,
    pub(crate) mn_prior: i128,
    pub(crate) mn_current: i128,
}

pub(crate) fn load(
    balances_path: &Path,
    accounts_path: &Path,
    annexes_path: &Path,
    level: &str,
    account_start: &str,
    account_end: &str,
) -> Result<Vec<Balance>, Box<dyn Error>> {
    if !matches!(level, "2" | "3") {
        return Err("balance level must be 2 or 3".into());
    }
    load_filtered(
        balances_path,
        accounts_path,
        annexes_path,
        Some(level),
        None,
        account_start,
        account_end,
    )
}

pub(crate) fn load_for_annex_type(
    balances_path: &Path,
    accounts_path: &Path,
    annexes_path: &Path,
    annex_type: &str,
    account_start: &str,
    account_end: &str,
) -> Result<Vec<Balance>, Box<dyn Error>> {
    load_filtered(
        balances_path,
        accounts_path,
        annexes_path,
        None,
        Some(annex_type),
        account_start,
        account_end,
    )
}

pub(crate) fn load_for_ctcobr80(
    balances_path: &Path,
    accounts_path: &Path,
    annexes_path: &Path,
    account_start: Option<&str>,
    account_end: Option<&str>,
) -> Result<Vec<Balance>, Box<dyn Error>> {
    validate_account_range(account_start, account_end)?;
    load_rows(
        balances_path,
        accounts_path,
        annexes_path,
        None,
        None,
        None,
        account_start,
        account_end,
        false,
    )
}

pub(crate) fn load_for_ctdocu19(
    balances_path: &Path,
    accounts_path: &Path,
    annexes_path: &Path,
    annex_type: &str,
    annex: &str,
) -> Result<Vec<Balance>, Box<dyn Error>> {
    load_rows(
        balances_path,
        accounts_path,
        annexes_path,
        Some("3"),
        Some(annex_type),
        Some((annex_type, annex)),
        None,
        None,
        true,
    )
}

pub(crate) fn load_all_for_ctdocu19(
    balances_path: &Path,
    accounts_path: &Path,
    annexes_path: &Path,
) -> Result<Vec<Balance>, Box<dyn Error>> {
    load_rows(
        balances_path,
        accounts_path,
        annexes_path,
        Some("3"),
        None,
        None,
        None,
        None,
        true,
    )
}

fn load_filtered(
    balances_path: &Path,
    accounts_path: &Path,
    annexes_path: &Path,
    level: Option<&str>,
    selected_annex_type: Option<&str>,
    account_start: &str,
    account_end: &str,
) -> Result<Vec<Balance>, Box<dyn Error>> {
    validate_account_range(Some(account_start), Some(account_end))?;
    load_rows(
        balances_path,
        accounts_path,
        annexes_path,
        level,
        selected_annex_type,
        None,
        Some(account_start),
        Some(account_end),
        false,
    )
}

fn validate_account_range(
    account_start: Option<&str>,
    account_end: Option<&str>,
) -> Result<(), Box<dyn Error>> {
    for value in [account_start, account_end].into_iter().flatten() {
        if value.is_empty() || value.len() > 8 {
            return Err("account range must use codes of one to eight characters".into());
        }
    }
    if let (Some(start), Some(end)) = (account_start, account_end)
        && start > end
    {
        return Err("account range start must not be after end".into());
    }
    Ok(())
}

fn load_rows(
    balances_path: &Path,
    accounts_path: &Path,
    annexes_path: &Path,
    level: Option<&str>,
    selected_annex_type: Option<&str>,
    selected_annex: Option<(&str, &str)>,
    account_start: Option<&str>,
    account_end: Option<&str>,
    include_zero: bool,
) -> Result<Vec<Balance>, Box<dyn Error>> {
    let account_data = fs::read(accounts_path)?;
    let account_names = load_account_names(&account_data)?;
    for account in [account_start, account_end].into_iter().flatten() {
        if !account_names.contains_key(account) {
            return Err(format!("unknown account {account}").into());
        }
    }
    let settings = plan_de_cuentas::load_account_settings(&account_data)?;
    if let Some(annex_type) = selected_annex_type {
        for account in [account_start, account_end].into_iter().flatten() {
            let account_settings = settings
                .get(account)
                .ok_or_else(|| format!("unknown account {account}"))?;
            if account_settings.kind == "X" || account_settings.annex_type != annex_type {
                return Err("account range does not match annex type".into());
            }
        }
    }
    let annex_identities = anexos::load_report_identities(&fs::read(annexes_path)?)?;

    let data = fs::read(balances_path)?;
    let mut reader = csv::Reader::from_reader(data.as_slice());
    let headers = reader.headers()?.clone();
    let account = column(&headers, "AACUENTA")?;
    let annex = column(&headers, "AACODANE")?;
    let annex_type = column(&headers, "AAVANEXO")?;
    let usd_prior = column(&headers, "AAUSSALAN")?;
    let usd_current = column(&headers, "AAUSSALDO")?;
    let mn_prior = column(&headers, "AAMNSALAN")?;
    let mn_current = column(&headers, "AAMNSALDO")?;
    let is_deleted = column(&headers, "_deleted")?;
    let mut rows = Vec::new();

    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let source_row = index + 2;
        if deleted(&row[is_deleted])? {
            continue;
        }
        let account_code = row[account].trim();
        if account_start.is_some_and(|start| account_code < start)
            || account_end.is_some_and(|end| account_code > end)
        {
            continue;
        }
        let Some(account_name) = account_names.get(account_code) else {
            continue;
        };
        let Some(account_settings) = settings.get(account_code) else {
            continue;
        };
        if level.is_some_and(|level| account_settings.balance_level != level) {
            continue;
        }
        if selected_annex_type.is_some_and(|annex_type| {
            account_settings.kind == "X" || account_settings.annex_type != annex_type
        }) {
            continue;
        }

        let annex_code = row[annex].trim();
        let annex_type = row[annex_type].trim();
        if selected_annex_type.is_some_and(|selected| annex_type != selected) {
            continue;
        }
        if selected_annex.is_some_and(|(selected_type, selected_code)| {
            annex_type != selected_type || annex_code != selected_code
        }) {
            continue;
        }
        let annex_name = annex_identities
            .get(&(annex_type.to_owned(), annex_code.to_owned()))
            .map(|identity| identity.name.as_str())
            .unwrap_or_default();
        let balance = Balance {
            source_row,
            account: account_code.to_owned(),
            account_name: account_name.clone(),
            account_kind: account_settings.kind.clone(),
            annex_type: annex_type.to_owned(),
            annex: annex_code.to_owned(),
            annex_name: annex_name.to_owned(),
            usd_prior: amount(&row[usd_prior], source_row, "USD prior")?,
            usd_current: amount(&row[usd_current], source_row, "USD current")?,
            mn_prior: amount(&row[mn_prior], source_row, "MN prior")?,
            mn_current: amount(&row[mn_current], source_row, "MN current")?,
        };
        if include_zero
            || balance.usd_prior != 0
            || balance.usd_current != 0
            || balance.mn_prior != 0
            || balance.mn_current != 0
        {
            rows.push(balance);
        }
    }
    rows.sort_by(|left, right| {
        (&left.account, &left.annex, left.source_row).cmp(&(
            &right.account,
            &right.annex,
            right.source_row,
        ))
    });
    Ok(rows)
}

fn load_account_names(data: &[u8]) -> Result<BTreeMap<String, String>, Box<dyn Error>> {
    Ok(
        crate::contabilidad::plan_de_cuentas::load_active_account_names(data)?
            .into_iter()
            .collect(),
    )
}

fn amount(value: &str, row: usize, field: &str) -> Result<i128, Box<dyn Error>> {
    if value.trim().is_empty() {
        return Ok(0);
    }
    cents(value.trim())
        .map_err(|error| format!("row {row}: invalid {field} balance: {error}").into())
}
