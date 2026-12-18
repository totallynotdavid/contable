use crate::contabilidad::ctgyp10;
use std::{error::Error, io, path::Path};

pub const USAGE: &str = "contable ctgyp11 movimientos CTCOST.csv END_YYYYMM MN|US LINE_CODE";

pub fn run(args: &[std::ffi::OsString]) -> Result<(), Box<dyn Error>> {
    if args.len() != 7
        || args.get(1).is_none_or(|value| value != "ctgyp11")
        || args.get(2).is_none_or(|value| value != "movimientos")
    {
        return Err(USAGE.into());
    }

    let final_period = args[4].to_string_lossy();
    let year = final_period
        .get(..4)
        .filter(|_| final_period.len() == 6)
        .ok_or("end period must use YYYYMM")?;
    let initial_period = format!("{year}01");

    ctgyp10::emitir_rango(
        Path::new(&args[3]),
        &initial_period,
        &final_period,
        &args[5].to_string_lossy(),
        &args[6].to_string_lossy(),
        io::stdout().lock(),
    )
}
