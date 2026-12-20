use std::{error::Error, ffi::OsString, io, path::Path};

pub const USAGE: &str = "contable ctvari04 STATES JOURNAL YYYY-MM_START YYYY-MM_END SUBJOURNAL VOUCHER_START VOUCHER_END 1|2 [SUBJOURNALS|-]";

pub fn run(args: &[OsString]) -> Result<(), Box<dyn Error>> {
    if !args.get(1).is_some_and(|command| command == "ctvari04") || !matches!(args.len(), 10 | 11) {
        return Err(USAGE.into());
    }

    let subjournals = args
        .get(10)
        .map(Path::new)
        .filter(|path| *path != Path::new("-"));
    crate::contabilidad::comprobantes::reporte::emitir_por_rango_meses(
        Path::new(&args[2]),
        Path::new(&args[3]),
        subjournals,
        &args[4].to_string_lossy(),
        &args[5].to_string_lossy(),
        &args[6].to_string_lossy(),
        &args[7].to_string_lossy(),
        &args[8].to_string_lossy(),
        &args[9].to_string_lossy(),
        io::stdout().lock(),
    )
}
