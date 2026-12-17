use std::{error::Error, fs, io::Write, path::Path};

pub use super::cuentas_bancos::{agregar, crear, eliminar, importar, listar, modificar};

pub fn sincronizar(
    bank_accounts_path: &Path,
    annexes_path: &Path,
    annex_types_path: &Path,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let bank_accounts = super::cuentas_bancos::load_report_accounts(bank_accounts_path)?;
    let annexes = fs::read(annexes_path)?;
    let annex_types = fs::read(annex_types_path)?;
    super::anexos::sincronizar_bancos(&annexes, &annex_types, &bank_accounts, out)
}

pub fn importar_sincronizado(
    legacy_bank_accounts_path: &Path,
    annexes_path: &Path,
    annex_types_path: &Path,
    output_dir: &Path,
) -> Result<(), Box<dyn Error>> {
    let mut bank_accounts = Vec::new();
    super::cuentas_bancos::importar(legacy_bank_accounts_path, &mut bank_accounts)?;
    write_synchronized_dataset(&bank_accounts, annexes_path, annex_types_path, output_dir)
}

#[allow(clippy::too_many_arguments)]
pub fn agregar_sincronizado(
    bank_accounts_path: &Path,
    chart_path: &Path,
    annexes_path: &Path,
    annex_types_path: &Path,
    output_dir: &Path,
    code: &str,
    description: &str,
    bank_name: &str,
    account_number: &str,
    currency: &str,
    financial_entity: &str,
    report_account_type: &str,
    report_order: &str,
    ledger_account: &str,
) -> Result<(), Box<dyn Error>> {
    let mut bank_accounts = Vec::new();
    super::cuentas_bancos::agregar(
        bank_accounts_path,
        chart_path,
        code,
        description,
        bank_name,
        account_number,
        currency,
        financial_entity,
        report_account_type,
        report_order,
        ledger_account,
        &mut bank_accounts,
    )?;
    write_synchronized_dataset(&bank_accounts, annexes_path, annex_types_path, output_dir)
}

#[allow(clippy::too_many_arguments)]
pub fn modificar_sincronizado(
    bank_accounts_path: &Path,
    chart_path: &Path,
    annexes_path: &Path,
    annex_types_path: &Path,
    output_dir: &Path,
    code: &str,
    description: &str,
    bank_name: &str,
    account_number: &str,
    currency: &str,
    financial_entity: &str,
    report_account_type: &str,
    report_order: &str,
    ledger_account: &str,
) -> Result<(), Box<dyn Error>> {
    let mut bank_accounts = Vec::new();
    super::cuentas_bancos::modificar(
        bank_accounts_path,
        chart_path,
        code,
        description,
        bank_name,
        account_number,
        currency,
        financial_entity,
        report_account_type,
        report_order,
        ledger_account,
        &mut bank_accounts,
    )?;
    write_synchronized_dataset(&bank_accounts, annexes_path, annex_types_path, output_dir)
}

pub fn eliminar_sincronizado(
    bank_accounts_path: &Path,
    annexes_path: &Path,
    annex_types_path: &Path,
    output_dir: &Path,
    code: &str,
) -> Result<(), Box<dyn Error>> {
    let mut bank_accounts = Vec::new();
    super::cuentas_bancos::eliminar(bank_accounts_path, code, &mut bank_accounts)?;
    let mut annexes = Vec::new();
    super::anexos::eliminar_anexo_banco(
        &fs::read(annexes_path)?,
        &fs::read(annex_types_path)?,
        code,
        &mut annexes,
    )?;
    write_dataset(output_dir, &bank_accounts, &annexes)
}

fn write_synchronized_dataset(
    bank_accounts_data: &[u8],
    annexes_path: &Path,
    annex_types_path: &Path,
    output_dir: &Path,
) -> Result<(), Box<dyn Error>> {
    let bank_accounts = super::cuentas_bancos::load_report_accounts_from_data(bank_accounts_data)?;
    let annexes = fs::read(annexes_path)?;
    let annex_types = fs::read(annex_types_path)?;
    let mut updated_annexes = Vec::new();
    super::anexos::sincronizar_bancos(
        &annexes,
        &annex_types,
        &bank_accounts,
        &mut updated_annexes,
    )?;
    write_dataset(output_dir, bank_accounts_data, &updated_annexes)
}

fn write_dataset(
    output_dir: &Path,
    bank_accounts: &[u8],
    annexes: &[u8],
) -> Result<(), Box<dyn Error>> {
    super::salida::write_new_directory(
        output_dir,
        [
            ("bank-accounts.csv", bank_accounts),
            ("annexes.csv", annexes),
        ],
    )
}
