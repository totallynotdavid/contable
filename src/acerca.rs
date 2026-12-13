use std::{error::Error, fs, io::Write, path::Path};

pub fn mostrar(dataset_path: &Path, out: impl Write) -> Result<(), Box<dyn Error>> {
    let dataset_path = fs::canonicalize(dataset_path)?;
    if !dataset_path.is_dir() {
        return Err("dataset path must be a directory".into());
    }

    let dataset_path = dataset_path.to_string_lossy().into_owned();
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(["property", "value"])?;
    writer.write_record(["product", "Contable"])?;
    writer.write_record(["version", env!("CARGO_PKG_VERSION")])?;
    writer.write_record(["dataset_directory", dataset_path.as_str()])?;
    writer.flush()?;
    Ok(())
}
