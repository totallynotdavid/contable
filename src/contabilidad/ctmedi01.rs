use super::cttabl01;
use std::{error::Error, ffi::OsString, io::Write, path::Path};

const TABLE_CODE: &str = "51";
pub const USAGE: &str = "contable ctmedi01 listar CTG.csv | consultar CTG.csv CODE | agregar CTG.csv ENTRY.csv | modificar CTG.csv CODE ENTRY.csv | eliminar CTG.csv CODE";

pub fn run(args: &[OsString]) -> Result<(), Box<dyn Error>> {
    cttabl01::run_fixed_table(args, TABLE_CODE, USAGE)
}

pub fn listar(path: &Path, out: impl Write) -> Result<(), Box<dyn Error>> {
    cttabl01::listar(path, TABLE_CODE, out)
}

pub fn consultar(path: &Path, code: &str, out: impl Write) -> Result<(), Box<dyn Error>> {
    cttabl01::consultar(path, TABLE_CODE, code, out)
}

pub fn agregar(path: &Path, entry_path: &Path, out: impl Write) -> Result<(), Box<dyn Error>> {
    cttabl01::agregar(path, TABLE_CODE, entry_path, out)
}

pub fn modificar(
    path: &Path,
    code: &str,
    entry_path: &Path,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    cttabl01::modificar(path, TABLE_CODE, code, entry_path, out)
}

pub fn eliminar(path: &Path, code: &str, out: impl Write) -> Result<(), Box<dyn Error>> {
    cttabl01::eliminar(path, TABLE_CODE, code, out)
}
