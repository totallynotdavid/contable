use std::{error::Error, io::Write, path::Path};

pub fn emitir(
    accounts_path: &Path,
    start: &str,
    end: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    super::plan_de_cuentas_reportes::emitir_cuentas(accounts_path, start, end, out)
}
