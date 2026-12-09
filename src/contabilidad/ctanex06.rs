use crate::contabilidad::anexos;
use std::{error::Error, io::Write, path::Path};

const HEADERS: [&str; 14] = [
    "record_type",
    "parity",
    "selected_type",
    "sort_order",
    "spacing",
    "page_by_type",
    "type",
    "type_name",
    "code",
    "name",
    "reference",
    "ruc",
    "currency",
    "status",
];

pub fn emitir(
    annexes_path: &Path,
    types_path: &Path,
    selected_type: &str,
    order: &str,
    spacing: &str,
    page_by_type: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    if !matches!(spacing, "1" | "2") {
        return Err("annex report spacing must be 1 or 2 lines".into());
    }
    if !matches!(page_by_type, "S" | "N") {
        return Err("annex report page-by-type option must be S or N".into());
    }
    let rows = anexos::report_rows(
        annexes_path,
        types_path,
        selected_type,
        order,
        page_by_type == "S",
    )?;
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(HEADERS)?;
    writer.write_record([
        "criteria",
        "partial",
        selected_type,
        order,
        spacing,
        page_by_type,
        "",
        "",
        "",
        "",
        "",
        "",
        "",
        "",
    ])?;
    for row in rows {
        writer.write_record([
            "detail",
            "partial",
            selected_type,
            order,
            spacing,
            page_by_type,
            row.kind.as_str(),
            row.type_name.as_str(),
            row.code.as_str(),
            row.name.as_str(),
            row.reference.as_str(),
            row.ruc.as_str(),
            row.currency.as_str(),
            row.status.as_str(),
        ])?;
    }
    writer.flush()?;
    Ok(())
}
