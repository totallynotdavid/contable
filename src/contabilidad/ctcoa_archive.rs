use std::{error::Error, ffi::OsString, io, io::Write, path::Path};

#[derive(Clone, Copy)]
pub enum Archive {
    Invoices,
    CreditNotes,
    Suppliers,
}

impl Archive {
    pub(crate) fn headers(self) -> &'static [&'static str] {
        match self {
            Self::Invoices => &[
                "X58NROREG",
                "X58IDENT",
                "X58PERIODO",
                "X58FECHA",
                "X58TIPO",
                "X58SERIE",
                "X58NUMERO",
                "X58BASE",
                "X58IGV",
                "X58CODIGO",
                "X58FLAGMON",
                "X58NORDEN",
                "X58TIPDOC",
                "X58SUBDIA",
                "X58COMPRO",
                "X58ESTADO",
            ],
            Self::CreditNotes => &[
                "X68NROREG",
                "X68IDENT",
                "X68PERIODO",
                "X68FECHA",
                "X68TIPO",
                "X68SERIE",
                "X68NUMERO",
                "X68BASE",
                "X68IGV",
                "X68CODIGO",
                "X68FLAGMON",
                "X68NORDEN",
                "X68TIPORI",
                "X68SERORI",
                "X68NUMORI",
                "X68FECORI",
                "X68ESTADO",
                "X68TIPDOC",
                "X68SUBDIA",
                "X68COMPRO",
            ],
            Self::Suppliers => &[
                "X61NROREG",
                "X61NRORUC",
                "X61CINTER",
                "X61NOMBRE",
                "X61ESTADO",
            ],
        }
    }

    fn id_column(self) -> &'static str {
        self.headers()[0]
    }

    fn name(self) -> &'static str {
        match self {
            Self::Invoices => "CTCOA02 X58CPCOA",
            Self::CreditNotes => "CTCOA03 X68CPCOA",
            Self::Suppliers => "CTCOA06 X61COAPR",
        }
    }

    fn usage(self) -> String {
        let command = match self {
            Self::Invoices => "ctcoa02",
            Self::CreditNotes => "ctcoa03",
            Self::Suppliers => "ctcoa06",
        };
        format!(
            "contable {command} inicializar | importar ARCHIVE.csv | listar ARCHIVE.csv [QUERY] | consultar ARCHIVE.csv RECORD | agregar ARCHIVE.csv ENTRY.csv | modificar ARCHIVE.csv RECORD ENTRY.csv | eliminar ARCHIVE.csv RECORD"
        )
    }
}

struct Table {
    rows: Vec<Vec<String>>,
    last_id: u64,
}

pub(crate) fn active_rows(
    archive: Archive,
    path: &Path,
) -> Result<Vec<Vec<String>>, Box<dyn Error>> {
    Ok(leer(archive, path)?.rows)
}

pub fn inicializar(archive: Archive, out: impl Write) -> Result<(), Box<dyn Error>> {
    escribir(archive, &[], out)
}

pub fn ejecutar(archive: Archive, args: &[OsString]) -> Result<(), Box<dyn Error>> {
    let text = |index: usize| args[index].to_string_lossy();
    let command = args.get(2).map(|value| value.to_string_lossy());
    match (command.as_deref(), args.len()) {
        (Some("inicializar"), 3) => inicializar(archive, io::stdout().lock()),
        (Some("importar"), 4) => importar(archive, Path::new(&args[3]), io::stdout().lock()),
        (Some("listar"), 4) => listar(archive, Path::new(&args[3]), None, io::stdout().lock()),
        (Some("listar"), 5) => listar(
            archive,
            Path::new(&args[3]),
            Some(&text(4)),
            io::stdout().lock(),
        ),
        (Some("consultar"), 5) => {
            consultar(archive, Path::new(&args[3]), &text(4), io::stdout().lock())
        }
        (Some("agregar"), 5) => agregar(
            archive,
            Path::new(&args[3]),
            Path::new(&args[4]),
            io::stdout().lock(),
        ),
        (Some("modificar"), 6) => modificar(
            archive,
            Path::new(&args[3]),
            &text(4),
            Path::new(&args[5]),
            io::stdout().lock(),
        ),
        (Some("eliminar"), 5) => {
            eliminar(archive, Path::new(&args[3]), &text(4), io::stdout().lock())
        }
        _ => Err(archive.usage().into()),
    }
}

pub fn listar(
    archive: Archive,
    path: &Path,
    query: Option<&str>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let table = leer(archive, path)?;
    let rows = match query {
        Some(query) => {
            let query = query.trim().to_lowercase();
            if query.is_empty() {
                return Err("search query must not be empty".into());
            }
            table
                .rows
                .into_iter()
                .filter(|row| {
                    row.iter()
                        .any(|value| value.to_lowercase().contains(&query))
                })
                .collect()
        }
        None => table.rows,
    };
    escribir(archive, &rows, out)
}

pub fn consultar(
    archive: Archive,
    path: &Path,
    id: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let id = validar_id(id)?;
    let table = leer(archive, path)?;
    let row = table
        .rows
        .iter()
        .find(|row| row[0] == id)
        .ok_or("COA archive record not found")?;
    escribir(archive, std::slice::from_ref(row), out)
}

pub fn agregar(
    archive: Archive,
    path: &Path,
    entry_path: &Path,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut table = leer(archive, path)?;
    let mut row = leer_entrada(archive, entry_path)?;
    if !row[0].is_empty() && row[0] != "-" {
        return Err(format!("{} is assigned by CTCOA", archive.id_column()).into());
    }
    let next = table
        .last_id
        .checked_add(1)
        .ok_or("COA record number overflow")?;
    row[0] = next.to_string();
    validar_fila(archive, &row)?;
    validar_ruc_unico(archive, &table.rows, &row)?;
    table.rows.push(row);
    escribir(archive, &table.rows, out)
}

pub fn modificar(
    archive: Archive,
    path: &Path,
    id: &str,
    entry_path: &Path,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let id = validar_id(id)?;
    let mut table = leer(archive, path)?;
    let mut row = leer_entrada(archive, entry_path)?;
    let index = table
        .rows
        .iter()
        .position(|candidate| candidate[0] == id)
        .ok_or("COA archive record not found")?;
    if !row[0].is_empty() && row[0] != "-" && row[0] != id {
        return Err(format!("{} cannot be changed", archive.id_column()).into());
    }
    row[0] = id;
    validar_fila(archive, &row)?;
    table.rows[index] = row;
    escribir(archive, &table.rows, out)
}

pub fn eliminar(
    archive: Archive,
    path: &Path,
    id: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let id = validar_id(id)?;
    let mut table = leer(archive, path)?;
    let Some(index) = table.rows.iter().position(|row| row[0] == id) else {
        return Err("COA archive record not found".into());
    };
    table.rows.remove(index);
    escribir(archive, &table.rows, out)
}

fn leer(archive: Archive, path: &Path) -> Result<Table, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let expected = archive.headers();
    let has_deleted = headers
        .iter()
        .eq(expected.iter().copied().chain(["_deleted"]));
    if !headers.iter().eq(expected.iter().copied()) && !has_deleted {
        return Err(format!(
            "{} columns must be {} or {} with _deleted",
            archive.name(),
            expected.join(","),
            expected.join(",")
        )
        .into());
    }

    let mut rows = Vec::new();
    let mut ids = std::collections::HashSet::new();
    let mut last_id = 0;
    for (index, record) in reader.records().enumerate() {
        let record = record?;
        let mut row: Vec<String> = record
            .iter()
            .take(expected.len())
            .map(str::to_owned)
            .collect();
        if row.len() != expected.len() {
            return Err(format!("row {} has the wrong number of columns", index + 2).into());
        }
        let id = row[0].parse::<u64>().map_err(|_| {
            format!(
                "row {}: {} must be a positive integer",
                index + 2,
                expected[0]
            )
        })?;
        if id == 0 {
            return Err(format!(
                "row {}: {} must be a positive integer",
                index + 2,
                expected[0]
            )
            .into());
        }
        last_id = last_id.max(id);
        row[0] = id.to_string();
        if has_deleted && record.get(expected.len()) == Some("true") {
            continue;
        }
        if !ids.insert(id) {
            return Err(format!("row {}: duplicate {}", index + 2, expected[0]).into());
        }
        validar_fila(archive, &row).map_err(|error| format!("row {}: {error}", index + 2))?;
        rows.push(row);
    }
    Ok(Table { rows, last_id })
}

fn leer_entrada(archive: Archive, path: &Path) -> Result<Vec<String>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    if reader
        .headers()?
        .iter()
        .ne(archive.headers().iter().copied())
    {
        return Err(format!("entry CSV columns must be {}", archive.headers().join(",")).into());
    }
    let mut records = reader.records();
    let record = records
        .next()
        .ok_or("entry CSV must contain exactly one row")??;
    if records.next().is_some() {
        return Err("entry CSV must contain exactly one row".into());
    }
    let row: Vec<String> = record.iter().map(str::to_owned).collect();
    validar_fila(archive, &row)?;
    Ok(row)
}

fn validar_fila(archive: Archive, row: &[String]) -> Result<(), Box<dyn Error>> {
    let headers = archive.headers();
    if row.len() != headers.len() {
        return Err(format!("row must have {} columns", headers.len()).into());
    }
    for (header, value) in headers.iter().zip(row) {
        let width = match *header {
            "X58NROREG" | "X68NROREG" | "X61NROREG" => 15,
            "X58IDENT" | "X68IDENT" => 15,
            "X58FLAGMON" | "X68FLAGMON" | "X58ESTADO" | "X68ESTADO" => 1,
            "X58PERIODO" | "X68PERIODO" | "X58NORDEN" | "X68NORDEN" => 6,
            "X58FECHA" | "X68FECHA" | "X68FECORI" => 8,
            "X58TIPO" | "X68TIPO" | "X58TIPDOC" | "X68TIPDOC" | "X68TIPORI" => 2,
            "X58SERIE" | "X68SERIE" | "X68SERORI" | "X58SUBDIA" | "X68SUBDIA" => 4,
            "X58NUMERO" | "X68NUMERO" => 20,
            "X68NUMORI" => 15,
            "X58BASE" | "X68BASE" | "X58IGV" | "X68IGV" => 15,
            "X58CODIGO" | "X68CODIGO" => 3,
            "X58COMPRO" | "X68COMPRO" => 6,
            "X61NRORUC" => 11,
            "X61CINTER" => 15,
            "X61NOMBRE" => 40,
            "X61ESTADO" => 1,
            _ => 0,
        };
        if value.chars().count() > width {
            return Err(format!("{header} exceeds {width} characters").into());
        }
        if value.contains(['\r', '\n']) {
            return Err(format!("{header} must not contain line breaks").into());
        }
    }
    for header in ["X58BASE", "X58IGV", "X68BASE", "X68IGV"] {
        if let Some(value) = headers
            .iter()
            .position(|candidate| *candidate == header)
            .map(|index| &row[index])
        {
            if !value.is_empty() && !decimal_two_places(value) {
                return Err(format!("{header} must be a decimal with at most 2 places").into());
            }
        }
    }
    Ok(())
}

fn validar_ruc_unico(
    archive: Archive,
    rows: &[Vec<String>],
    row: &[String],
) -> Result<(), Box<dyn Error>> {
    if matches!(archive, Archive::Suppliers)
        && !row[1].is_empty()
        && rows.iter().any(|existing| existing[1] == row[1])
    {
        return Err("X61NRORUC already exists".into());
    }
    Ok(())
}

fn decimal_two_places(value: &str) -> bool {
    let value = value.strip_prefix('-').unwrap_or(value);
    let (whole, fraction) = value.split_once('.').unwrap_or((value, ""));
    !whole.is_empty()
        && whole.bytes().all(|byte| byte.is_ascii_digit())
        && fraction.len() <= 2
        && fraction.bytes().all(|byte| byte.is_ascii_digit())
}

fn validar_id(id: &str) -> Result<String, Box<dyn Error>> {
    let value = id
        .parse::<u64>()
        .ok()
        .filter(|value| *value > 0)
        .ok_or("record number must be a positive integer")?;
    Ok(value.to_string())
}

fn escribir(archive: Archive, rows: &[Vec<String>], out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(archive.headers())?;
    for row in rows {
        writer.write_record(row)?;
    }
    writer.flush()?;
    Ok(())
}

pub fn importar(archive: Archive, source: &Path, out: impl Write) -> Result<(), Box<dyn Error>> {
    let table = leer(archive, source)?;
    escribir(archive, &table.rows, out)
}
