use crate::contabilidad::comprobantes::ctdocf;
use std::{error::Error, io::Write, path::Path};

pub fn listar(
    path: &Path,
    subjournal: Option<&str>,
    voucher: Option<&str>,
    detail_sequence: Option<&str>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    ctdocf::listar(path, subjournal, voucher, detail_sequence, out)
}

pub fn consultar(
    path: &Path,
    subjournal: &str,
    voucher: &str,
    detail_sequence: &str,
    reference_sequence: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    ctdocf::consultar(
        path,
        subjournal,
        voucher,
        detail_sequence,
        reference_sequence,
        out,
    )
}
