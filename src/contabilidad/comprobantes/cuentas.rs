use crate::{
    contabilidad::{areas, centros_costo, plan_de_cuentas},
    vouchers::{self, column},
};
use std::error::Error;

pub(crate) fn validate_account_types_with_cost_centers(
    accounts: &[u8],
    journal: &[u8],
    cost_centers: Option<&[u8]>,
) -> Result<(), Box<dyn Error>> {
    validate_account_entries(
        accounts,
        journal,
        EntrySource::Existing,
        cost_centers,
        None,
        false,
    )
}

pub(crate) fn validate_account_types_with_areas(
    accounts: &[u8],
    journal: &[u8],
    cost_centers: Option<&[u8]>,
    area_data: Option<&[u8]>,
) -> Result<(), Box<dyn Error>> {
    validate_account_entries(
        accounts,
        journal,
        EntrySource::Existing,
        cost_centers,
        area_data,
        false,
    )
}

pub(crate) fn validate_payment_method_value(
    account: &str,
    required: bool,
    payment_method: Option<&str>,
) -> Result<(), Box<dyn Error>> {
    if !required {
        if payment_method.is_some_and(|method| !method.is_empty()) {
            return Err(format!("account {account} is not configured for payment_method").into());
        }
        return Ok(());
    }

    let payment_method = payment_method
        .filter(|method| !method.is_empty())
        .ok_or_else(|| format!("account {account} requires payment_method"))?;
    if payment_method.len() > 8
        || payment_method.trim() != payment_method
        || payment_method.chars().any(char::is_control)
    {
        return Err(format!("invalid payment_method code for account {account}").into());
    }
    Ok(())
}

pub(crate) fn validate_account_types_for_finalization(
    accounts: &[u8],
    journal: &[u8],
    cost_centers: Option<&[u8]>,
    area_data: Option<&[u8]>,
    require_area_catalog: bool,
) -> Result<(), Box<dyn Error>> {
    validate_account_entries(
        accounts,
        journal,
        EntrySource::Finalization,
        cost_centers,
        area_data,
        require_area_catalog,
    )
}

pub(crate) fn validate_manual_entries(
    accounts: &[u8],
    voucher: &[u8],
    cost_centers: Option<&[u8]>,
    area_data: Option<&[u8]>,
    require_area_catalog: bool,
) -> Result<(), Box<dyn Error>> {
    validate_account_entries(
        accounts,
        voucher,
        EntrySource::Manual,
        cost_centers,
        area_data,
        require_area_catalog,
    )
}

#[derive(Clone, Copy)]
enum EntrySource {
    Existing,
    Manual,
    Finalization,
}

fn validate_account_entries(
    accounts: &[u8],
    journal: &[u8],
    source: EntrySource,
    cost_center_data: Option<&[u8]>,
    area_data: Option<&[u8]>,
    require_area_catalog: bool,
) -> Result<(), Box<dyn Error>> {
    let accounts_by_code = plan_de_cuentas::load_account_settings(accounts)?;
    let cost_centers = cost_center_data
        .map(centros_costo::load_centers)
        .transpose()?;
    let area_catalog = area_data.map(areas::load).transpose()?;
    let mut reader = csv::Reader::from_reader(journal);
    let headers = reader.headers()?.clone();
    let account = column(&headers, "account")?;
    let cost_center = headers.iter().position(|name| name == "cost_center");
    let area = headers.iter().position(|name| name == "area");
    let deleted_column = headers.iter().position(|name| name == "_deleted");
    for (i, row) in reader.records().enumerate() {
        let row = row?;
        if vouchers::journal_row_is_deleted(&row, deleted_column, i + 2)? {
            continue;
        }
        let code = &row[account];
        let settings = accounts_by_code.get(code);
        match settings.map(|account| account.kind) {
            Some(
                plan_de_cuentas::TipoCuenta::A
                | plan_de_cuentas::TipoCuenta::P
                | plan_de_cuentas::TipoCuenta::G
                | plan_de_cuentas::TipoCuenta::V
                | plan_de_cuentas::TipoCuenta::O
                | plan_de_cuentas::TipoCuenta::M,
            ) => (),
            Some(plan_de_cuentas::TipoCuenta::X) => {
                return Err(
                    format!("row {}: title account {code} cannot receive entries", i + 2).into(),
                );
            }
            None => return Err(format!("row {}: unknown account {code}", i + 2).into()),
        }
        let settings = settings.unwrap();
        if matches!(source, EntrySource::Manual | EntrySource::Finalization)
            && settings.status == plan_de_cuentas::EstadoCuenta::Anulada
        {
            return Err(format!("row {}: account {code} is annulled", i + 2).into());
        }
        let center = cost_center.map(|index| &row[index]).unwrap_or("");
        if settings.requires_cost_center && center.is_empty() {
            return Err(format!("row {}: account {code} requires a cost center", i + 2).into());
        }
        let area_code = area.map(|index| &row[index]).unwrap_or("");
        if settings.requires_area && area_code.is_empty() {
            return Err(format!("row {}: account {code} requires an area", i + 2).into());
        }
        if !area_code.is_empty() && (area_catalog.is_some() || require_area_catalog) {
            if matches!(source, EntrySource::Manual | EntrySource::Finalization)
                && !settings.requires_area
            {
                return Err(
                    format!("row {}: account {code} is not configured for areas", i + 2).into(),
                );
            }
            let areas = area_catalog
                .as_ref()
                .ok_or("area CSV is required for journal entries with areas")?;
            if !areas.contains_key(area_code) {
                return Err(format!("row {}: unknown area {area_code}", i + 2).into());
            }
        }
        if !center.is_empty() {
            if !settings.requires_cost_center {
                return Err(format!(
                    "row {}: account {code} is not configured for cost centers",
                    i + 2
                )
                .into());
            }
            let centers = cost_centers
                .as_ref()
                .ok_or("cost center CSV is required for journal entries with cost centers")?;
            if !centers.contains_key(center) {
                return Err(format!("row {}: unknown cost center {center}", i + 2).into());
            }
        }
        if matches!(source, EntrySource::Manual)
            && settings.registration_mode == plan_de_cuentas::ModoRegistroCuenta::Automatico
        {
            return Err(format!("row {}: account {code} is automatic", i + 2).into());
        }
    }
    Ok(())
}
