use crate::{contabilidad::libro_inventarios_auxiliares, vouchers::column};
use std::{error::Error, io::Write, path::Path};

pub fn emitir(
    periods: &Path,
    states: &Path,
    journal: &Path,
    accounts: &Path,
    rates: &Path,
    annexes: &Path,
    month: &str,
    account_start: &str,
    account_end: &str,
    currency: &str,
    extended_name: &str,
    mode: &str,
    cost_centers: Option<&Path>,
    document_types: Option<&Path>,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut workpaper = Vec::new();
    libro_inventarios_auxiliares::emitir(
        periods,
        states,
        journal,
        accounts,
        rates,
        annexes,
        month,
        account_start,
        account_end,
        currency,
        extended_name,
        mode,
        Some("P"),
        false,
        false,
        cost_centers,
        document_types,
        &mut workpaper,
    )?;
    write_provider_workpaper(&workpaper, &mut out)
}

fn write_provider_workpaper(data: &[u8], out: &mut impl Write) -> Result<(), Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let record_type = column(&headers, "record_type")?;
    let provider_code = column(&headers, "client_code")?;
    let provider_name = column(&headers, "client_name")?;

    let mut output_headers = headers.iter().map(str::to_owned).collect::<Vec<_>>();
    output_headers[provider_code] = "provider_code".to_owned();
    output_headers[provider_name] = "provider_name".to_owned();
    let mut writer = csv::Writer::from_writer(Vec::new());
    writer.write_record(output_headers)?;
    for row in reader.records() {
        let row = row?;
        let mut fields = row.iter().map(str::to_owned).collect::<Vec<_>>();
        if fields[record_type] == "client_balance" {
            fields[record_type] = "provider_balance".to_owned();
        }
        if let Some(code) = fields[provider_code].strip_prefix("P/") {
            fields[provider_code] = code.to_owned();
        }
        writer.write_record(fields)?;
    }
    writer.flush()?;
    out.write_all(&writer.into_inner()?)?;
    Ok(())
}
