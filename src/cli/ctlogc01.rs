use crate::contabilidad;
use std::{error::Error, io, path::Path};

pub(super) fn ejecutar(args: &[std::ffi::OsString]) -> Option<Result<(), Box<dyn Error>>> {
    if args.get(1).is_none_or(|command| command != "ctlogc01") {
        return None;
    }

    let result = if args.len() == 7 && args[2] == "consultar" {
        contabilidad::ctlogc01::consultar(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            io::stdout().lock(),
        )
    } else {
        Err(super::usage_error(USAGE))
    };
    Some(result)
}

pub(super) const USAGE: &str =
    "usage: contable ctlogc01 consultar DELETION_LOG.csv MM SUBJOURNAL|- VOUCHER|-";
