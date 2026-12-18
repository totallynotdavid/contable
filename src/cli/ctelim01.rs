use crate::contabilidad;
use std::{error::Error, ffi::OsString, io, path::Path};

pub(super) fn ejecutar(args: &[OsString]) -> Option<Result<(), Box<dyn Error>>> {
    if args.get(1).is_none_or(|command| command != "ctelim01") {
        return None;
    }

    let result = match args.get(2).and_then(|operation| operation.to_str()) {
        Some("previsualizar") if args.len() == 10 => {
            let year = args[5].to_string_lossy();
            let month = args[6].to_string_lossy();
            let status = args[7].to_string_lossy();
            let subjournal = args[8].to_string_lossy();
            let voucher = args[9].to_string_lossy();
            contabilidad::ctelim01::previsualizar(
                Path::new(&args[3]),
                Path::new(&args[4]),
                &year,
                &month,
                &status,
                &subjournal,
                &voucher,
                io::stdout().lock(),
            )
        }
        Some("eliminar") if args.len() == 13 => {
            let user = args[8].to_string_lossy();
            let deleted_on = args[9].to_string_lossy();
            contabilidad::ctelim01::eliminar(
                Path::new(&args[3]),
                Path::new(&args[4]),
                Path::new(&args[5]),
                Path::new(&args[6]),
                super::optional_path(args, 7),
                &user,
                &deleted_on,
                Path::new(&args[10]),
                Path::new(&args[11]),
                Path::new(&args[12]),
            )
        }
        _ => Err(super::usage_error(USAGE)),
    };
    Some(result)
}

pub(super) const USAGE: &str = "usage: contable ctelim01 previsualizar STATES JOURNAL YYYY MM todos|pendiente|finalizado SUBJOURNAL|- VOUCHER|- | eliminar PERIODS STATES JOURNAL SELECTION.csv DELETION_LOG.csv|- USER YYYY-MM-DD JOURNAL_OUT STATES_OUT LOG_OUT";
