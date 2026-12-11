use super::{
    ctcoa_archive::Archive,
    ctregc22::{self, MONTH, PROVIDER_NAME, RUC},
};
use std::{collections::BTreeMap, error::Error, ffi::OsString, io::Write, path::Path};

const USAGE: &str = "usage: contable ctcoa05 PURCHASES.csv YYYY-MM";

pub fn generar(input: &Path, month: &str, mut out: impl Write) -> Result<(), Box<dyn Error>> {
    ctregc22::validar_mes(month)?;
    let archive = ctregc22::leer(input)?;
    let mut suppliers = BTreeMap::<String, String>::new();

    for row in archive.rows.iter().filter(|row| row[MONTH] == month) {
        let ruc = row[RUC].trim();
        if ruc.is_empty() {
            continue;
        }
        if ruc.len() > 11 || !ruc.bytes().all(|byte| byte.is_ascii_digit()) {
            return Err(format!("purchase archive contains invalid supplier RUC {ruc:?}").into());
        }
        let name = row[PROVIDER_NAME].trim();
        if name.chars().count() > 40 {
            return Err(format!("supplier name for RUC {ruc} exceeds 40 characters").into());
        }
        match suppliers.get(ruc) {
            Some(existing) if existing != name => {
                return Err(format!(
                    "purchase archive has conflicting names for supplier RUC {ruc}"
                )
                .into());
            }
            Some(_) => {}
            None => {
                suppliers.insert(ruc.to_owned(), name.to_owned());
            }
        }
    }

    let mut writer = csv::Writer::from_writer(&mut out);
    writer.write_record(Archive::Suppliers.headers())?;
    for (index, (ruc, name)) in suppliers.into_iter().enumerate() {
        writer.write_record([
            (index + 1).to_string(),
            ruc,
            String::new(),
            name,
            String::new(),
        ])?;
    }
    writer.flush()?;
    Ok(())
}

pub fn ejecutar(args: &[OsString]) -> Result<(), Box<dyn Error>> {
    if args.len() != 4 || args[1] != "ctcoa05" {
        return Err(USAGE.into());
    }
    generar(
        Path::new(&args[2]),
        &args[3].to_string_lossy(),
        std::io::stdout().lock(),
    )
}
