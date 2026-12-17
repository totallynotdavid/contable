use crate::contabilidad;
use std::{error::Error, ffi::OsString, io, path::Path};

pub(super) const USAGE: &str = "contable ctmovi60 plantilla | listar CTDOCF.csv [SUBJOURNAL|- [VOUCHER|- [DETAIL|-]]] | agregar PERIODS STATES JOURNAL CTDOCF.csv DOCUMENT_TYPES.csv INPUT.csv OUTPUT.csv | modificar PERIODS STATES JOURNAL CTDOCF.csv DOCUMENT_TYPES.csv INPUT.csv OUTPUT.csv | eliminar PERIODS STATES JOURNAL CTDOCF.csv SUBJOURNAL VOUCHER DETAIL REFERENCE OUTPUT.csv";

pub(super) fn matches(args: &[OsString]) -> bool {
    args.get(1).is_some_and(|command| command == "ctmovi60")
}

pub(super) fn run(args: &[OsString]) -> Result<(), Box<dyn Error>> {
    let operation = args.get(2).and_then(|value| value.to_str());
    match (operation, args.len()) {
        (Some("plantilla"), 3) => contabilidad::ctmovi60::plantilla(io::stdout().lock()),
        (Some("listar"), 4..=7) => contabilidad::ctmovi60::listar(
            Path::new(&args[3]),
            args.get(4).and_then(|value| value.to_str()),
            args.get(5).and_then(|value| value.to_str()),
            args.get(6).and_then(|value| value.to_str()),
            io::stdout().lock(),
        ),
        (Some("agregar"), 10) => contabilidad::ctmovi60::agregar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            Path::new(&args[6]),
            Path::new(&args[7]),
            Path::new(&args[8]),
            Path::new(&args[9]),
            io::stdout().lock(),
        ),
        (Some("modificar"), 10) => contabilidad::ctmovi60::modificar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            Path::new(&args[6]),
            Path::new(&args[7]),
            Path::new(&args[8]),
            Path::new(&args[9]),
            io::stdout().lock(),
        ),
        (Some("eliminar"), 12) => contabilidad::ctmovi60::eliminar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            Path::new(&args[6]),
            &args[7].to_string_lossy(),
            &args[8].to_string_lossy(),
            &args[9].to_string_lossy(),
            &args[10].to_string_lossy(),
            Path::new(&args[11]),
            io::stdout().lock(),
        ),
        _ => Err(USAGE.into()),
    }
}
