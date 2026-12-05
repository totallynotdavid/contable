use super::carga_inicial;
use crate::contabilidad::comprobantes;
use std::{error::Error, io::Write, path::Path};

pub fn carga_inicial(
    path: &Path,
    bank_start: &str,
    bank_end: &str,
    date_start: &str,
    date_end: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    if bank_start.is_empty() || bank_end.is_empty() || bank_start > bank_end {
        return Err("bank range must be nonempty and ordered".into());
    }
    if !comprobantes::valid_date(date_start)
        || !comprobantes::valid_date(date_end)
        || date_start > date_end
    {
        return Err("date range must contain ordered valid dates".into());
    }

    let movements = carga_inicial::filas_para_reporte(path)?;
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(carga_inicial::HEADERS)?;
    for row in movements {
        if row[0].as_str() < bank_start
            || row[0].as_str() > bank_end
            || row[1].as_str() < date_start
            || row[1].as_str() > date_end
        {
            continue;
        }
        writer.write_record(row)?;
    }
    writer.flush()?;
    Ok(())
}
