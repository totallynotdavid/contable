use crate::vouchers::{column, deleted};
use std::{
    collections::{BTreeMap, HashSet},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

const HEADERS: [&str; 5] = ["CTIPDOR", "CNOMDOR", "CCODSNT", "CUSUCRE", "DFECCRE"];

#[derive(Clone)]
struct ReferenceDocumentType {
    name: String,
    sunat_code: String,
    created_by: String,
    created_date: String,
}

type Catalog = BTreeMap<String, ReferenceDocumentType>;

fn source_columns(headers: &csv::StringRecord) -> Result<[usize; 5], Box<dyn Error>> {
    Ok([
        column(headers, "CTIPDOR")?,
        column(headers, "CNOMDOR")?,
        column(headers, "CCODSNT")?,
        column(headers, "CUSUCRE")?,
        column(headers, "DFECCRE")?,
    ])
}

fn validate_source_entry(
    code: &str,
    name: &str,
    sunat_code: &str,
    row_number: usize,
) -> Result<(), Box<dyn Error>> {
    if code.is_empty() || code.chars().count() > 2 {
        return Err(format!("row {row_number}: CTIPDOR must contain 1 or 2 characters").into());
    }
    if name.trim().is_empty() || name.chars().count() > 50 {
        return Err(format!("row {row_number}: CNOMDOR must contain 1 to 50 characters").into());
    }
    if sunat_code.chars().count() > 5 {
        return Err(format!("row {row_number}: CCODSNT exceeds its 5-character DBF field").into());
    }
    Ok(())
}

fn validate_entry(code: &str, name: &str, sunat_code: &str) -> Result<(), Box<dyn Error>> {
    if code.is_empty() || code.chars().count() > 2 {
        return Err("CTIPDOR must contain 1 or 2 characters".into());
    }
    if name.trim().is_empty() || name.chars().count() > 50 {
        return Err("CNOMDOR must contain 1 to 50 characters".into());
    }
    if sunat_code.chars().count() > 2 {
        return Err("CCODSNT must contain at most 2 characters on the maintenance form".into());
    }
    Ok(())
}

fn parse(data: &[u8]) -> Result<Catalog, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let mut unique_headers = HashSet::new();
    if headers
        .iter()
        .any(|header| header.is_empty() || !unique_headers.insert(header))
    {
        return Err("DCR CSV has an empty or duplicate column".into());
    }
    let columns = source_columns(&headers)?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let mut catalog = Catalog::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let row_number = index + 2;
        if row.len() != headers.len() {
            return Err(format!("row {row_number}: field count does not match DCR headers").into());
        }
        if let Some(deleted_column) = deleted_column
            && deleted(&row[deleted_column])?
        {
            continue;
        }
        let code = row[columns[0]].trim().to_owned();
        let name = row[columns[1]].trim_end().to_owned();
        let sunat_code = row[columns[2]].trim().to_owned();
        validate_source_entry(&code, &name, &sunat_code, row_number)?;
        let entry = ReferenceDocumentType {
            name,
            sunat_code,
            created_by: row[columns[3]].trim_end().to_owned(),
            created_date: row[columns[4]].trim_end().to_owned(),
        };
        if catalog.insert(code.clone(), entry).is_some() {
            return Err(format!("row {row_number}: duplicate CTIPDOR {code}").into());
        }
    }
    Ok(catalog)
}

fn write_catalog(catalog: &Catalog, mut out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(&mut out);
    writer.write_record(HEADERS)?;
    for (code, entry) in catalog {
        writer.write_record([
            code,
            &entry.name,
            &entry.sunat_code,
            &entry.created_by,
            &entry.created_date,
        ])?;
    }
    writer.flush()?;
    Ok(())
}

pub fn crear(out: impl Write) -> Result<(), Box<dyn Error>> {
    write_catalog(&Catalog::new(), out)
}

pub fn importar(path: &Path, out: impl Write) -> Result<(), Box<dyn Error>> {
    write_catalog(&parse(&fs::read(path)?)?, out)
}

pub fn agregar(
    path: &Path,
    code: &str,
    name: &str,
    sunat_code: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let code = code.trim();
    let name = name.trim();
    let sunat_code = if sunat_code == "-" {
        ""
    } else {
        sunat_code.trim()
    };
    validate_entry(code, name, sunat_code)?;
    let mut catalog = parse(&fs::read(path)?)?;
    if catalog.contains_key(code) {
        return Err(format!("CTIPDOR {code} already exists").into());
    }
    catalog.insert(
        code.to_owned(),
        ReferenceDocumentType {
            name: name.to_owned(),
            sunat_code: sunat_code.to_owned(),
            created_by: String::new(),
            created_date: String::new(),
        },
    );
    write_catalog(&catalog, out)
}

pub fn modificar(
    path: &Path,
    code: &str,
    name: &str,
    sunat_code: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let code = code.trim();
    let name = name.trim();
    let sunat_code = if sunat_code == "-" {
        ""
    } else {
        sunat_code.trim()
    };
    validate_entry(code, name, sunat_code)?;
    let mut catalog = parse(&fs::read(path)?)?;
    let entry = catalog
        .get_mut(code)
        .ok_or_else(|| format!("CTIPDOR {code} not found"))?;
    entry.name = name.to_owned();
    entry.sunat_code = sunat_code.to_owned();
    write_catalog(&catalog, out)
}

pub fn eliminar(path: &Path, code: &str, out: impl Write) -> Result<(), Box<dyn Error>> {
    let code = code.trim();
    let mut catalog = parse(&fs::read(path)?)?;
    if catalog.remove(code).is_none() {
        return Err(format!("CTIPDOR {code} not found").into());
    }
    write_catalog(&catalog, out)
}

pub fn consultar(path: &Path, code: &str, out: impl Write) -> Result<(), Box<dyn Error>> {
    let code = code.trim();
    let catalog = parse(&fs::read(path)?)?;
    let entry = catalog
        .get(code)
        .ok_or_else(|| format!("CTIPDOR {code} not found"))?;
    let selected = BTreeMap::from([(code.to_owned(), entry.clone())]);
    write_catalog(&selected, out)
}

pub fn listar(path: &Path, query: &str, out: impl Write) -> Result<(), Box<dyn Error>> {
    let query = query.trim().to_lowercase();
    let selected = parse(&fs::read(path)?)?
        .into_iter()
        .filter(|(code, entry)| {
            query.is_empty()
                || code.to_lowercase().contains(&query)
                || entry.name.to_lowercase().contains(&query)
                || entry.sunat_code.to_lowercase().contains(&query)
        })
        .collect();
    write_catalog(&selected, out)
}
