use super::asientos_fasb52;
use std::{error::Error, ffi::OsString};

pub const USAGE: &str = "contable ctcuen05 crear | importar CTG.csv | listar PARAMETERS.csv | consultar PARAMETERS.csv KEY | agregar PARAMETERS.csv KEY VALUE RATE_TYPE DESCRIPTION | modificar PARAMETERS.csv KEY VALUE RATE_TYPE DESCRIPTION | eliminar PARAMETERS.csv KEY";

pub fn run(args: &[OsString]) -> Result<(), Box<dyn Error>> {
    asientos_fasb52::run_configuration(args, USAGE)
}
