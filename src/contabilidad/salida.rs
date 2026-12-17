use std::{
    error::Error,
    ffi::OsStr,
    fs,
    io::{ErrorKind, Write},
    path::{Component, Path},
    sync::atomic::{AtomicU64, Ordering},
};

static STAGING_SEQUENCE: AtomicU64 = AtomicU64::new(0);

pub(crate) fn write_new_directory<I, N, D>(
    output_dir: &Path,
    files: I,
) -> Result<(), Box<dyn Error>>
where
    I: IntoIterator<Item = (N, D)>,
    N: AsRef<OsStr>,
    D: AsRef<[u8]>,
{
    write_new_directory_with(output_dir, |staging| {
        for (file_name, data) in files {
            let file_name = Path::new(file_name.as_ref());
            if !matches!(file_name.components().next(), Some(Component::Normal(_)))
                || file_name.components().count() != 1
            {
                return Err("output file names must be single relative path components".into());
            }
            let staged_file = staging.join(file_name);
            let mut output = match fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&staged_file)
            {
                Ok(output) => output,
                Err(error) if error.kind() == ErrorKind::AlreadyExists => {
                    return Err(
                        format!("duplicate output file name {}", file_name.display()).into(),
                    );
                }
                Err(error) => return Err(error.into()),
            };
            output.write_all(data.as_ref())?;
        }
        Ok(())
    })
}

pub(crate) fn write_new_directory_with(
    output_dir: &Path,
    write_files: impl FnOnce(&Path) -> Result<(), Box<dyn Error>>,
) -> Result<(), Box<dyn Error>> {
    ensure_destination_absent(output_dir)?;
    let parent = output_dir
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    if !parent.is_dir() {
        return Err(format!("output parent {} is not a directory", parent.display()).into());
    }
    output_dir
        .file_name()
        .ok_or_else(|| format!("{} has no directory name", output_dir.display()))?;
    let staging = create_staging_directory(parent)?;

    let result = (|| {
        write_files(&staging)?;
        ensure_destination_absent(output_dir)?;
        fs::rename(&staging, output_dir)?;
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_dir_all(&staging);
    }
    result
}

fn ensure_destination_absent(output_dir: &Path) -> Result<(), Box<dyn Error>> {
    match fs::symlink_metadata(output_dir) {
        Ok(_) => Err(format!("output directory {} already exists", output_dir.display()).into()),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error.into()),
    }
}

fn create_staging_directory(parent: &Path) -> Result<std::path::PathBuf, Box<dyn Error>> {
    for _ in 0..128 {
        let sequence = STAGING_SEQUENCE.fetch_add(1, Ordering::Relaxed);
        let staging = parent.join(format!(".contable-{}-{sequence}.tmp", std::process::id()));
        match fs::create_dir(&staging) {
            Ok(()) => return Ok(staging),
            Err(error) if error.kind() == ErrorKind::AlreadyExists => {}
            Err(error) => return Err(error.into()),
        }
    }
    Err("could not create a unique staging directory".into())
}

#[cfg(test)]
mod tests {
    use super::write_new_directory_with;
    use std::{
        error::Error,
        fs,
        path::PathBuf,
        time::{SystemTime, UNIX_EPOCH},
    };

    fn temp_dir() -> PathBuf {
        let path = std::env::temp_dir().join(format!(
            "contable-salida-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&path).unwrap();
        path
    }

    #[test]
    fn failed_staged_write_does_not_publish_partial_directory() {
        let parent = temp_dir();
        let output = parent.join("bundle");

        let result = write_new_directory_with(&output, |staging| {
            fs::write(staging.join("journal.csv"), "partial data")?;
            Err::<(), Box<dyn Error>>("injected write failure".into())
        });

        assert!(result.is_err());
        assert!(!output.exists());
        assert_eq!(fs::read_dir(&parent).unwrap().count(), 0);
        fs::remove_dir_all(parent).unwrap();
    }
}
