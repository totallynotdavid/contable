use std::{
    error::Error,
    fs::{self, File, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
};

fn normalized_path(path: &Path) -> Result<PathBuf, Box<dyn Error>> {
    if path.exists() {
        return Ok(fs::canonicalize(path)?);
    }
    let file_name = path.file_name().ok_or("output path must name a file")?;
    let parent = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    Ok(fs::canonicalize(parent)?.join(file_name))
}

pub(crate) fn write_new_files_with(
    outputs: &mut [(
        &Path,
        &mut dyn FnMut(&mut File) -> Result<(), Box<dyn Error>>,
    )],
    inputs: &[&Path],
) -> Result<(), Box<dyn Error>> {
    let mut normalized_outputs = Vec::new();
    for (path, _) in outputs.iter() {
        if path.exists() {
            return Err(format!("output file already exists: {}", path.display()).into());
        }
        let normalized = normalized_path(path)?;
        if normalized_outputs.contains(&normalized) {
            return Err("output files must be different".into());
        }
        normalized_outputs.push(normalized);
    }
    for input in inputs {
        if normalized_outputs.contains(&normalized_path(input)?) {
            return Err("outputs must be different from all input files".into());
        }
    }

    let mut written: Vec<&Path> = Vec::new();
    for (path, write) in outputs.iter_mut() {
        let path = *path;
        let mut file = match OpenOptions::new().write(true).create_new(true).open(path) {
            Ok(file) => file,
            Err(error) => {
                for path in written {
                    let _ = fs::remove_file(path);
                }
                return Err(error.into());
            }
        };
        let result = (|| {
            (*write)(&mut file)?;
            file.sync_all()?;
            Ok::<_, Box<dyn Error>>(())
        })();
        if let Err(error) = result {
            drop(file);
            let _ = fs::remove_file(path);
            for path in written {
                let _ = fs::remove_file(path);
            }
            return Err(error);
        }
        written.push(path);
    }
    Ok(())
}

pub(crate) fn write_new_file_with(
    path: &Path,
    inputs: &[&Path],
    mut write: impl FnMut(&mut File) -> Result<(), Box<dyn Error>>,
) -> Result<(), Box<dyn Error>> {
    let mut outputs = [(
        path,
        &mut write as &mut dyn FnMut(&mut File) -> Result<(), Box<dyn Error>>,
    )];
    write_new_files_with(&mut outputs, inputs)
}

pub(crate) fn write_new_files(
    outputs: &[(&Path, &[u8])],
    inputs: &[&Path],
) -> Result<(), Box<dyn Error>> {
    for (output, _) in outputs {
        if output.exists() {
            return Err(format!("output file already exists: {}", output.display()).into());
        }
    }

    let mut normalized_outputs = Vec::new();
    for (output, _) in outputs {
        let normalized = normalized_path(output)?;
        if normalized_outputs.contains(&normalized) {
            return Err("output files must be different".into());
        }
        normalized_outputs.push(normalized);
    }
    for input in inputs {
        let input_normalized = normalized_path(input)?;
        if normalized_outputs.contains(&input_normalized) {
            return Err("outputs must be different from all input files".into());
        }
    }

    let mut written = Vec::new();
    for (output, data) in outputs {
        if let Err(error) = write_new_file_with(output, &[], |file| {
            file.write_all(data)?;
            Ok(())
        }) {
            for path in written {
                let _ = fs::remove_file(path);
            }
            return Err(error);
        }
        written.push(*output);
    }
    Ok(())
}
