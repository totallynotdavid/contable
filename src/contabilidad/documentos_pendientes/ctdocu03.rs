use super::ctdocu02;
use std::{error::Error, io::Write, path::Path};

#[derive(Clone, Copy)]
pub struct Selection<'a> {
    pub cutoff_date: &'a str,
    pub account_start: &'a str,
    pub account_end: &'a str,
    pub document_selection: ctdocu02::DocumentSelection,
    pub annex_type: &'a str,
    pub annex_start: &'a str,
    pub annex_end: &'a str,
}

pub fn emitir(
    states: &Path,
    journal: &Path,
    accounts: &Path,
    cost_centers: Option<&Path>,
    annexes: Option<&Path>,
    document_types: Option<&Path>,
    selection: Selection<'_>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    ctdocu02::emitir(
        states,
        journal,
        accounts,
        cost_centers,
        annexes,
        document_types,
        ctdocu02::Selection {
            report_code: "CTDOCU03",
            cutoff_date: selection.cutoff_date,
            account_start: selection.account_start,
            account_end: selection.account_end,
            document_selection: selection.document_selection,
            include_reference_annex: false,
            annex_type_filter: Some(selection.annex_type),
            annex_start: selection.annex_start,
            annex_end: selection.annex_end,
        },
        out,
    )
}
