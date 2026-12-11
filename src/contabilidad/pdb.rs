use crate::vouchers::{column, deleted};
use std::{collections::BTreeMap, error::Error, path::Path};

pub(crate) fn leer_tipos_sunat(path: &Path) -> Result<BTreeMap<String, String>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let table = column(&headers, "TCOD")?;
    let code = column(&headers, "TCLAVE")?;
    let description = column(&headers, "TDESCRI")?;
    let is_deleted = column(&headers, "_deleted")?;
    let mut result = BTreeMap::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        if row.get(table) != Some("06") || deleted(&row[is_deleted])? {
            continue;
        }
        let sunat_code = row[description]
            .chars()
            .skip(58)
            .take(2)
            .collect::<String>();
        let sunat_code =
            if sunat_code.len() == 2 && sunat_code.bytes().all(|byte| byte.is_ascii_digit()) {
                sunat_code
            } else {
                String::new()
            };
        if result.insert(row[code].to_owned(), sunat_code).is_some() {
            return Err(format!("Table 06 row {} duplicates a document type", index + 2).into());
        }
    }
    Ok(result)
}

pub(crate) fn validar_seleccion(period: &str, company_ruc: &str) -> Result<(), Box<dyn Error>> {
    let bytes = period.as_bytes();
    if bytes.len() != 7
        || bytes[4] != b'-'
        || !bytes[..4].iter().all(u8::is_ascii_digit)
        || !bytes[5..].iter().all(u8::is_ascii_digit)
        || !(1..=12).contains(&period[5..].parse::<u8>().unwrap_or_default())
    {
        return Err("period must be YYYY-MM".into());
    }
    if company_ruc.len() != 11 || !company_ruc.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err("company RUC must contain eleven digits".into());
    }
    Ok(())
}

pub(crate) fn nombre_archivo(prefix: &str, company_ruc: &str, period: &str) -> String {
    format!("{prefix}{company_ruc}{}{}.txt", &period[..4], &period[5..7])
}

pub(crate) fn clave_alfabetica(value: &str) -> Vec<u32> {
    value
        .trim()
        .to_lowercase()
        .chars()
        .map(|character| match character {
            'a' | 'á' | 'à' | 'ä' | 'â' => 100,
            'b' => 101,
            'c' | 'ç' => 102,
            'd' => 103,
            'e' | 'é' | 'è' | 'ë' | 'ê' => 104,
            'f' => 105,
            'g' => 106,
            'h' => 107,
            'i' | 'í' | 'ì' | 'ï' | 'î' => 108,
            'j' => 109,
            'k' => 110,
            'l' => 111,
            'm' => 112,
            'n' => 113,
            'ñ' => 114,
            'o' | 'ó' | 'ò' | 'ö' | 'ô' => 115,
            'p' => 116,
            'q' => 117,
            'r' => 118,
            's' => 119,
            't' => 120,
            'u' | 'ú' | 'ù' | 'ü' | 'û' => 121,
            'v' => 122,
            'w' => 123,
            'x' => 124,
            'y' => 125,
            'z' => 126,
            other => other as u32,
        })
        .collect()
}
