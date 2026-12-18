use std::{error::Error, io::Write, path::Path};

pub fn listar(periods: &Path, out: impl Write) -> Result<(), Box<dyn Error>> {
    super::periodos::listar(periods, out)
}

pub fn consultar(periods: &Path, month: &str, out: impl Write) -> Result<(), Box<dyn Error>> {
    super::periodos::consultar(periods, month, out)
}
