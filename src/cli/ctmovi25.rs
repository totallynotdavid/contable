use crate::contabilidad;
use std::{error::Error, ffi::OsString, io, path::Path};

pub(super) fn route(args: &mut Vec<OsString>) {
    if args.get(1).is_some_and(|command| command == "ctmovi25")
        && args.get(2).is_some_and(|operation| operation == "generar")
        && args.len() == 12
    {
        args.push(OsString::from("AMBAS"));
    }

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
    {
        return None;
    }

    let general_tables_index = args
        .iter()
        .position(|argument| argument == "--general-tables");
    let positional_end = general_tables_index.unwrap_or(args.len());
    let valid_arguments = match general_tables_index {
        Some(index) => (10..=13).contains(&index) && args.len() == index + 2,
        None => (10..=13).contains(&args.len()),
    };
    if !valid_arguments {
        return None;
    }
    let optional_path = |index| {
        (index < positional_end)
            .then(|| super::optional_path(args, index))
            .flatten()
    };

    Some(
        contabilidad::ctmovi25::reconstruir_saldos_con_tablas_generales(
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            Path::new(&args[6]),
            Path::new(&args[7]),
            &args[8].to_string_lossy(),
            Path::new(&args[9]),
            optional_path(10),
            optional_path(11),
            optional_path(12),
            general_tables_index.map(|index| Path::new(&args[index + 1])),
            io::stdout().lock(),
        ),
    )
}
