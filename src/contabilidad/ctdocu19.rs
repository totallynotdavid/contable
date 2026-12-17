use crate::contabilidad::{anexos, ctdocu_saldos};
use std::{error::Error, fs, io::Write, path::Path};

const HEADERS: [&str; 10] = [
    "record_type",
    "parity",
    "source_row",
    "annex_type",
    "annex",
    "annex_name",
    "account",
    "account_name",
    "usd_balance",
    "mn_balance",
];
const ANNEX_HEADERS: [&str; 6] = [
    "record_type",
    "parity",
    "annex_type",
    "annex_type_name",
    "annex",
    "annex_name",
];

pub fn listar(
    annexes_path: &Path,
    annex_types_path: &Path,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let identities = anexos::load_report_identities(&fs::read(annexes_path)?)?;
    let type_names = anexos::load_report_type_names(annex_types_path)?;
    let mut writer = csv::Writer::from_writer(&mut out);
    writer.write_record(ANNEX_HEADERS)?;
    for ((annex_type, annex), identity) in identities {
        let type_name = type_names
            .get(&annex_type)
            .ok_or_else(|| format!("unknown annex type {annex_type}"))?;
        writer.write_record([
            "annex",
            "partial",
            annex_type.as_str(),
            type_name.as_str(),
            annex.as_str(),
            identity.name.as_str(),
        ])?;
    }
    writer.flush()?;
    Ok(())
}

pub fn listar_saldos(
    balances_path: &Path,
    accounts_path: &Path,
    annexes_path: &Path,
    order: &str,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    if !matches!(order, "codigo" | "descripcion") {
        return Err("order must be codigo or descripcion".into());
    }
    let mut balances =
        ctdocu_saldos::load_all_for_ctdocu19(balances_path, accounts_path, annexes_path)?;
    balances.sort_by(|left, right| {
        if order == "codigo" {
            (
                &left.annex_type,
                &left.annex,
                &left.account,
                left.source_row,
            )
                .cmp(&(
                    &right.annex_type,
                    &right.annex,
                    &right.account,
                    right.source_row,
                ))
        } else {
            (
                &left.annex_type,
                &left.annex_name,
                &left.annex,
                &left.account,
                left.source_row,
            )
                .cmp(&(
                    &right.annex_type,
                    &right.annex_name,
                    &right.annex,
                    &right.account,
                    right.source_row,
                ))
        }
    });

    let mut writer = csv::Writer::from_writer(&mut out);
    writer.write_record(HEADERS)?;
    let mut usd_total = 0i128;
    let mut mn_total = 0i128;
    for balance in &balances {
        usd_total = usd_total
            .checked_add(balance.usd_current)
            .ok_or("CTDOCU19 USD total overflow")?;
        mn_total = mn_total
            .checked_add(balance.mn_current)
            .ok_or("CTDOCU19 MN total overflow")?;
        writer.write_record(detail_row(balance))?;
    }
    writer.write_record([
        "total",
        "partial",
        "",
        "",
        "",
        "",
        "",
        "",
        &crate::contabilidad::importes::money(usd_total),
        &crate::contabilidad::importes::money(mn_total),
    ])?;
    writer.flush()?;
    Ok(())
}

pub fn consultar(
    balances_path: &Path,
    accounts_path: &Path,
    annexes_path: &Path,
    annex_type: &str,
    annex: &str,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    if annex_type.len() != 1 || !annex_type.bytes().all(|byte| byte.is_ascii_alphanumeric()) {
        return Err("annex type must be one alphanumeric character".into());
    }
    if annex.is_empty() {
        return Err("annex code cannot be empty".into());
    }

    let identities = anexos::load_report_identities(&fs::read(annexes_path)?)?;
    let identity = identities
        .get(&(annex_type.to_owned(), annex.to_owned()))
        .ok_or_else(|| format!("annex {annex_type}/{annex} was not found"))?;
    let balances = ctdocu_saldos::load_for_ctdocu19(
        balances_path,
        accounts_path,
        annexes_path,
        annex_type,
        annex,
    )?;

    let mut writer = csv::Writer::from_writer(&mut out);
    writer.write_record(HEADERS)?;
    writer.write_record([
        "criteria",
        "partial",
        "",
        annex_type,
        annex,
        &identity.name,
        "",
        "",
        "",
        "",
    ])?;

    let mut usd_total = 0i128;
    let mut mn_total = 0i128;
    for balance in &balances {
        usd_total = usd_total
            .checked_add(balance.usd_current)
            .ok_or("CTDOCU19 USD total overflow")?;
        mn_total = mn_total
            .checked_add(balance.mn_current)
            .ok_or("CTDOCU19 MN total overflow")?;
        writer.write_record(detail_row(balance))?;
    }
    writer.write_record(total_row(
        annex_type,
        annex,
        &identity.name,
        usd_total,
        mn_total,
    ))?;
    writer.flush()?;
    Ok(())
}

fn detail_row(balance: &ctdocu_saldos::Balance) -> [String; 10] {
    [
        "detail".to_owned(),
        "partial".to_owned(),
        balance.source_row.to_string(),
        balance.annex_type.clone(),
        balance.annex.clone(),
        balance.annex_name.clone(),
        balance.account.clone(),
        balance.account_name.clone(),
        crate::contabilidad::importes::money(balance.usd_current),
        crate::contabilidad::importes::money(balance.mn_current),
    ]
}

fn total_row(
    annex_type: &str,
    annex: &str,
    annex_name: &str,
    usd_total: i128,
    mn_total: i128,
) -> [String; 10] {
    [
        "total".to_owned(),
        "partial".to_owned(),
        String::new(),
        annex_type.to_owned(),
        annex.to_owned(),
        annex_name.to_owned(),
        String::new(),
        String::new(),
        crate::contabilidad::importes::money(usd_total),
        crate::contabilidad::importes::money(mn_total),
    ]
}
