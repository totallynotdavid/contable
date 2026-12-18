use super::plan_cuentas_sunat;
use std::{error::Error, ffi::OsString, io::Write, path::Path};

pub const USAGE: &str = "usage: contable ctbals01 previo PERIODS STATES JOURNAL COMPANY_ACCOUNTS RATES SUNAT_ACCOUNTS ASSIGNMENTS YYYY COST_CENTERS|- ANNEXES|- DOCUMENT_TYPES|-";

pub fn run(args: &[OsString], out: impl Write) -> Result<(), Box<dyn Error>> {
    let command = args.first().ok_or(USAGE)?.to_str().ok_or(USAGE)?;
    if command != "previo" || args.len() != 12 {
        return Err(USAGE.into());
    }

    plan_cuentas_sunat::previo::generar(
        Path::new(&args[1]),
        Path::new(&args[2]),
        Path::new(&args[3]),
        Path::new(&args[4]),
        Path::new(&args[5]),
        Path::new(&args[6]),
        Path::new(&args[7]),
        &args[8].to_string_lossy(),
        optional_path(&args[9]),
        optional_path(&args[10]),
        optional_path(&args[11]),
        out,
    )
}

fn optional_path(value: &OsString) -> Option<&Path> {
    if value.as_os_str() == "-" {
        None
    } else {
        Some(Path::new(value))
    }
}
