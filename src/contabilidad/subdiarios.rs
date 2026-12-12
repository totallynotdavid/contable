use crate::vouchers::{column, deleted};
use std::{
    collections::{BTreeMap, HashSet},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

const HEADERS: [&str; 2] = ["code", "name"];
const RESERVED: [&str; 6] = ["00", "11", "92", "55", "56", "99"];

pub(crate) fn is_system_code(code: &str) -> bool {
    RESERVED.contains(&code)
}
const MAX_NAME_CHARS: usize = 60;

type Subjournals = BTreeMap<String, String>;

pub(crate) fn validar_codigo(code: &str) -> Result<(), Box<dyn Error>> {
    if code.is_empty() || code.len() > 4 || !code.bytes().all(|byte| byte.is_ascii_alphanumeric()) {
        return Err("subjournal code must contain one to four letters or digits".into());
    }
    Ok(())
}

pub(crate) fn validar_codigo_importacion(code: &str) -> Result<(), Box<dyn Error>> {
    if !(2..=4).contains(&code.len()) {
        return Err("subjournal code must contain two to four letters or digits".into());
    }
    validar_codigo(code)
}

fn validate(code: &str, name: &str) -> Result<(), Box<dyn Error>> {
    validar_codigo(code)?;
    if name.trim().is_empty() {
        return Err("subjournal name is required".into());
    }
    if name.chars().count() > MAX_NAME_CHARS {
        return Err("subjournal name must contain at most 60 characters".into());
    }
    Ok(())
}

fn load(data: &[u8]) -> Result<Subjournals, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    if reader.headers()?.iter().ne(HEADERS) {
        return Err("subjournal CSV columns must be code,name".into());
    }
    let mut subjournals = Subjournals::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        if row.len() != HEADERS.len() {
            return Err(format!("row {}: expected two subjournal fields", index + 2).into());
        }
        let code = row[0].to_owned();
        let name = row[1].to_owned();
        validate(&code, &name).map_err(|error| format!("row {}: {error}", index + 2))?;
        if subjournals.insert(code.clone(), name).is_some() {
            return Err(format!("duplicate subjournal {code}").into());
        }
    }
    Ok(subjournals)
}

pub(crate) fn load_names(path: &Path) -> Result<BTreeMap<String, String>, Box<dyn Error>> {
    load(&fs::read(path)?)
}

fn write(subjournals: Subjournals, out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(HEADERS)?;
    for (code, name) in subjournals {
        writer.write_record([code, name])?;
    }
    writer.flush()?;
    Ok(())
}

pub fn crear(out: impl Write) -> Result<(), Box<dyn Error>> {
    write(Subjournals::new(), out)
}

fn reserved(code: &str) -> Result<(), Box<dyn Error>> {
    if RESERVED.contains(&code) {
        return Err(format!("subjournal {code} is reserved by the system").into());
    }
    Ok(())
}

pub(crate) fn codigos_validos(data: &[u8]) -> Result<HashSet<String>, Box<dyn Error>> {
    let mut codes: HashSet<String> = load(data)?.into_keys().collect();
    codes.extend(RESERVED.iter().map(|code| (*code).to_owned()));
    Ok(codes)
}

pub fn importar(path: &Path, out: impl Write) -> Result<(), Box<dyn Error>> {
    importar_tabla(path, "02", out)
}

pub fn importar_bancos(path: &Path, out: impl Write) -> Result<(), Box<dyn Error>> {
    importar_tabla(path, "42", out)
}

fn importar_tabla(path: &Path, table_code: &str, out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let mut seen_headers = HashSet::new();
    if headers
        .iter()
        .any(|header| header.is_empty() || !seen_headers.insert(header))
    {
        return Err("empty or duplicate legacy column".into());
    }
    let is_deleted = column(&headers, "_deleted")?;
    let table = column(&headers, "TCOD")?;
    let code_column = column(&headers, "TCLAVE")?;
    let description = column(&headers, "TDESCRI")?;
    let mut subjournals = Subjournals::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let row_number = index + 2;
        if row.len() != headers.len() {
            return Err(format!("row {row_number}: wrong number of table fields").into());
        }
        if deleted(&row[is_deleted])? || row.get(table) != Some(table_code) {
            continue;
        }
        let code = row[code_column].trim_end();
        let name = row[description].trim_end();
        validate(code, name).map_err(|error| format!("row {row_number}: {error}"))?;
        if subjournals
            .insert(code.to_owned(), name.to_owned())
            .is_some()
        {
            return Err(format!("row {row_number}: duplicate subjournal {code}").into());
        }
    }
    write(subjournals, out)
}

pub fn listar(path: &Path, query: &str, out: impl Write) -> Result<(), Box<dyn Error>> {
    let subjournals = load(&fs::read(path)?)?;
    let query = query.to_lowercase();
    let filtered = subjournals.into_iter().filter(|(code, name)| {
        query.is_empty()
            || code.to_lowercase().contains(&query)
            || name.to_lowercase().contains(&query)
    });
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(HEADERS)?;
    for (code, name) in filtered {
        writer.write_record([code, name])?;
    }
    writer.flush()?;
    Ok(())
}

pub fn agregar(path: &Path, code: &str, name: &str, out: impl Write) -> Result<(), Box<dyn Error>> {
    validate(code, name)?;
    reserved(code)?;
    let mut subjournals = load(&fs::read(path)?)?;
    if subjournals.contains_key(code) {
        return Err(format!("duplicate subjournal {code}").into());
    }
    subjournals.insert(code.to_owned(), name.to_owned());
    write(subjournals, out)
}

pub fn modificar(
    path: &Path,
    code: &str,
    name: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate(code, name)?;
    reserved(code)?;
    let mut subjournals = load(&fs::read(path)?)?;
    let current = subjournals.get_mut(code).ok_or("unknown subjournal")?;
    *current = name.to_owned();
    write(subjournals, out)
}

pub fn eliminar(
    path: &Path,
    journal: &Path,
    numbering: &Path,
    code: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validar_codigo(code)?;
    reserved(code)?;
    let mut subjournals = load(&fs::read(path)?)?;
    if !subjournals.contains_key(code) {
        return Err("unknown subjournal".into());
    }
    if references_subjournal(journal, code)? {
        return Err(format!("subjournal {code} is used by the journal").into());
    }
    if references_subjournal(numbering, code)? {
        return Err(format!("subjournal {code} is used by voucher numbering").into());
    }
    subjournals.remove(code);
    write(subjournals, out)
}

fn references_subjournal(path: &Path, code: &str) -> Result<bool, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let index = column(&headers, "subjournal")?;
    for row in reader.records() {
        if row?.get(index) == Some(code) {
            return Ok(true);
        }
    }
    Ok(false)
}

pub(crate) fn validar_comprobante(data: &[u8], voucher: &[u8]) -> Result<(), Box<dyn Error>> {
    let subjournals = codigos_validos(data)?;
    let mut reader = csv::Reader::from_reader(voucher);
    let headers = reader.headers()?.clone();
    let subjournal = column(&headers, "subjournal")?;
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let code = &row[subjournal];
        if !subjournals.contains(code) {
            return Err(format!("row {}: unknown subjournal {code}", index + 2).into());
        }
    }
    Ok(())
}
