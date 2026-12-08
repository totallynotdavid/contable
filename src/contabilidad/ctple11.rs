use std::{error::Error, io::Write, path::Path};

pub fn emitir(
    report: &Path,
    movement_map: &Path,
    general_tables: &Path,
    ruc: &str,
    currency: &str,
    output_dir: &Path,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    super::ctplecaja::emitir_11(
        report,
        movement_map,
        general_tables,
        ruc,
        currency,
        output_dir,
        out,
    )
}
