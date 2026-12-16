use super::ctfoes044::RuleFile;
use std::{error::Error, io::Write, path::Path};

const HEADERS: [&str; 3] = ["correlation", "reference_keyword", "document_type"];

pub fn listar(path: &Path, format: &str, out: impl Write) -> Result<(), Box<dyn Error>> {
    let format = format.trim();
    if format.is_empty() || format.chars().count() > 3 || format.chars().any(char::is_control) {
        return Err("format must contain 1 to 3 characters without control characters".into());
    }
    let rules = RuleFile::read(path)?;
    let code = rules.index("FD_CCODIGO");
    let block = rules.index("FD_CBLOQUE");
    let sequence = rules.index("FD_CSECUEN");
    let correlation = rules.index("FD_CCORREL");
    let keyword = rules.index("FD_CPALABR");
    let document_type = rules.index("FD_CVALDAT");
    let mut selected = rules
        .rows
        .iter()
        .filter(|row| {
            row[code].trim() == format && row[block].trim() == "D" && row[sequence].trim() == "03"
        })
        .collect::<Vec<_>>();
    selected.sort_by(|left, right| left[correlation].cmp(&right[correlation]));

    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(HEADERS)?;
    for row in selected {
        let correlation_value = row[correlation].trim();
        writer.write_record([
            correlation_value,
            row[keyword].trim(),
            row[document_type].trim(),
        ])?;
    }
    writer.flush()?;
    Ok(())
}
