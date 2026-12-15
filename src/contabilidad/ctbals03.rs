use super::plan_cuentas_sunat;
use std::{error::Error, ffi::OsString, io::Write, path::Path};

const USAGE: &str = "usage: contable ctbals03 inicializar | asignar COMPANY_ACCOUNTS SUNAT_ACCOUNTS ASSIGNMENTS COMPANY_CODE SUNAT_CODE | listar COMPANY_ACCOUNTS SUNAT_ACCOUNTS ASSIGNMENTS | eliminar ASSIGNMENTS COMPANY_CODE";

pub fn run(args: &[OsString], out: impl Write) -> Result<(), Box<dyn Error>> {
    let command = args.first().ok_or(USAGE)?.to_str().ok_or(USAGE)?;
    match command {
        "inicializar" if args.len() == 1 => plan_cuentas_sunat::inicializar_asignaciones(out),
        "asignar" if args.len() == 6 => plan_cuentas_sunat::asignar(
            Path::new(&args[1]),
            Path::new(&args[2]),
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            &args[5].to_string_lossy(),
            out,
        ),
        "listar" if args.len() == 4 => plan_cuentas_sunat::listar_asignaciones(
            Path::new(&args[1]),
            Path::new(&args[2]),
            Path::new(&args[3]),
            out,
        ),
        "eliminar" if args.len() == 3 => {
            plan_cuentas_sunat::desasignar(Path::new(&args[1]), &args[2].to_string_lossy(), out)
        }
        _ => Err(USAGE.into()),
    }
}
