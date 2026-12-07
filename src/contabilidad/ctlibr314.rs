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
    cost_centers: Option<&Path>,
    document_types: Option<&Path>,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut workpaper = Vec::new();
    super::ctlibr311::emitir(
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
        "N",
        cost_centers,
        document_types,
        &mut workpaper,
    )?;
    let mut reader = csv::Reader::from_reader(workpaper.as_slice());
    let headers = reader.headers()?.clone();
    let record_type = crate::vouchers::column(&headers, "record_type")?;
    let mut writer = csv::Writer::from_writer(Vec::new());
    writer.write_record(&headers)?;
    for row in reader.records() {
        let row = row?;
        let mut fields = row.iter().map(str::to_owned).collect::<Vec<_>>();
        if fields[record_type] == "worker_balance" {
            fields[record_type] = "worker_benefit".to_owned();
        }
        writer.write_record(fields)?;
    }
    writer.flush()?;
    out.write_all(&writer.into_inner()?)?;
    Ok(())
}
