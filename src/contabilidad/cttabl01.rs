use super::tablas_generales;
use crate::vouchers::{column, deleted};
use std::{error::Error, ffi::OsString, fs, io::Write, path::Path};

const USAGE: &str = "contable cttabl01 tablas CTG.csv | listar CTG.csv TABLE_CODE | consultar CTG.csv TABLE_CODE CODE | agregar CTG.csv TABLE_CODE ENTRY.csv | modificar CTG.csv TABLE_CODE CODE ENTRY.csv | eliminar CTG.csv TABLE_CODE CODE";

pub fn run(args: &[OsString]) -> Result<(), Box<dyn Error>> {
    let text = |index: usize| args[index].to_string_lossy();
    match args
        .get(2)
        .map(|value| value.to_string_lossy().into_owned())
        .as_deref()
    {
        Some("tablas") if args.len() == 4 => tablas_generales::listar_ordenado(
            Path::new(&args[3]),
            "00",
            "TCLAVE",
            std::io::stdout().lock(),
        ),
        Some("listar") if args.len() == 5 => {
            listar(Path::new(&args[3]), &text(4), std::io::stdout().lock())
        }
        Some("consultar") if args.len() == 6 => consultar(
            Path::new(&args[3]),
            &text(4),
            &text(5),
            std::io::stdout().lock(),
        ),
        Some("agregar") if args.len() == 6 => agregar(
            Path::new(&args[3]),
            &text(4),
            Path::new(&args[5]),
            std::io::stdout().lock(),
        ),
        Some("modificar") if args.len() == 7 => modificar(
            Path::new(&args[3]),
            &text(4),
            &text(5),
            Path::new(&args[6]),
            std::io::stdout().lock(),
        ),
        Some("eliminar") if args.len() == 6 => eliminar(
            Path::new(&args[3]),
            &text(4),
            &text(5),
            std::io::stdout().lock(),
        ),
        _ => Err(USAGE.into()),
    }
}

pub fn run_fixed_table(
    args: &[OsString],
    table_code: &str,
    usage: &str,
) -> Result<(), Box<dyn Error>> {
    let text = |index: usize| args[index].to_string_lossy();
    match args
        .get(2)
        .map(|value| value.to_string_lossy().into_owned())
        .as_deref()
    {
        Some("listar") if args.len() == 4 => {
            listar(Path::new(&args[3]), table_code, std::io::stdout().lock())
        }
        Some("consultar") if args.len() == 5 => consultar(
            Path::new(&args[3]),
            table_code,
            &text(4),
            std::io::stdout().lock(),
        ),
        Some("agregar") if args.len() == 5 => agregar(
            Path::new(&args[3]),
            table_code,
            Path::new(&args[4]),
            std::io::stdout().lock(),
        ),
        Some("modificar") if args.len() == 6 => modificar(
            Path::new(&args[3]),
            table_code,
            &text(4),
            Path::new(&args[5]),
            std::io::stdout().lock(),
        ),
        Some("eliminar") if args.len() == 5 => eliminar(
            Path::new(&args[3]),
            table_code,
            &text(4),
            std::io::stdout().lock(),
        ),
        _ => Err(usage.into()),
    }
}

pub fn listar(path: &Path, table_code: &str, out: impl Write) -> Result<(), Box<dyn Error>> {
    validate_table(path, table_code)?;
    tablas_generales::listar_ordenado(path, table_code, "TCLAVE", out)
}

pub fn consultar(
    path: &Path,
    table_code: &str,
    code: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate_table(path, table_code)?;
    tablas_generales::consultar(path, table_code, code, out)
}

pub fn agregar(
    path: &Path,
    table_code: &str,
    entry_path: &Path,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate_table(path, table_code)?;
    validate_entry(entry_path, table_code, None)?;
    tablas_generales::agregar(path, entry_path, out)
}

pub fn modificar(
    path: &Path,
    table_code: &str,
    code: &str,
    entry_path: &Path,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate_table(path, table_code)?;
    validate_entry(entry_path, table_code, Some(code))?;
    tablas_generales::modificar(path, table_code, code, entry_path, out)
}

pub fn eliminar(
    path: &Path,
    table_code: &str,
    code: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate_table(path, table_code)?;
    tablas_generales::eliminar(path, table_code, code, out)
}

fn validate_table(path: &Path, table_code: &str) -> Result<(), Box<dyn Error>> {
    let table_code = table_code.trim_end();
    if table_code.is_empty() || table_code.chars().count() > 12 {
        return Err("table code must contain 1 to 12 characters".into());
    }
    if table_code == "00" {
        return Ok(());
    }

    let data = fs::read(path)?;
    let mut reader = csv::Reader::from_reader(data.as_slice());
    let headers = reader.headers()?.clone();
    let table = column(&headers, "TCOD")?;
    let code = column(&headers, "TCLAVE")?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let mut found = false;
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        if row.len() != headers.len() {
            return Err(format!("row {} has the wrong number of columns", index + 2).into());
        }
        if let Some(deleted_index) = deleted_column {
            if deleted(&row[deleted_index])? {
                continue;
            }
        }
        if row[table].trim() == "00" && row[code].trim_end() == table_code {
            if found {
                return Err(format!("Table 00 has duplicate definition for {table_code}").into());
            }
            found = true;
        }
    }
    if !found {
        return Err(format!("table {table_code} is not defined in active Table 00 rows").into());
    }
    Ok(())
}

fn validate_entry(
    path: &Path,
    table_code: &str,
    expected_code: Option<&str>,
) -> Result<(), Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let table = column(&headers, "TCOD")?;
    let code = column(&headers, "TCLAVE")?;
    let name = column(&headers, "TDESCRI")?;
    let rows = reader.records().collect::<Result<Vec<_>, _>>()?;
    if rows.len() != 1 {
        return Err("entry CSV must contain exactly one Table General row".into());
    }
    let row = &rows[0];
    if row.len() != headers.len() {
        return Err("entry row has the wrong number of columns".into());
    }
    let row_table = row[table].trim();
    let row_code = row[code].trim_end();
    let row_name = row[name].trim_end();
    if row_table != table_code {
        return Err(format!("entry TCOD must be {table_code}").into());
    }
    if row_code.is_empty() || row_code.chars().count() > 12 {
        return Err("entry TCLAVE must contain 1 to 12 characters".into());
    }
    if row_name.trim().is_empty() || row_name.chars().count() > 60 {
        return Err("entry TDESCRI must contain 1 to 60 characters".into());
    }
    if expected_code.is_some_and(|expected| expected.trim_end() != row_code) {
        return Err("replacement entry must keep its Table General code".into());
    }
    Ok(())
}
