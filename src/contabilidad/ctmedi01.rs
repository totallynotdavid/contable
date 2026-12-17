use super::cttabl01;
use std::{error::Error, ffi::OsString, io::Write, path::Path};

const TABLE_CODE: &str = "51";
pub const USAGE: &str = "contable ctmedi01 listar CTG.csv | consultar CTG.csv CODE | agregar CTG.csv ENTRY.csv | modificar CTG.csv CODE ENTRY.csv | eliminar CTG.csv CODE";

pub fn run(args: &[OsString]) -> Result<(), Box<dyn Error>> {
    let text = |index: usize| args[index].to_string_lossy();
    match args
        .get(2)
        .map(|value| value.to_string_lossy().into_owned())
        .as_deref()
    {
        Some("listar") if args.len() == 4 => listar(Path::new(&args[3]), std::io::stdout().lock()),
        Some("consultar") if args.len() == 5 => {
            consultar(Path::new(&args[3]), &text(4), std::io::stdout().lock())
        }
        Some("agregar") if args.len() == 5 => agregar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            std::io::stdout().lock(),
        ),
        Some("modificar") if args.len() == 6 => modificar(
            Path::new(&args[3]),
            &text(4),
            Path::new(&args[5]),
            std::io::stdout().lock(),
        ),
        Some("eliminar") if args.len() == 5 => {
            eliminar(Path::new(&args[3]), &text(4), std::io::stdout().lock())
        }
        _ => Err(USAGE.into()),
    }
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
