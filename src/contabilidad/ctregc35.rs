use crate::contabilidad::ctregc23;
use std::{error::Error, io::Write, path::Path};

pub fn emitir(
    archive_path: &Path,
    month: &str,
    currency: &str,
    order: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    if !matches!(order, "1" | "2" | "3" | "4" | "5") {
        return Err("order must be 1, 2, 3, 4, or 5".into());
    }
    ctregc23::emitir(archive_path, month, currency, order, out)
}
