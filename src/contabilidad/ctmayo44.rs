use crate::vouchers::column;
use std::{error::Error, fs, io::Write, path::Path};

const CATALOG_HEADERS: [&str; 2] = ["field", "label"];
const CONFIG_HEADERS: [&str; 2] = ["position", "field"];
pub(crate) const FIELDS: [(&str, &str); 9] = [
    ("account", "Cuenta"),
    ("account_name", "Nombre de cuenta"),
    ("date", "Fecha"),
    ("subjournal", "Subdiario"),
    ("voucher", "Comprobante"),
    ("memo", "Glosa"),
    ("currency", "Moneda"),
    ("debit", "Debe"),
    ("credit", "Haber"),
];

pub fn disponibles(mut out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(&mut out);
    writer.write_record(CATALOG_HEADERS)?;
    for (field, label) in FIELDS {
        writer.write_record([field, label])?;
    }
    writer.flush()?;
    Ok(())
}

pub fn plantilla(mut out: impl Write) -> Result<(), Box<dyn Error>> {
    write_config(&default_fields(), &mut out)
}

pub fn listar(path: Option<&Path>, out: impl Write) -> Result<(), Box<dyn Error>> {
    write_config(&load(path)?, out)
}

pub fn agregar(path: Option<&Path>, field: &str, out: impl Write) -> Result<(), Box<dyn Error>> {
    validate_field(field)?;
    let mut fields = load(path)?;
    if fields.iter().any(|existing| existing == field) {
        return Err(format!("field {field} is already selected").into());
    }
    fields.push(field.to_owned());
    write_config(&fields, out)
}

pub fn quitar(path: Option<&Path>, field: &str, out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut fields = load(path)?;
    let Some(index) = fields.iter().position(|existing| existing == field) else {
        return Err(format!("field {field} is not selected").into());
    };
    if fields.len() == 1 {
        return Err("the report needs at least one selected field".into());
    }
    fields.remove(index);
    write_config(&fields, out)
}

pub fn mover(
    path: Option<&Path>,
    field: &str,
    position: usize,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut fields = load(path)?;
    let Some(index) = fields.iter().position(|existing| existing == field) else {
        return Err(format!("field {field} is not selected").into());
    };
    if !(1..=fields.len()).contains(&position) {
        return Err(format!("position must be between 1 and {}", fields.len()).into());
    }
    let field = fields.remove(index);
    fields.insert(position - 1, field);
    write_config(&fields, out)
}

pub(crate) fn selected(path: Option<&Path>) -> Result<Vec<String>, Box<dyn Error>> {
    load(path)
}

fn validate_field(field: &str) -> Result<(), Box<dyn Error>> {
    if FIELDS.iter().any(|(available, _)| *available == field) {
        Ok(())
    } else {
        Err(format!("unknown CTMAYO43 field {field}").into())
    }
}

fn default_fields() -> Vec<String> {
    FIELDS
        .iter()
        .map(|(field, _)| (*field).to_owned())
        .collect()
}

fn load(path: Option<&Path>) -> Result<Vec<String>, Box<dyn Error>> {
    let Some(path) = path else {
        return Ok(default_fields());
    };
    let data = fs::read(path)?;
    let mut reader = csv::Reader::from_reader(data.as_slice());
    let headers = reader.headers()?.clone();
    if headers.len() != CONFIG_HEADERS.len()
        || headers.get(0) != Some(CONFIG_HEADERS[0])
        || headers.get(1) != Some(CONFIG_HEADERS[1])
    {
        return Err("CTMAYO44 config headers must be position,field".into());
    }
    let position = column(&headers, "position")?;
    let field = column(&headers, "field")?;
    let mut fields = Vec::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let row_number = index + 2;
        if row.len() != headers.len() {
            return Err(format!("config row {row_number} has the wrong number of columns").into());
        }
        if row[position].parse::<usize>()? != index + 1 {
            return Err(format!("config row {row_number} has an invalid position").into());
        }
        let selected = row[field].trim();
        validate_field(selected)?;
        if fields.iter().any(|existing| existing == selected) {
            return Err(format!("config row {row_number} repeats field {selected}").into());
        }
        fields.push(selected.to_owned());
    }
    if fields.is_empty() {
        return Err("the report needs at least one selected field".into());
    }
    Ok(fields)
}

fn write_config(fields: &[String], out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(CONFIG_HEADERS)?;
    for (index, field) in fields.iter().enumerate() {
        writer.write_record([(index + 1).to_string(), field.clone()])?;
    }
    writer.flush()?;
    Ok(())
}
