use std::{error::Error, ffi::OsString, io::Write, path::Path};

mod exportar_adjuntos;
mod sql;

#[derive(Clone, Copy)]
pub struct ConsultaSql<'a> {
    pub year: &'a str,
    pub month: &'a str,
    pub status: &'a str,
    pub document_type: Option<&'a str>,
    pub document_number_contains: Option<&'a str>,
}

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

pub fn consulta_sql(
    ctccomc: &Path,
    tablas: &Path,
    cpcarx: &Path,
    utfrec: &Path,
    selection: ConsultaSql<'_>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    sql::consultar(ctccomc, tablas, cpcarx, utfrec, selection, out)
}
