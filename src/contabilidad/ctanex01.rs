use std::ffi::OsString;
use std::{error::Error, io::Write, path::Path};

pub fn route(args: &mut [OsString]) -> bool {
    if args.get(1).is_none_or(|command| command != "ctanex01") {
        return false;
    }
    if matches!(
        args.get(2).map(|command| command.to_string_lossy()),
        Some(command) if matches!(command.as_ref(), "plantilla-carga" | "importar-csv")
    ) {
        return false;
    }
    args[1] = OsString::from("anexos");
    true
}

pub fn plantilla_carga(out: impl Write) -> Result<(), Box<dyn Error>> {
    crate::contabilidad::anexos::plantilla_ctanex01_carga(out)
}

pub fn importar_carga(
    source: &Path,
    annexes: &Path,
    annex_types: &Path,
    general_tables: &Path,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    crate::contabilidad::anexos::importar_ctanex01_carga(
        source,
        annexes,
        annex_types,
        general_tables,
        out,
    )
}
