use super::{estado, proceso};
use std::{error::Error, io::Write, path::Path};

pub fn comparar(
    bank_accounts: &Path,
    document_types: &Path,
    statements: &Path,
    statement_movements: &Path,
    accounting_movements: &Path,
    bank: &str,
    statement: &str,
    manual_pairs: Option<&Path>,
    history: Option<&Path>,
    initial_entries: Option<&Path>,
    date_mode: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    proceso::comparar(
        bank_accounts,
        document_types,
        statements,
        statement_movements,
        accounting_movements,
        bank,
        statement,
        manual_pairs,
        history,
        initial_entries,
        date_mode,
        out,
    )
}

pub fn definitivo(
    bank_accounts: &Path,
    document_types: &Path,
    statements: &Path,
    statement_movements: &Path,
    accounting_movements: &Path,
    bank: &str,
    statement: &str,
    manual_pairs: Option<&Path>,
    history: &Path,
    initial_entries: Option<&Path>,
    date_mode: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    estado::definitivo(
        bank_accounts,
        document_types,
        statements,
        statement_movements,
        accounting_movements,
        bank,
        statement,
        manual_pairs,
        history,
        initial_entries,
        date_mode,
        out,
    )
}
