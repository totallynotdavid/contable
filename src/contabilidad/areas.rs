use crate::vouchers::{column, deleted, journal_row_is_deleted};
use std::{collections::BTreeMap, error::Error, fs, io::Write, path::Path};

const AREA_HEADERS: [&str; 3] = ["code", "name", "group_code"];
const GROUP_HEADERS: [&str; 2] = ["code", "name"];
const MAX_CODE_LENGTH: usize = 3;
const MAX_NAME_CHARS: usize = 60;

#[derive(Clone)]
pub(crate) struct Area {
    pub(crate) name: String,
    pub(crate) group_code: String,
}

pub fn importar(path: &Path, out: impl Write) -> Result<(), Box<dyn Error>> {
    let groups = read_groups(path)?;
    let mut areas = BTreeMap::new();
    for (code, description, row_number) in load_table(path, "26")? {
        let (name, group_code) = split_group(&description, &groups);
        validate(&code, &name).map_err(|error| format!("row {row_number}: {error}"))?;
        if areas
            .insert(code.clone(), Area { name, group_code })
            .is_some()
        {
            return Err(format!("row {row_number}: duplicate area {code}").into());
        }
    }
    write_areas(areas, out)
}

pub fn importar_grupos(path: &Path, out: impl Write) -> Result<(), Box<dyn Error>> {
    write_groups(read_groups(path)?, out)
}

pub fn crear(out: impl Write) -> Result<(), Box<dyn Error>> {
    write_areas(BTreeMap::new(), out)
}

fn read_groups(path: &Path) -> Result<BTreeMap<String, String>, Box<dyn Error>> {
    let mut groups = BTreeMap::new();
    for (code, name, row_number) in load_table(path, "91")? {
        validate_code(&code, "area group")
            .and_then(|()| validate_name(&name))
            .map_err(|error| format!("row {row_number}: {error}"))?;
        if groups.insert(code.clone(), name).is_some() {
            return Err(format!("row {row_number}: duplicate area group {code}").into());
        }
    }
    Ok(groups)
}

fn load_table(
    path: &Path,
    table_code: &str,
) -> Result<Vec<(String, String, usize)>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let is_deleted = column(&headers, "_deleted")?;
    let table = column(&headers, "TCOD")?;
    let code = column(&headers, "TCLAVE")?;
    let name = column(&headers, "TDESCRI")?;
    let mut records = Vec::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        if deleted(&row[is_deleted])? || row[table].trim() != table_code {
            continue;
        }
        records.push((
            row[code].trim().to_owned(),
            row[name].trim_end().to_owned(),
            index + 2,
        ));
    }
    Ok(records)
}

fn split_group(description: &str, groups: &BTreeMap<String, String>) -> (String, String) {
    let description = description.trim_end();
    let Some(suffix_start) = description.len().checked_sub(MAX_CODE_LENGTH) else {
        return (description.to_owned(), String::new());
    };
    let Some(group_code) = description.get(suffix_start..) else {
        return (description.to_owned(), String::new());
    };
    if !groups.contains_key(group_code) {
        return (description.to_owned(), String::new());
    }
    (
        description[..suffix_start].trim_end().to_owned(),
        group_code.to_owned(),
    )
}

pub(crate) fn load(data: &[u8]) -> Result<BTreeMap<String, String>, Box<dyn Error>> {
    Ok(load_catalog(data)?
        .into_iter()
        .map(|(code, area)| (code, area.name))
        .collect())
}

pub(crate) fn load_catalog(data: &[u8]) -> Result<BTreeMap<String, Area>, Box<dyn Error>> {
    load_areas(data)
}

pub(crate) fn load_group_catalog(data: &[u8]) -> Result<BTreeMap<String, String>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    if headers.iter().collect::<Vec<_>>().as_slice() != GROUP_HEADERS {
        return Err("area group columns must be code,name".into());
    }
    let mut groups = BTreeMap::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let row_number = index + 2;
        let code = row[0].to_owned();
        let name = row[1].to_owned();
        validate_code(&code, "area group")
            .and_then(|()| validate_name(&name))
            .map_err(|error| format!("row {row_number}: {error}"))?;
        if groups.insert(code.clone(), name).is_some() {
            return Err(format!("row {row_number}: duplicate area group {code}").into());
        }
    }
    Ok(groups)
}

fn load_areas(data: &[u8]) -> Result<BTreeMap<String, Area>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let group_code = match headers.iter().collect::<Vec<_>>().as_slice() {
        ["code", "name"] => None,
        ["code", "name", "group_code"] => Some(2),
        _ => return Err("area columns must be code,name or code,name,group_code".into()),
    };
    let mut areas = BTreeMap::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let code = row[0].to_owned();
        let name = row[1].to_owned();
        let group_code = group_code
            .map(|index| row[index].to_owned())
            .unwrap_or_default();
        validate(&code, &name).map_err(|error| format!("row {}: {error}", index + 2))?;
        validate_group_code(&group_code).map_err(|error| format!("row {}: {error}", index + 2))?;
        if areas
            .insert(code.clone(), Area { name, group_code })
            .is_some()
        {
            return Err(format!("row {}: duplicate area {code}", index + 2).into());
        }
    }
    Ok(areas)
}

pub fn consultar(path: &Path, query: &str, out: impl Write) -> Result<(), Box<dyn Error>> {
    let areas = load_areas(&fs::read(path)?)?;
    let query = query.to_lowercase();
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(AREA_HEADERS)?;
    for (code, area) in areas {
        if query.is_empty()
            || code.to_lowercase().contains(&query)
            || area.name.to_lowercase().contains(&query)
            || area.group_code.to_lowercase().contains(&query)
        {
            writer.write_record([code, area.name, area.group_code])?;
        }
    }
    writer.flush()?;
    Ok(())
}

pub fn agregar(path: &Path, code: &str, name: &str, out: impl Write) -> Result<(), Box<dyn Error>> {
    validate(code, name)?;
    let mut areas = load_areas(&fs::read(path)?)?;
    if areas.contains_key(code) {
        return Err(format!("duplicate area {code}").into());
    }
    areas.insert(
        code.to_owned(),
        Area {
            name: name.to_owned(),
            group_code: String::new(),
        },
    );
    write_areas(areas, out)
}

pub fn modificar(
    path: &Path,
    code: &str,
    name: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate(code, name)?;
    let mut areas = load_areas(&fs::read(path)?)?;
    let current = areas.get_mut(code).ok_or("unknown area")?;
    current.name = name.to_owned();
    write_areas(areas, out)
}

pub fn asignar_grupo(
    areas_path: &Path,
    groups_path: &Path,
    area_code: &str,
    group_code: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut areas = load_areas(&fs::read(areas_path)?)?;
    let current = areas.get_mut(area_code).ok_or("unknown area")?;
    if group_code == "-" {
        current.group_code.clear();
    } else {
        let groups = load_groups(&fs::read(groups_path)?)?;
        if !groups.contains_key(group_code) {
            return Err(format!("unknown area group {group_code}").into());
        }
        current.group_code = group_code.to_owned();
    }
    write_areas(areas, out)
}

fn load_groups(data: &[u8]) -> Result<BTreeMap<String, String>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    if reader.headers()?.iter().ne(GROUP_HEADERS) {
        return Err("area group columns must be code,name".into());
    }
    let mut groups = BTreeMap::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        validate_code(&row[0], "area group")
            .and_then(|()| validate_name(&row[1]))
            .map_err(|error| format!("row {}: {error}", index + 2))?;
        if groups
            .insert(row[0].to_owned(), row[1].to_owned())
            .is_some()
        {
            return Err(format!("row {}: duplicate area group {}", index + 2, &row[0]).into());
        }
    }
    Ok(groups)
}

pub fn eliminar(
    path: &Path,
    journal: &Path,
    code: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut areas = load_areas(&fs::read(path)?)?;
    if !areas.contains_key(code) {
        return Err("unknown area".into());
    }
    let mut reader = csv::Reader::from_path(journal)?;
    let headers = reader.headers()?.clone();
    if let Some(index) = headers.iter().position(|name| name == "area") {
        let deleted_column = headers.iter().position(|name| name == "_deleted");
        for (row_number, row) in reader.records().enumerate() {
            let row = row?;
            if journal_row_is_deleted(&row, deleted_column, row_number + 2)? {
                continue;
            }
            if row.get(index) == Some(code) {
                return Err(format!("area {code} is used by the journal").into());
            }
        }
    }
    areas.remove(code);
    write_areas(areas, out)
}

fn validate(code: &str, name: &str) -> Result<(), Box<dyn Error>> {
    validate_code(code, "area")?;
    validate_name(name)
}

fn validate_code(code: &str, label: &str) -> Result<(), Box<dyn Error>> {
    if code.is_empty()
        || code.len() > MAX_CODE_LENGTH
        || !code.bytes().all(|byte| byte.is_ascii_alphanumeric())
    {
        return Err(
            format!("{label} code must contain one to three ASCII letters or digits").into(),
        );
    }
    Ok(())
}

fn validate_name(name: &str) -> Result<(), Box<dyn Error>> {
    if name.trim().is_empty() {
        return Err("name is required".into());
    }
    if name.chars().count() > MAX_NAME_CHARS {
        return Err("area name must contain at most 60 characters".into());
    }
    Ok(())
}

fn validate_group_code(code: &str) -> Result<(), Box<dyn Error>> {
    if !code.is_empty()
        && (code.len() > MAX_CODE_LENGTH || !code.bytes().all(|byte| byte.is_ascii_alphanumeric()))
    {
        return Err("area group code must contain one to three ASCII letters or digits".into());
    }
    Ok(())
}

fn write_areas(areas: BTreeMap<String, Area>, out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(AREA_HEADERS)?;
    for (code, area) in areas {
        writer.write_record([code, area.name, area.group_code])?;
    }
    writer.flush()?;
    Ok(())
}

fn write_groups(groups: BTreeMap<String, String>, out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(GROUP_HEADERS)?;
    for (code, name) in groups {
        writer.write_record([code, name])?;
    }
    writer.flush()?;
    Ok(())
}
