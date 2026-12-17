use super::{cabeceras_tablas_generales, tablas_generales};
use std::{error::Error, fs, path::Path};
use time::OffsetDateTime;

pub use super::cabeceras_tablas_generales::{consultar, importar, modificar_descripcion};

pub fn crear(
    headers_path: &Path,
    general_table_path: &Path,
    table_code: &str,
    table_name: &str,
    key_length: &str,
    table_type: &str,
    detailed_description: &str,
    output_dir: &Path,
) -> Result<(), Box<dyn Error>> {
    if fs::canonicalize(headers_path)? == fs::canonicalize(general_table_path)? {
        return Err("CTTABE headers and CTG rows must be separate files".into());
    }
    let headers = fs::read(headers_path)?;
    let general_table = fs::read(general_table_path)?;
    let now = OffsetDateTime::now_local()?;
    let audit_date = now.date().to_string();
    let time = now.time();
    let audit_time = format!(
        "{:02}:{:02}:{:02}",
        time.hour(),
        time.minute(),
        time.second()
    );

    let updated_headers = cabeceras_tablas_generales::agregar_tabla(
        &headers,
        table_code,
        key_length,
        table_type,
        detailed_description,
        &audit_date,
        &audit_time,
    )?;
    let updated_general_table = tablas_generales::agregar_definicion_table00(
        &general_table,
        table_code,
        table_name,
        &audit_date,
        &audit_time,
    )?;
    write_dataset(output_dir, &updated_headers, &updated_general_table)
}

pub fn eliminar(
    headers_path: &Path,
    general_table_path: &Path,
    table_code: &str,
    output_dir: &Path,
) -> Result<(), Box<dyn Error>> {
    if fs::canonicalize(headers_path)? == fs::canonicalize(general_table_path)? {
        return Err("CTTABE headers and CTG rows must be separate files".into());
    }
    let headers = fs::read(headers_path)?;
    let general_table = fs::read(general_table_path)?;
    let updated_headers = cabeceras_tablas_generales::eliminar_tabla(&headers, table_code)?;
    let updated_general_table =
        tablas_generales::eliminar_definicion_table00(&general_table, table_code)?;
    write_dataset(output_dir, &updated_headers, &updated_general_table)
}

fn write_dataset(
    output_dir: &Path,
    headers: &[u8],
    general_table: &[u8],
) -> Result<(), Box<dyn Error>> {
    super::salida::write_new_directory(
        output_dir,
        [("table-headers.csv", headers), ("CTG.csv", general_table)],
    )
}
