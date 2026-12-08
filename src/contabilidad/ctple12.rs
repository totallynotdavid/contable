use std::{error::Error, io::Write, path::Path};

pub fn emitir(
    report: &Path,
    movement_map: &Path,
    general_tables: &Path,
    ruc: &str,
    output_dir: &Path,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    super::ctplecaja::emitir_12(report, movement_map, general_tables, ruc, output_dir, out)
}
