use csv::{Reader, Writer};
use sha2::{Digest, Sha256};
use std::{
    collections::{HashMap, HashSet},
    error::Error,
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    path::{Component, Path, PathBuf},
};
use zip::{CompressionMethod, ZipArchive, ZipWriter, write::SimpleFileOptions};

const MANIFEST: &str = "contable-backup-manifest.csv";
const MANIFEST_HEADERS: [&str; 3] = ["file", "bytes", "sha256"];
const BUFFER_SIZE: usize = 64 * 1024;
const MAX_MANIFEST_BYTES: u64 = 64 * 1024 * 1024;

pub fn crear(
    dataset: &Path,
    destination: &Path,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let dataset = dataset.canonicalize()?;
    if !dataset.is_dir() {
        return Err("dataset path must be a directory".into());
    }

    let parent = destination
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    if !parent.is_dir() {
        return Err("backup parent directory must already exist".into());
    }
    let name = destination
        .file_name()
        .filter(|name| !name.is_empty())
        .ok_or("backup path must name a new .zip file")?;
    if destination
        .extension()
        .and_then(|extension| extension.to_str())
        != Some("zip")
    {
        return Err("backup filename must end in .zip".into());
    }
    let destination_root = parent.canonicalize()?.join(name);
    if destination_root.starts_with(&dataset) {
        return Err("backup file must be outside the dataset directory".into());
    }

    let files = collect_files(&dataset)?;
    if files.is_empty() {
        return Err("dataset directory contains no regular files".into());
    }

    let archive_file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(destination)?;
    let result = write_archive(archive_file, &dataset, &files);
    if let Err(error) = result {
        let _ = fs::remove_file(destination);
        return Err(error);
    }
    writeln!(out, "created CSV dataset backup {}", destination.display())?;
    Ok(())
}

fn collect_files(root: &Path) -> Result<Vec<(String, PathBuf)>, Box<dyn Error>> {
    let mut paths = Vec::new();
    collect_directory(root, root, &mut paths)?;
    paths.sort_by(|left, right| left.0.cmp(&right.0));

    let mut portable_names = HashSet::new();
    for (name, _) in &paths {
        if name.eq_ignore_ascii_case(MANIFEST) {
            return Err(format!("dataset reserves the filename {MANIFEST}").into());
        }
        if !portable_names.insert(name.to_lowercase()) {
            return Err(format!(
                "dataset has paths that collide on case-insensitive filesystems: {name}"
            )
            .into());
        }
    }
    Ok(paths)
}

fn collect_directory(
    root: &Path,
    directory: &Path,
    paths: &mut Vec<(String, PathBuf)>,
) -> Result<(), Box<dyn Error>> {
    let mut entries = fs::read_dir(directory)?.collect::<Result<Vec<_>, _>>()?;
    entries.sort_by_key(|entry| entry.file_name());
    for entry in entries {
        let path = entry.path();
        let file_type = entry.file_type()?;
        if file_type.is_symlink() {
            return Err(format!("dataset contains a symbolic link: {}", path.display()).into());
        }
        if file_type.is_dir() {
            collect_directory(root, &path, paths)?;
        } else if file_type.is_file() {
            let relative = path.strip_prefix(root)?;
            paths.push((archive_name(relative)?, path));
        } else {
            return Err(format!("dataset contains a non-regular file: {}", path.display()).into());
        }
    }
    Ok(())
}

fn archive_name(path: &Path) -> Result<String, Box<dyn Error>> {
    let mut parts = Vec::new();
    for component in path.components() {
        let Component::Normal(part) = component else {
            return Err("dataset paths must contain only normal components".into());
        };
        let part = part
            .to_str()
            .ok_or("dataset filenames must be valid UTF-8 for portable backups")?;
        validate_component(part)?;
        parts.push(part);
    }
    if parts.is_empty() {
        return Err("dataset file path is empty".into());
    }
    Ok(parts.join("/"))
}

fn write_archive(
    file: File,
    root: &Path,
    files: &[(String, PathBuf)],
) -> Result<(), Box<dyn Error>> {
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    let mut archive = ZipWriter::new(file);
    let mut manifest = Writer::from_writer(Vec::new());
    manifest.write_record(MANIFEST_HEADERS)?;

    for (name, path) in files {
        if !fs::symlink_metadata(path)?.file_type().is_file() {
            return Err(format!("dataset file is no longer regular: {}", path.display()).into());
        }
        if !path.canonicalize()?.starts_with(root) {
            return Err(format!("dataset file moved outside its root: {}", path.display()).into());
        }
        let mut source = File::open(path)?;
        let before = source.metadata()?;
        if !before.is_file() {
            return Err(format!("dataset file is no longer regular: {}", path.display()).into());
        }
        archive.start_file(name, options)?;
        let (bytes, digest) = copy_and_hash(&mut source, &mut archive)?;
        let after = source.metadata()?;
        if bytes != before.len()
            || after.len() != before.len()
            || before.modified().ok() != after.modified().ok()
        {
            return Err(
                format!("dataset file changed while backing up: {}", path.display()).into(),
            );
        }
        manifest.write_record([name, &bytes.to_string(), &digest])?;
    }

    let current = collect_files(root)?;
    if current
        .iter()
        .map(|(name, _)| name)
        .ne(files.iter().map(|(name, _)| name))
    {
        return Err("dataset file list changed while backing up".into());
    }

    manifest.flush()?;
    let manifest = manifest.into_inner()?;
    archive.start_file(MANIFEST, options)?;
    archive.write_all(&manifest)?;
    let file = archive.finish()?;
    file.sync_all()?;
    Ok(())
}

fn copy_and_hash(
    source: &mut impl Read,
    destination: &mut impl Write,
) -> Result<(u64, String), Box<dyn Error>> {
    let mut hasher = Sha256::new();
    let mut buffer = [0; BUFFER_SIZE];
    let mut bytes = 0u64;
    loop {
        let read = source.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        destination.write_all(&buffer[..read])?;
        hasher.update(&buffer[..read]);
        bytes = bytes
            .checked_add(read as u64)
            .ok_or("dataset file size exceeds the supported range")?;
    }
    let digest = hasher.finalize();
    Ok((bytes, digest_hex(&digest)))
}

pub fn verificar(backup: &Path, mut out: impl Write) -> Result<(), Box<dyn Error>> {
    let (_, expected) = read_verified_archive(backup)?;
    writeln!(out, "verified {} dataset files", expected.len())?;
    Ok(())
}

pub fn restaurar(
    backup: &Path,
    destination: &Path,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let (mut archive, expected) = read_verified_archive(backup)?;
    let parent = destination
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    if !parent.is_dir() {
        return Err("restore parent directory must already exist".into());
    }
    if destination
        .file_name()
        .filter(|name| !name.is_empty())
        .is_none()
    {
        return Err("restore path must name a new dataset directory".into());
    }

    match fs::create_dir(destination) {
        Ok(()) => {}
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
            return Err("restore destination directory already exists".into());
        }
        Err(error) => return Err(error.into()),
    }

    if let Err(error) = restore_files(&mut archive, destination, &expected) {
        let _ = fs::remove_dir_all(destination);
        return Err(error);
    }
    writeln!(
        out,
        "restored {} dataset files to {}",
        expected.len(),
        destination.display()
    )?;
    Ok(())
}

fn read_verified_archive(
    backup: &Path,
) -> Result<(ZipArchive<File>, HashMap<String, (u64, String)>), Box<dyn Error>> {
    let mut archive = ZipArchive::new(File::open(backup)?)?;
    let expected = verify_archive(&mut archive)?;
    Ok((archive, expected))
}

fn verify_archive(
    archive: &mut ZipArchive<File>,
) -> Result<HashMap<String, (u64, String)>, Box<dyn Error>> {
    let mut names = HashMap::new();
    let mut portable_names = HashSet::new();
    let mut manifest_bytes = None;

    for index in 0..archive.len() {
        let mut entry = archive.by_index(index)?;
        let name = entry.name()?.into_owned();
        validate_archive_name(&name)?;
        if entry.is_dir() {
            return Err(format!("backup contains an unexpected directory entry: {name}").into());
        }
        if entry
            .unix_mode()
            .is_some_and(|mode| mode & 0o170000 == 0o120000)
        {
            return Err(format!("backup contains an unsupported symbolic link: {name}").into());
        }
        if !portable_names.insert(name.to_lowercase()) {
            return Err(format!("backup contains duplicate or case-colliding path: {name}").into());
        }
        if name == MANIFEST {
            if entry.size() > MAX_MANIFEST_BYTES {
                return Err("backup manifest exceeds the supported size".into());
            }
            let mut bytes = Vec::new();
            entry.read_to_end(&mut bytes)?;
            manifest_bytes = Some(bytes);
        } else if names.insert(name.clone(), entry.size()).is_some() {
            return Err(format!("backup contains duplicate file {name}").into());
        }
    }

    for name in &portable_names {
        let mut parent = String::new();
        let mut components = name.split('/').peekable();
        while let Some(component) = components.next() {
            if components.peek().is_some() {
                if !parent.is_empty() {
                    parent.push('/');
                }
                parent.push_str(component);
                if portable_names.contains(&parent) {
                    return Err(format!(
                        "backup contains conflicting file and directory paths: {parent}"
                    )
                    .into());
                }
            }
        }
    }

    let manifest_bytes = manifest_bytes.ok_or("backup is missing its manifest")?;
    let expected = read_manifest(&manifest_bytes)?;
    if expected.len() != names.len() {
        return Err("backup manifest does not list every archived file".into());
    }

    for (name, (size, expected_digest)) in &expected {
        let archived_size = names
            .get(name)
            .ok_or_else(|| format!("backup is missing {name}"))?;
        if *archived_size != *size {
            return Err(
                format!("backup file {name} has a different size from its manifest").into(),
            );
        }
        let mut entry = archive.by_name(name)?;
        let (bytes, digest) = hash_reader(&mut entry)?;
        if bytes != *size || digest != *expected_digest {
            return Err(format!("backup file {name} does not match its manifest").into());
        }
    }
    Ok(expected)
}

fn restore_files(
    archive: &mut ZipArchive<File>,
    destination: &Path,
    expected: &HashMap<String, (u64, String)>,
) -> Result<(), Box<dyn Error>> {
    let mut files = expected.iter().collect::<Vec<_>>();
    files.sort_by(|left, right| left.0.cmp(right.0));

    for (name, (expected_size, expected_digest)) in files {
        let path = destination.join(name);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut destination_file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)?;
        let mut entry = archive.by_name(name)?;
        let (bytes, digest) = copy_and_hash(&mut entry, &mut destination_file)?;
        if bytes != *expected_size || digest != *expected_digest {
            return Err(format!("backup file {name} does not match its manifest").into());
        }
        destination_file.sync_all()?;
    }
    Ok(())
}

fn read_manifest(data: &[u8]) -> Result<HashMap<String, (u64, String)>, Box<dyn Error>> {
    let mut reader = Reader::from_reader(data);
    if reader.headers()?.iter().ne(MANIFEST_HEADERS) {
        return Err("backup manifest columns must be file,bytes,sha256".into());
    }
    let mut entries = HashMap::new();
    let mut portable_names = HashSet::new();
    for (index, record) in reader.records().enumerate() {
        let record = record?;
        if record.len() != MANIFEST_HEADERS.len() {
            return Err(format!(
                "backup manifest row {} has the wrong number of fields",
                index + 2
            )
            .into());
        }
        let name = record[0].to_owned();
        validate_archive_name(&name)?;
        if name == MANIFEST {
            return Err("backup manifest cannot list itself".into());
        }
        if !portable_names.insert(name.to_lowercase()) {
            return Err(format!("backup manifest contains duplicate path {name}").into());
        }
        let size = record[1].parse::<u64>()?;
        let digest = record[2].to_ascii_lowercase();
        if digest.len() != 64 || !digest.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return Err(format!(
                "backup manifest row {} has an invalid SHA-256 digest",
                index + 2
            )
            .into());
        }
        entries.insert(name, (size, digest));
    }
    if entries.is_empty() {
        return Err("backup manifest must list at least one dataset file".into());
    }
    Ok(entries)
}

fn validate_archive_name(name: &str) -> Result<(), Box<dyn Error>> {
    if name.is_empty() || name.contains(['\\', '\0', ':']) || name.starts_with('/') {
        return Err(format!("backup contains an invalid path: {name:?}").into());
    }
    let path = Path::new(name);
    if path
        .components()
        .any(|component| !matches!(component, Component::Normal(_)))
        || name
            .split('/')
            .any(|component| matches!(component, "" | "." | ".."))
    {
        return Err(format!("backup contains an invalid path: {name:?}").into());
    }
    for component in name.split('/') {
        validate_component(component)?;
    }
    Ok(())
}

fn validate_component(component: &str) -> Result<(), Box<dyn Error>> {
    if component.is_empty()
        || component.contains(['/', '\\', '\0', ':', '<', '>', '"', '|', '?', '*'])
        || component.chars().any(|character| character <= '\u{1f}')
        || component.ends_with([' ', '.'])
        || component.encode_utf16().count() > 255
    {
        return Err(format!(
            "filename is not portable across supported filesystems: {component:?}"
        )
        .into());
    }
    let device_name = component
        .split('.')
        .next()
        .unwrap_or_default()
        .to_ascii_uppercase();
    if matches!(device_name.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || ["COM", "LPT"].iter().any(|prefix| {
            device_name.strip_prefix(prefix).is_some_and(|suffix| {
                matches!(suffix, "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9")
            })
        })
    {
        return Err(format!("filename is reserved on Windows: {component:?}").into());
    }
    Ok(())
}

fn hash_reader(reader: &mut impl Read) -> Result<(u64, String), Box<dyn Error>> {
    let mut hasher = Sha256::new();
    let mut buffer = [0; BUFFER_SIZE];
    let mut bytes = 0u64;
    loop {
        let read = reader.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
        bytes = bytes
            .checked_add(read as u64)
            .ok_or("backup file size exceeds the supported range")?;
    }
    let digest = hasher.finalize();
    Ok((bytes, digest_hex(&digest)))
}

fn digest_hex(digest: &[u8]) -> String {
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}
