use super::parametros_generales;
use csv::{ReaderBuilder, Writer};
use std::{collections::HashMap, error::Error, io::Write, path::Path};

const SETTINGS: [&str; 7] = [
    "PUWSSUNA", "PUMONPRE", "PUAUTO", "PUDISCOS", "PURETE", "PUDETRA", "PUGVENIE",
];

pub fn listar(path: &Path, out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut source = Vec::new();
    parametros_generales::listar(path, &mut source)?;
    let mut reader = ReaderBuilder::new().from_reader(source.as_slice());
    let headers = reader.headers()?.clone();
    let key_column = headers
        .iter()
        .position(|header| header == "key")
        .ok_or("Table 93 list has no key column")?;
    let value_column = headers
        .iter()
        .position(|header| header == "value")
        .ok_or("Table 93 list has no value column")?;
    let mut values = HashMap::new();
    for (index, result) in reader.records().enumerate() {
        let row = result?;
        let key = row
            .get(key_column)
            .ok_or_else(|| format!("Table 93 list row {} has no key", index + 2))?;
        if SETTINGS.contains(&key) {
            let value = row
                .get(value_column)
                .ok_or_else(|| format!("Table 93 list row {} has no value", index + 2))?;
            if values.insert(key.to_owned(), value.to_owned()).is_some() {
                return Err(format!("duplicate active CTPARA01 setting {key}").into());
            }
        }
    }

    let mut writer = Writer::from_writer(out);
    writer.write_record(["key", "value"])?;
    for key in SETTINGS {
        if let Some(value) = values.get(key) {
            writer.write_record([key, value])?;
        }
    }
    writer.flush()?;
    Ok(())
}

pub fn configurar(
    path: &Path,
    key: &str,
    value: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    if !SETTINGS.contains(&key) {
        return Err(format!("CTPARA01 setting {key} has no recovered Table 93 key").into());
    }
    if key == "PUMONPRE" {
        if !matches!(value, "MN" | "US") {
            return Err("CTPARA01 PUMONPRE value must be MN or US".into());
        }
    } else if !matches!(value, "S" | "N") {
        return Err("CTPARA01 switch value must be S or N".into());
    }
    parametros_generales::configurar(path, key, value, out)
}
