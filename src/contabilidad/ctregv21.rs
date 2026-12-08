use std::{error::Error, io::Write, path::Path};

pub struct Selection<'a> {
    pub month: &'a str,
    pub currency: &'a str,
    pub order: &'a str,
    pub total_by_date: &'a str,
    pub company: &'a str,
    pub company_extended: &'a str,
    pub use_extended_company: &'a str,
}

pub fn emitir(
    register_path: &Path,
    selection: Selection<'_>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    crate::contabilidad::ctregv13::emitir(
        register_path,
        crate::contabilidad::ctregv13::Selection {
            month: selection.month,
            currency: selection.currency,
            order: selection.order,
            total_by_date: selection.total_by_date,
            subjournal_summary: "N",
            company: selection.company,
            company_extended: selection.company_extended,
            use_extended_company: selection.use_extended_company,
        },
        out,
    )
}
