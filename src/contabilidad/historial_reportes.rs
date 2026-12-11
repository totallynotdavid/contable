use std::{error::Error, fs, io::Write, path::Path};

const EXTENSIONS: [&str; 3] = ["csv", "pdf", "typ"];

struct ReportFile {
    name: String,
    path: String,
    format: String,
    size_bytes: u64,
}

pub fn listar(directory: &Path, out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut reports = Vec::new();
    for entry in fs::read_dir(directory)? {
        let entry = entry?;
        if !entry.file_type()?.is_file() {
            continue;
        }

        let path = entry.path();
        let Some(extension) = path.extension().and_then(|value| value.to_str()) else {
            continue;
        };
        let format = extension.to_ascii_lowercase();
        if !EXTENSIONS.contains(&format.as_str()) {
            continue;
        }

        reports.push(ReportFile {
            name: entry.file_name().to_string_lossy().into_owned(),
            path: path.to_string_lossy().into_owned(),
            format,
            size_bytes: entry.metadata()?.len(),
        });
    }
    reports.sort_by(|left, right| left.name.cmp(&right.name));

    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(["name", "path", "format", "size_bytes"])?;
    for report in reports {
        writer.write_record([
            report.name,
            report.path,
            report.format,
            report.size_bytes.to_string(),
        ])?;
    }
    writer.flush()?;
    Ok(())
}
