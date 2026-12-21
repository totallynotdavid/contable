use super::estados_cuenta;
use std::{error::Error, io::Write, path::Path};

const HEADERS: [&str; 23] = [
    "record_type",
    "bank",
    "account_number",
    "statement",
    "currency",
    "start_date",
    "end_date",
    "opening_balance",
    "charges",
    "credits",
    "final_balance",
    "creation_user",
    "creation_date",
    "origin",
    "item",
    "date",
    "reference",
    "document_type",
    "document_number",
    "charge",
    "credit",
    "running_balance",
    "parity_status",
];

pub fn consultar(
    bank_accounts_path: &Path,
    document_types_path: &Path,
    statements_path: &Path,
    movements_path: &Path,
    bank: &str,
    number: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let detail = estados_cuenta::statement_detail(
        bank_accounts_path,
        document_types_path,
        statements_path,
        movements_path,
        bank,
        number,
    )?;
    let statement = detail.statement;
    let creation_user = statement.legacy_ec_user.as_deref().unwrap_or_default();
    let creation_date = statement.legacy_ec_date.as_deref().unwrap_or_default();
    let origin = match statement.legacy_ec_tipori.as_deref() {
        Some("A") => "AUTOMATICO",
        Some(_) => "MANUAL",
        None => "",
    };
    let opening_balance = statement.opening_balance.unwrap_or_default();
    let charges = statement.charges.unwrap_or_default();
    let credits = statement.credits.unwrap_or_default();
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(HEADERS)?;
    writer.write_record([
        "statement",
        statement.bank.as_str(),
        detail.account_number.as_str(),
        statement.number.as_str(),
        statement.currency.as_str(),
        statement.start_date.as_str(),
        statement.end_date.as_str(),
        &crate::contabilidad::importes::money(opening_balance),
        &crate::contabilidad::importes::money(charges),
        &crate::contabilidad::importes::money(credits),
        &crate::contabilidad::importes::money(detail.final_balance),
        creation_user,
        creation_date,
        origin,
        "",
        "",
        "",
        "",
        "",
        "",
        "",
        "",
        "partial",
    ])?;
    for movement in detail.movements {
        writer.write_record([
            "movement",
            statement.bank.as_str(),
            detail.account_number.as_str(),
            statement.number.as_str(),
            statement.currency.as_str(),
            "",
            "",
            "",
            "",
            "",
            "",
            "",
            "",
            "",
            movement.item.as_str(),
            movement.date.as_str(),
            movement.reference.as_str(),
            movement.document_type.as_str(),
            movement.document_number.as_str(),
            &crate::contabilidad::importes::money(movement.charge),
            &crate::contabilidad::importes::money(movement.credit),
            &crate::contabilidad::importes::money(movement.running_balance),
            "partial",
        ])?;
    }
    writer.flush()?;
    Ok(())
}
