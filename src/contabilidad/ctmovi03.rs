use std::{error::Error, ffi::OsString, io::Write, path::Path};

mod exportar_adjuntos;

pub fn route(args: &mut [OsString]) -> bool {
    super::comprobantes::route_legacy_entry(args, "ctmovi03", "convertir-detalle")
}

pub fn exportar_adjuntos(
    tipo: &str,
    seleccion: &Path,
    tablas: &Path,
    salida: &Path,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    exportar_adjuntos::exportar(tipo, seleccion, tablas, salida, out)
}
