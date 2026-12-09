use super::comprobantes;
use std::{error::Error, io::Write, path::Path};

pub fn emitir(
    states: &Path,
    journal: &Path,
    year: &str,
    month: &str,
    search: Option<(&str, &str)>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    comprobantes::situacion(states, journal, year, month, search, out)
}
