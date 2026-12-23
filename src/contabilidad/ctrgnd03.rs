use std::{error::Error, io::Write, path::Path};

pub fn emitir(
    input_path: &Path,
    generation_month: &str,
    company_ruc: &str,
    output_dir: &Path,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    super::ctlibr82::emitir(input_path, generation_month, company_ruc, output_dir, out)
}
