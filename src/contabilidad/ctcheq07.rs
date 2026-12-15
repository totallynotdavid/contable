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
