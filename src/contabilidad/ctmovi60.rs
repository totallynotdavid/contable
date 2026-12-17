use crate::contabilidad::comprobantes::ctdocf;
use std::{error::Error, io::Write, path::Path};

pub fn plantilla(out: impl Write) -> Result<(), Box<dyn Error>> {
    ctdocf::plantilla(out)
}

pub fn listar(
    path: &Path,
    subjournal: Option<&str>,
    voucher: Option<&str>,
    detail_sequence: Option<&str>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    ctdocf::listar(path, subjournal, voucher, detail_sequence, out)
}

pub fn agregar(
    periods: &Path,
    states: &Path,
    journal: &Path,
    source: &Path,
    document_types: &Path,
    input: &Path,
    output: &Path,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    ctdocf::agregar(
        periods,
        states,
        journal,
        source,
        document_types,
        input,
        output,
        out,
    )
}

pub fn modificar(
    periods: &Path,
    states: &Path,
    journal: &Path,
    source: &Path,
    document_types: &Path,
    input: &Path,
    output: &Path,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    ctdocf::modificar(
        periods,
        states,
        journal,
        source,
        document_types,
        input,
        output,
        out,
    )
}

pub fn eliminar(
    periods: &Path,
    states: &Path,
    journal: &Path,
    source: &Path,
    subjournal: &str,
    voucher: &str,
    detail_sequence: &str,
    reference_sequence: &str,
    output: &Path,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    ctdocf::eliminar(
        periods,
        states,
        journal,
        source,
        subjournal,
        voucher,
        detail_sequence,
        reference_sequence,
        output,
        out,
    )
}
