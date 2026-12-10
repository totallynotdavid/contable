use super::ctcoa_archive::{self, Archive};
use std::{error::Error, io::Write, path::Path};

const USAGE: &str = "usage: contable ctcoa04 X58CPCOA.csv";

pub fn emitir(path: &Path, out: impl Write) -> Result<(), Box<dyn Error>> {
    let rows = ctcoa_archive::active_rows(Archive::Invoices, path)?;
    let headers = ["record_type", "parity"]
        .into_iter()
        .chain(Archive::Invoices.headers().iter().copied())
        .collect::<Vec<_>>();

    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(&headers)?;

    let mut criteria = vec!["criteria", "partial"];
    criteria.resize(headers.len(), "");
    writer.write_record(criteria)?;

    for source in rows {
        let mut row = vec!["invoice", "partial"];
        row.extend(source.iter().map(String::as_str));
        writer.write_record(row)?;
    }

    writer.flush()?;
    Ok(())
}

pub fn ejecutar(args: &[std::ffi::OsString]) -> Result<(), Box<dyn Error>> {
    if args.len() != 3 || args[1] != "ctcoa04" {
        return Err(USAGE.into());
    }
    emitir(Path::new(&args[2]), std::io::stdout().lock())
}
