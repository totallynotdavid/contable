use crate::contabilidad;
use std::{error::Error, ffi::OsString, io, path::Path};

pub(super) const USAGE: &str = "contable ctmovi60c listar CTDOCF.csv [SUBJOURNAL|- [VOUCHER|- [DETAIL|-]]] | consultar CTDOCF.csv SUBJOURNAL VOUCHER DETAIL REFERENCE";

pub(super) fn matches(args: &[OsString]) -> bool {
    args.get(1).is_some_and(|command| command == "ctmovi60c")
}

pub(super) fn run(args: &[OsString]) -> Result<(), Box<dyn Error>> {
    let operation = args.get(2).and_then(|value| value.to_str());
    match (operation, args.len()) {
        (Some("listar"), 4..=7) => contabilidad::ctmovi60c::listar(
            Path::new(&args[3]),
            args.get(4).and_then(|value| value.to_str()),
            args.get(5).and_then(|value| value.to_str()),
            args.get(6).and_then(|value| value.to_str()),
            io::stdout().lock(),
        ),
        (Some("consultar"), 8) => contabilidad::ctmovi60c::consultar(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            &args[7].to_string_lossy(),
            io::stdout().lock(),
        ),
        _ => Err(USAGE.into()),
    }
}
