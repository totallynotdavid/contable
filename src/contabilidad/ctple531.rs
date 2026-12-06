use crate::{
    contabilidad::{comprobantes, subdiarios},
    vouchers::column,
};
use std::{collections::BTreeMap, error::Error, fs, io::Write, path::Path};

const HEADERS: [&str; 6] = [
    "report_month",
    "subjournal",
    "voucher",
    "real_date",
    "real_period",
    "scope",
];

type Key = (String, String, String);

#[derive(Clone)]
struct Omission {
    real_date: String,
    real_period: String,
}

type Omissions = BTreeMap<Key, Omission>;

pub fn crear(out: impl Write) -> Result<(), Box<dyn Error>> {
    write(&Omissions::new(), out)
}

pub fn listar(
    path: &Path,
    report_month: Option<&str>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    if let Some(month) = report_month {
        validate_month(month)?;
    }
    let omissions = read(path)?;
    let filtered: Omissions = omissions
        .into_iter()
        .filter(|((month, _, _), _)| report_month.is_none_or(|selected| selected == month))
        .collect();
    write(&filtered, out)
}

pub fn agregar(
    path: &Path,
    journal: &Path,
    subjournals: &Path,
    report_month: &str,
    subjournal: &str,
    voucher: &str,
    real_date: &str,
    real_period: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate_month(report_month)?;
    validate_subjournal(subjournal)?;
    if voucher.trim().is_empty() {
        return Err("voucher is required".into());
    }
    if !comprobantes::valid_date(real_date) {
        return Err("real date must be a valid YYYY-MM-DD date".into());
    }
    if &real_date[..7] >= report_month {
        return Err("real date must be earlier than the month being reported".into());
    }
    let real_period = if real_period == "-" {
        &real_date[..7]
    } else {
        real_period
    };
    validate_month(real_period)?;
    if real_period >= report_month {
        return Err("real period must be earlier than the month being reported".into());
    }

    let valid_codes = subdiarios::codigos_validos(&fs::read(subjournals)?)?;
    if !valid_codes.contains(subjournal) {
        return Err(format!("unknown subjournal {subjournal}").into());
    }
    if !voucher_exists_in_report_month(journal, report_month, subjournal, voucher)? {
        return Err(format!(
            "voucher {subjournal}/{voucher} is not registered in report month {report_month}"
        )
        .into());
    }

    let mut omissions = read(path)?;
    let key = (
        report_month.to_owned(),
        subjournal.to_owned(),
        voucher.trim().to_owned(),
    );
    if omissions.contains_key(&key) {
        return Err("omission record already exists for this voucher and report month".into());
    }
    omissions.insert(
        key,
        Omission {
            real_date: real_date.to_owned(),
            real_period: real_period.to_owned(),
        },
    );
    write(&omissions, out)
}

pub fn eliminar(
    path: &Path,
    report_month: &str,
    subjournal: &str,
    voucher: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate_month(report_month)?;
    validate_subjournal(subjournal)?;
    if voucher.trim().is_empty() {
        return Err("voucher is required".into());
    }
    let mut omissions = read(path)?;
    let key = (
        report_month.to_owned(),
        subjournal.to_owned(),
        voucher.trim().to_owned(),
    );
    if omissions.remove(&key).is_none() {
        return Err("omission record not found".into());
    }
    write(&omissions, out)
}

fn read(path: &Path) -> Result<Omissions, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    if headers.iter().ne(HEADERS) {
        return Err("omissions CSV columns must be report_month,subjournal,voucher,real_date,real_period,scope".into());
    }
    let report_month = column(&headers, "report_month")?;
    let subjournal = column(&headers, "subjournal")?;
    let voucher = column(&headers, "voucher")?;
    let real_date = column(&headers, "real_date")?;
    let real_period = column(&headers, "real_period")?;
    let scope = column(&headers, "scope")?;
    let mut omissions = Omissions::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let row_number = index + 2;
        validate_month(&row[report_month]).map_err(|error| format!("row {row_number}: {error}"))?;
        validate_subjournal(&row[subjournal])
            .map_err(|error| format!("row {row_number}: {error}"))?;
        if row[voucher].trim().is_empty() {
            return Err(format!("row {row_number}: voucher is required").into());
        }
        if !comprobantes::valid_date(&row[real_date]) || row[real_date][..7] >= row[report_month] {
            return Err(
                format!("row {row_number}: real date must precede the report month").into(),
            );
        }
        validate_month(&row[real_period]).map_err(|error| format!("row {row_number}: {error}"))?;
        if row[real_period] >= row[report_month] {
            return Err(
                format!("row {row_number}: real period must precede the report month").into(),
            );
        }
        if row.get(scope) != Some("partial") {
            return Err(format!("row {row_number}: scope must be partial").into());
        }
        let key = (
            row[report_month].to_owned(),
            row[subjournal].to_owned(),
            row[voucher].trim().to_owned(),
        );
        if omissions
            .insert(
                key,
                Omission {
                    real_date: row[real_date].to_owned(),
                    real_period: row[real_period].to_owned(),
                },
            )
            .is_some()
        {
            return Err(format!("row {row_number}: duplicate omission record").into());
        }
    }
    Ok(omissions)
}

fn write(omissions: &Omissions, out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(HEADERS)?;
    for ((report_month, subjournal, voucher), omission) in omissions {
        writer.write_record([
            report_month,
            subjournal,
            voucher,
            &omission.real_date,
            &omission.real_period,
            "partial",
        ])?;
    }
    writer.flush()?;
    Ok(())
}

fn validate_month(month: &str) -> Result<(), Box<dyn Error>> {
    if month.len() != 7
        || month.as_bytes()[4] != b'-'
        || !month
            .bytes()
            .enumerate()
            .all(|(index, byte)| index == 4 || byte.is_ascii_digit())
        || !comprobantes::valid_date(&format!("{month}-01"))
    {
        return Err(format!("invalid month {month}").into());
    }
    Ok(())
}

fn validate_subjournal(subjournal: &str) -> Result<(), Box<dyn Error>> {
    if subjournal.is_empty()
        || subjournal.len() > 2
        || !subjournal.bytes().all(|byte| byte.is_ascii_alphanumeric())
    {
        return Err("subjournal must contain one or two letters or digits".into());
    }
    Ok(())
}

fn voucher_exists_in_report_month(
    journal: &Path,
    report_month: &str,
    selected_subjournal: &str,
    selected_voucher: &str,
) -> Result<bool, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(journal)?;
    let headers = reader.headers()?.clone();
    let date = column(&headers, "date")?;
    let subjournal = column(&headers, "subjournal")?;
    let voucher = column(&headers, "voucher")?;
    for row in reader.records() {
        let row = row?;
        if row[subjournal].trim() == selected_subjournal
            && row[voucher].trim() == selected_voucher.trim()
            && row[date].get(..7) == Some(report_month)
            && comprobantes::valid_date(&row[date])
        {
            return Ok(true);
        }
    }
    Ok(false)
}
