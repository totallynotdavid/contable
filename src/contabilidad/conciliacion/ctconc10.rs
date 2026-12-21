use std::{error::Error, path::Path};

pub struct ImportInput<'a> {
    pub bank_accounts: &'a Path,
    pub document_types: &'a Path,
    pub statements: &'a Path,
    pub movements: &'a Path,
    pub bank: &'a str,
    pub statement: &'a str,
    pub source_account_number: &'a str,
    pub opening_balance: &'a str,
    pub source: &'a Path,
    pub column_map: Option<&'a Path>,
    pub statements_out: &'a Path,
    pub movements_out: &'a Path,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ItfMode {
    Consolidate,
    KeepSeparate,
}

pub fn importar(input: ImportInput<'_>, itf_mode: ItfMode) -> Result<(), Box<dyn Error>> {
    super::ctfoes02::importar(
        input.bank_accounts,
        input.document_types,
        input.statements,
        input.movements,
        input.bank,
        input.statement,
        input.source_account_number,
        input.opening_balance,
        input.source,
        input.column_map,
        input.statements_out,
        input.movements_out,
        itf_mode == ItfMode::Consolidate,
    )
}
