use crate::contabilidad::ctregv13;
use std::{error::Error, io::Write, path::Path};
use time::{OffsetDateTime, format_description};

pub struct Selection<'a> {
    pub month: &'a str,
    pub currency: &'a str,
    pub order: &'a str,
    pub total_by_date: &'a str,
    pub print_datetime: &'a str,
    pub company: &'a str,
}

pub fn emitir(
    register_path: &Path,
    selection: Selection<'_>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let printed_at = match selection.print_datetime {
        "S" => {
            let format = format_description::parse_borrowed::<3>(
                "[year]-[month]-[day] [hour]:[minute]:[second] UTC",
            )?;
            OffsetDateTime::now_utc().format(&format)?
        }
        "N" => String::new(),
        _ => return Err("PRINT_DATETIME must be S or N".into()),
    };

    let archive_selection = ctregv13::Selection {
        month: selection.month,
        currency: selection.currency,
        order: selection.order,
        total_by_date: selection.total_by_date,
        subjournal_summary: if selection.order == "5" { "S" } else { "N" },
        company: selection.company,
        company_extended: "",
        use_extended_company: "N",
    };
    let mut archive_report = Vec::new();
    ctregv13::emitir(register_path, archive_selection, &mut archive_report)?;

    let mut reader = csv::Reader::from_reader(archive_report.as_slice());
    let headers = reader.headers()?.clone();
    if headers.len() != 33 {
        return Err("invalid CTREGV13 workpaper columns".into());
    }
    let mut output_headers = headers.iter().map(str::to_owned).collect::<Vec<_>>();
    output_headers.push("emission_datetime_utc".to_owned());
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(output_headers)?;
    let mut criteria_seen = false;
    for record in reader.records() {
        let record = record?;
        let is_criteria = record.get(0) == Some("criteria");
        if is_criteria {
            if criteria_seen {
                return Err("CTREGV13 workpaper has more than one criteria row".into());
            }
            criteria_seen = true;
        }
        let mut fields = record.iter().map(str::to_owned).collect::<Vec<_>>();
        fields.push(if is_criteria {
            printed_at.clone()
        } else {
            String::new()
        });
        writer.write_record(fields)?;
    }
    if !criteria_seen {
        return Err("CTREGV13 workpaper has no criteria row".into());
    }
    writer.flush()?;
    Ok(())
}
