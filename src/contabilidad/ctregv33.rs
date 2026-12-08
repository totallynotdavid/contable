use std::{error::Error, io::Write, path::Path};

pub use crate::contabilidad::ctregv13::Selection;

pub fn emitir(
    register_path: &Path,
    selection: Selection<'_>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    crate::contabilidad::ctregv13::emitir(register_path, selection, out)
}
