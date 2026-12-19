use csv::{Reader, Writer};
use sha2::{Digest, Sha256};
use std::{
    collections::{HashMap, HashSet},
    error::Error,
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    path::{Component, Path, PathBuf},
};
use zip::{CompressionMethod, ZipArchive, ZipWriter, write::SimpleFileOptions};

const MANIFEST: &str = "contable-backup-manifest.csv";
const MANIFEST_HEADERS: [&str; 3] = ["file", "bytes", "sha256"];
const BUFFER_SIZE: usize = 64 * 1024;
const MAX_MANIFEST_BYTES: u64 = 64 * 1024 * 1024;

struct DatasetSelection {
    company: String,
    year: String,
    path: PathBuf,
}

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

pub fn crear_lote(
    manifest_path: &Path,
    destination: &Path,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let selections = leer_seleccion_backup(manifest_path)?;
    validar_destino_lote(destination, &selections)?;

    fs::create_dir(destination)?;
    if let Err(error) = escribir_lote_backup(&selections, destination) {
        if let Err(cleanup_error) = fs::remove_dir_all(destination) {
            return Err(format!(
                "{error}; could not remove incomplete backup directory: {cleanup_error}"
            )
            .into());
        }
        return Err(error);
    }
    writeln!(
        out,
        "created {} CSV dataset backups in {}",
        selections.len(),
        destination.display()
    )?;
    Ok(())
}

fn leer_seleccion_backup(manifest_path: &Path) -> Result<Vec<DatasetSelection>, Box<dyn Error>> {
    let mut reader = Reader::from_path(manifest_path)?;
    let headers = reader.headers()?.clone();
    let mut seen_headers = HashSet::new();
    if headers
        .iter()
        .any(|header| header.is_empty() || !seen_headers.insert(header))
    {
        return Err("backup selection has empty or duplicate columns".into());
    }
    let company_column = headers
        .iter()
        .position(|header| header == "company")
        .ok_or("backup selection must contain company")?;
    let year_column = headers
        .iter()
        .position(|header| header == "year")
        .ok_or("backup selection must contain year")?;
    let dataset_column = headers
        .iter()
        .position(|header| header == "dataset")
        .ok_or("backup selection must contain dataset")?;

    let manifest_parent = manifest_path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let mut selections = Vec::new();
    let mut keys = HashSet::new();
    let mut datasets = HashSet::new();
    let mut output_names = HashSet::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let row_number = index + 2;
        if row.len() != headers.len() {
            return Err(format!(
                "backup selection row {row_number} has the wrong number of fields"
            )
            .into());
        }
        let company = row[company_column].trim();
        if company.is_empty()
            || !company
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
        {
            return Err(
                format!("backup selection row {row_number} has an invalid company slug").into(),
            );
        }
        let year = row[year_column].trim();
        if year.len() != 4 || !year.bytes().all(|byte| byte.is_ascii_digit()) {
            return Err(
                format!("backup selection row {row_number} must use a four-digit year").into(),
            );
        }
        let dataset = row[dataset_column].trim();
        if dataset.is_empty() {
            return Err(
                format!("backup selection row {row_number} has an empty dataset path").into(),
            );
        }
        let dataset_path = Path::new(dataset);
        if dataset_path.is_absolute() {
            return Err(format!(
                "backup selection row {row_number} must use a path relative to the selection file"
            )
            .into());
        }
        let dataset_path = manifest_parent.join(dataset_path).canonicalize()?;
        if !dataset_path.is_dir() {
            return Err(
                format!("backup selection row {row_number} dataset is not a directory").into(),
            );
        }
        if collect_files(&dataset_path)?.is_empty() {
            return Err(format!(
                "backup selection row {row_number} dataset contains no regular files"
            )
            .into());
        }
        let key = (company.to_owned(), year.to_owned());
        if !keys.insert(key) {
            return Err(
                format!("backup selection repeats company {company} and year {year}").into(),
            );
        }
        if !datasets.insert(dataset_path.clone()) {
            return Err(format!(
                "backup selection repeats dataset path {}",
                dataset_path.display()
            )
            .into());
        }
        let output_name = format!("{company}-{year}.zip");
        validate_component(&output_name)?;
        if !output_names.insert(output_name.to_lowercase()) {
            return Err(format!("backup selection repeats output name {output_name}").into());
        }
        selections.push(DatasetSelection {
            company: company.to_owned(),
            year: year.to_owned(),
            path: dataset_path,
        });
    }
    if selections.is_empty() {
        return Err("backup selection must contain at least one dataset".into());
    }
    Ok(selections)
}

fn validar_destino_lote(
    destination: &Path,
    selections: &[DatasetSelection],
) -> Result<(), Box<dyn Error>> {
    let destination_parent = destination
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    if !destination_parent.is_dir() {
        return Err("backup parent directory must already exist".into());
    }
    let destination_name = destination
        .file_name()
        .filter(|name| !name.is_empty())
        .ok_or("backup path must name a new output directory")?;
    validate_component(
        destination_name
            .to_str()
            .ok_or("backup output directory name must be valid UTF-8")?,
    )?;
    let output_root = destination_parent.canonicalize()?.join(destination_name);
    if destination.exists() {
        return Err("backup output directory already exists".into());
    }
    for selection in selections {
        if output_root.starts_with(&selection.path) {
            return Err(format!(
                "backup output directory must be outside dataset {}",
                selection.path.display()
            )
            .into());
        }
    }
    Ok(())
}

fn escribir_lote_backup(
    selections: &[DatasetSelection],
    destination: &Path,
) -> Result<(), Box<dyn Error>> {
    for selection in selections {
        let archive = destination.join(format!("{}-{}.zip", selection.company, selection.year));
        crear(&selection.path, &archive, io::sink())?;
    }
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
