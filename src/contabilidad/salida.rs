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
