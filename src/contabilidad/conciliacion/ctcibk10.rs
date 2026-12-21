use std::error::Error;

pub use super::ctfoes02::{CsvImportInput as ImportInput, CsvItfMode as ItfMode};

pub fn importar(input: ImportInput<'_>, itf_mode: ItfMode) -> Result<(), Box<dyn Error>> {
    super::ctfoes02::importar_csv(input, itf_mode)
}
