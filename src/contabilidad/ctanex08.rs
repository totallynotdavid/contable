use std::{error::Error, fs, io::Write, path::Path};

use super::{anexos, ctanex07};

struct PreparedImport {
    source_rows: usize,
    merged: ctanex07::MergeOutput,
}

pub fn plantilla(out: impl Write) -> Result<(), Box<dyn Error>> {
    anexos::plantilla_importacion_csv(out)
}

pub fn validar(
    source: &Path,
    current: &Path,
    types: &Path,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let prepared = prepare(source, current, types)?;
    write_summary(prepared.source_rows, &prepared.merged, out)
}

pub fn importar(
    source: &Path,
    current: &Path,
    types: &Path,
    output_dir: &Path,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let prepared = prepare(source, current, types)?;
    ctanex07::write_csv_output_directory(output_dir, &prepared.merged.data)?;
    write_summary(prepared.source_rows, &prepared.merged, out)
}

fn prepare(source: &Path, current: &Path, types: &Path) -> Result<PreparedImport, Box<dyn Error>> {
    ensure_distinct_inputs(source, current, types)?;
    let source_data = fs::read(source)?;
    let current_data = fs::read(current)?;
    let types_data = fs::read(types)?;
    let source_rows = anexos::validar_importacion_csv(&source_data, &types_data)?;
    anexos::validar_importacion_csv(&current_data, &types_data)?;
    let merged = ctanex07::merge_data_union(&source_data, &current_data)?;
    Ok(PreparedImport {
        source_rows,
        merged,
    })
}

fn ensure_distinct_inputs(
    source: &Path,
    current: &Path,
    types: &Path,
) -> Result<(), Box<dyn Error>> {
    let paths = [source, current, types];
    let canonical = paths
        .iter()
        .map(|path| path.canonicalize())
        .collect::<Result<Vec<_>, _>>()?;
    for index in 0..canonical.len() {
        if canonical[index + 1..].contains(&canonical[index]) {
            return Err("source, current annexes, and annex types must be different files".into());
        }
    }
    Ok(())
}

fn write_summary(
    source_rows: usize,
    merged: &ctanex07::MergeOutput,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(["source_rows", "annexes_added", "already_present"])?;
    writer.write_record([
        source_rows.to_string(),
        merged.added.to_string(),
        merged.already_present.to_string(),
    ])?;
    writer.flush()?;
    Ok(())
}
