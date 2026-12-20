use crate::contabilidad;
use std::{error::Error, ffi::OsString, io, path::Path};

pub(super) fn route(args: &mut [OsString]) {
    if args.get(1).is_some_and(|command| command == "ctmovi25")
        && args.get(2).is_some_and(|operation| {
            matches!(
                operation.to_str(),
                Some(
                    "validar"
                        | "generar"
                        | "generar-por-moneda"
                        | "generar-registrar"
                        | "generar-registrar-por-moneda"
                )
            )
        })
    {
        args[1] = OsString::from("asientos-apertura");
    }
}

pub(super) fn ejecutar(args: &[OsString]) -> Option<Result<(), Box<dyn Error>>> {
    if args.get(1).is_none_or(|value| value != "ctmovi25")
        || args
            .get(2)
            .is_none_or(|value| value != "reconstruir-saldos")
        || !(10..=13).contains(&args.len())
    {
        return None;
    }

    Some(contabilidad::ctmovi25::reconstruir_saldos(
        Path::new(&args[3]),
        Path::new(&args[4]),
        Path::new(&args[5]),
        Path::new(&args[6]),
        Path::new(&args[7]),
        &args[8].to_string_lossy(),
        Path::new(&args[9]),
        super::optional_path(args, 10),
        super::optional_path(args, 11),
        super::optional_path(args, 12),
        io::stdout().lock(),
    ))
}
