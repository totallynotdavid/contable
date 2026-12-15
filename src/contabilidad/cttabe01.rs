use super::{cabeceras_tablas_generales, tablas_generales};
use std::{
    error::Error,
    fs,
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};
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
    match fs::symlink_metadata(output_dir) {
        Ok(_) => {
            return Err(format!("output directory {} already exists", output_dir.display()).into());
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => return Err(error.into()),
    }

    let parent = output_dir
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let name = output_dir
        .file_name()
        .ok_or_else(|| format!("{} has no directory name", output_dir.display()))?;
    let nonce = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
    let staging = parent.join(format!(
        ".{}.stage-{}-{nonce}",
        name.to_string_lossy(),
        std::process::id()
    ));
    fs::create_dir(&staging)?;

    let result = (|| -> Result<(), Box<dyn Error>> {
        fs::write(staging.join("table-headers.csv"), headers)?;
        fs::write(staging.join("CTG.csv"), general_table)?;
        match fs::symlink_metadata(output_dir) {
            Ok(_) => {
                return Err(
                    format!("output directory {} already exists", output_dir.display()).into(),
                );
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(error.into()),
        }
        fs::rename(&staging, output_dir)?;
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_dir_all(&staging);
    }
    result
}
