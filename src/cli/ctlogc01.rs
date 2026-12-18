use crate::contabilidad;
use std::{error::Error, io, path::Path};

pub(super) fn ejecutar(args: &[std::ffi::OsString]) -> Option<Result<(), Box<dyn Error>>> {
    if args.get(1).is_none_or(|command| command != "ctlogc01") {
        return None;
    }

    let result = if args.len() == 7 {
        let month = args[4].to_string_lossy();
        let subjournal = args[5].to_string_lossy();
        let voucher = args[6].to_string_lossy();
        match args[2].to_str() {
            Some("consultar") => contabilidad::ctlogc01::consultar(
                Path::new(&args[3]),
                &month,
                &subjournal,
                &voucher,
                io::stdout().lock(),
            ),
            Some("auditoria") => contabilidad::ctlogc01::consultar_auditoria(
                Path::new(&args[3]),
                &month,
                &subjournal,
                &voucher,
                io::stdout().lock(),
            ),
            _ => Err(super::usage_error(USAGE)),
        }
    } else {
        Err(super::usage_error(USAGE))
    };
    Some(result)
}

pub(super) const USAGE: &str = "usage: contable ctlogc01 consultar LEGACY_LOG.csv MM SUBJOURNAL|- VOUCHER|- | auditoria CTELIM_AUDIT.csv MM SUBJOURNAL|- VOUCHER|-";
