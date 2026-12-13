use crate::contabilidad::{comprobantes, ctrgnd01};
use std::{error::Error, io::Write, path::Path};

pub fn consultar_comprobante(
    records: &Path,
    journal: &Path,
    subjournal: &str,
    voucher: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    if !ctrgnd01::existe_comprobante(records, subjournal, voucher)? {
        return Err("non-domiciled purchase voucher not found".into());
    }
    comprobantes::consultar(journal, subjournal, voucher, out)
}
