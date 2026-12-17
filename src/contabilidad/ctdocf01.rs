use crate::vouchers::{column, deleted};
use csv::{Reader, Writer};
use std::{
    collections::{BTreeMap, HashSet},
    error::Error,
    fs,
    io::Write,
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};
use time::OffsetDateTime;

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
    general_tables_path: &Path,
    output_dir: &Path,
    code: &str,
    name: &str,
    sunat_code: &str,
    audit_user: Option<&str>,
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
    let created_by = audit_user.unwrap_or_default().trim();
    if created_by.chars().count() > 5 {
        return Err("audit user must contain at most 5 characters".into());
    }
    if audit_user.is_some() && created_by.is_empty() {
        return Err("audit user cannot be empty".into());
    }
    let mut catalog = parse(&fs::read(path)?)?;
    if catalog.contains_key(code) {
        return Err(format!("CTIPDOR {code} already exists").into());
    }
    catalog.insert(
        code.to_owned(),
        ReferenceDocumentType {
            name: name.to_owned(),
            sunat_code: sunat_code.to_owned(),
            created_by: created_by.to_owned(),
            created_date: if audit_user.is_some() {
                let date = OffsetDateTime::now_local()
                    .unwrap_or_else(|_| OffsetDateTime::now_utc())
                    .date();
                format!(
                    "{:04}{:02}{:02}",
                    date.year(),
                    u8::from(date.month()),
                    date.day()
                )
            } else {
                String::new()
            },
        },
    );
    let mut updated_catalog = Vec::new();
    write_catalog(&catalog, &mut updated_catalog)?;
    let general_tables = fs::read(general_tables_path)?;
    let updated_general_tables = upsert_general_table(&general_tables, code, name, sunat_code)?;
    write_dataset(output_dir, &updated_catalog, &updated_general_tables, out)
}

pub fn modificar(
    path: &Path,
    general_tables_path: &Path,
    output_dir: &Path,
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
    let mut updated_catalog = Vec::new();
    write_catalog(&catalog, &mut updated_catalog)?;
    let general_tables = fs::read(general_tables_path)?;
    let updated_general_tables = upsert_general_table(&general_tables, code, name, sunat_code)?;
    write_dataset(output_dir, &updated_catalog, &updated_general_tables, out)
}

fn upsert_general_table(
    data: &[u8],
    code: &str,
    name: &str,
    sunat_code: &str,
) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut reader = Reader::from_reader(data);
    if reader.headers()?.iter().ne(["table", "code", "name"]) {
        return Err("general-table CSV columns must be table,code,name".into());
    }
    let mut rows = Vec::<[String; 3]>::new();
    let mut selected = None;
    let mut keys = HashSet::new();
    for (index, record) in reader.records().enumerate() {
        let record = record?;
        if record.len() != 3 {
            return Err(format!("row {}: invalid general-table CSV row", index + 2).into());
        }
        let table = record[0].trim().to_owned();
        let key = record[1].trim_end().to_owned();
        let name = record[2].trim_end().to_owned();
        if !keys.insert((table.clone(), key.clone())) {
            return Err(format!("row {}: duplicate Table {table} code {key}", index + 2).into());
        }
        if table == "06" && key == code {
            selected = Some(rows.len());
        }
        rows.push([table, key, name]);
    }

    let mut description = String::with_capacity(60);
    description.push_str(name);
    for _ in name.chars().count()..58 {
        description.push(' ');
    }
    description.push_str(sunat_code);
    for _ in sunat_code.chars().count()..2 {
        description.push(' ');
    }
    let row = ["06".to_owned(), code.to_owned(), description];
    if let Some(index) = selected {
        rows[index] = row;
    } else {
        rows.push(row);
    }

    let mut output = Vec::new();
    let mut writer = Writer::from_writer(&mut output);
    writer.write_record(["table", "code", "name"])?;
    for row in rows {
        writer.write_record(row)?;
    }
    writer.flush()?;
    drop(writer);
    Ok(output)
}

fn write_dataset(
    output_dir: &Path,
    dcr: &[u8],
    general_tables: &[u8],
    mut out: impl Write,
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
        ".{}.ctdocf01-{}-{nonce}.tmp",
        name.to_string_lossy(),
        std::process::id()
    ));
    fs::create_dir(&staging)?;
    let result = (|| -> Result<(), Box<dyn Error>> {
        fs::write(staging.join("DCR.csv"), dcr)?;
        fs::write(staging.join("general-tables.csv"), general_tables)?;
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
        writeln!(
            out,
            "updated DCR.csv and general-tables.csv in {}",
            output_dir.display()
        )?;
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_dir_all(&staging);
    }
    result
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
