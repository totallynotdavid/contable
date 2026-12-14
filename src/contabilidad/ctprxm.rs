use std::{error::Error, io::Write};

pub fn validar(out: impl Write) -> Result<(), Box<dyn Error>> {
    crate::sunat_consulta_cpe::validar_credenciales_api(out)
}
