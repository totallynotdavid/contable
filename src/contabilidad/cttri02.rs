use super::cttri01::compras;
use std::{error::Error, ffi::OsString, path::Path};

pub const USAGE: &str = "contable cttri02 plantilla YYYYMM PURCHASES.csv | aplicar YYYYMM PURCHASES.csv EDITS.csv CTTABL.csv";

pub fn run(args: &[OsString]) -> Result<(), Box<dyn Error>> {
    let text = |index: usize| args[index].to_string_lossy();
    match args
        .get(2)
        .map(|value| value.to_string_lossy().into_owned())
        .as_deref()
    {
        Some("plantilla") if args.len() == 5 => {
            compras::coeficiente_plantilla(&text(3), Path::new(&args[4]), std::io::stdout().lock())
        }
        Some("aplicar") if args.len() == 7 => compras::coeficiente_aplicar(
            &text(3),
            Path::new(&args[4]),
            Path::new(&args[5]),
            Path::new(&args[6]),
            std::io::stdout().lock(),
        ),
        _ => Err(USAGE.into()),
    }
}
